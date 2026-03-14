use aws_config::BehaviorVersion;
use aws_sdk_dynamodb::types::AttributeValue;
use chrono::Utc;
use lambda_http::{run, service_fn, Body, Error, Request, Response};
use reqwest::Client as HttpClient;
use std::env;

#[tokio::main]
async fn main() -> Result<(), Error> {
    // Initialize standard logging
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(false)
        .without_time()
        .init();

    // Initialize AWS and HTTP clients during the Lambda cold start
    // so they can be reused efficiently across warm invocations.
    let config = aws_config::load_defaults(BehaviorVersion::latest()).await;
    let dynamodb_client = aws_sdk_dynamodb::Client::new(&config);
    let http_client = HttpClient::new();

    // Run the Lambda listener
    run(service_fn(|event| {
        function_handler(event, &dynamodb_client, &http_client)
    }))
    .await
}

async fn function_handler(
    request: Request,
    dynamodb: &aws_sdk_dynamodb::Client,
    http_client: &HttpClient,
) -> Result<Response<Body>, Error> {
    let headers = request.headers();

    // 1. App Secret Validation (Blocks unauthorized web scrapers)
    let app_secret = headers
        .get("x-app-secret")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
        
    if app_secret != "mt_ios_super_secret_v1" {
        return Ok(Response::builder()
            .status(401)
            .body(Body::Text("Unauthorized request origin.".to_string()))?);
    }

    // 2. Device ID Validation (Anonymous Identity)
    let device_id = headers
        .get("x-device-id")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("");
        
    if device_id.is_empty() {
        return Ok(Response::builder()
            .status(400)
            .body(Body::Text("Missing Device ID.".to_string()))?);
    }

    // 3. Rate Limiting via DynamoDB
    let today_str = Utc::now().format("%Y-%m-%d").to_string();
    let table_name = "MacroTrackerUsage";
    let daily_limit = 50;

    let db_resp = dynamodb
        .get_item()
        .table_name(table_name)
        .key("deviceId", AttributeValue::S(device_id.to_string()))
        .send()
        .await;

    let mut current_count = 0;
    if let Ok(out) = db_resp {
        if let Some(item) = out.item {
            let last_used = item
                .get("lastUsedDate")
                .and_then(|v| v.as_s().ok())
                .map(|s| s.as_str())
                .unwrap_or("");
                
            if last_used == today_str {
                if let Some(count_val) = item.get("dailyCount").and_then(|v| v.as_n().ok()) {
                    current_count = count_val.parse::<i32>().unwrap_or(0);
                }
            }
        }
    }

    if current_count >= daily_limit {
        return Ok(Response::builder()
            .status(429)
            .body(Body::Text("Daily limit reached. Try again tomorrow.".to_string()))?);
    }

    // Increment Usage
    let _ = dynamodb
        .put_item()
        .table_name(table_name)
        .item("deviceId", AttributeValue::S(device_id.to_string()))
        .item("lastUsedDate", AttributeValue::S(today_str))
        .item("dailyCount", AttributeValue::N((current_count + 1).to_string()))
        .send()
        .await;

    // 4. Forward Request to Gemini
    let api_key = env::var("GEMINI_API_KEY").unwrap_or_default();
    let model = "gemini-3-flash-preview";
    let gemini_url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
        model, api_key
    );

    // Extract the body (lambda_http abstracts away API Gateway's base64 encoding rules)
    let body_bytes = request.into_body().to_vec();

    let gemini_resp = http_client
        .post(&gemini_url)
        .header("Content-Type", "application/json")
        .body(body_bytes)
        .send()
        .await;

    // 5. Proxy the Response back to iOS
    match gemini_resp {
        Ok(resp) => {
            let status = resp.status();
            let bytes = resp.bytes().await?;
            Ok(Response::builder()
                .status(status)
                .header("Content-Type", "application/json")
                .body(Body::Binary(bytes.to_vec()))?)
        }
        Err(e) => Ok(Response::builder()
            .status(500)
            .body(Body::Text(format!("Failed to contact Gemini: {}", e)))?),
    }
}
