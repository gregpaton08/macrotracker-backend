# MacroTracker Backend

This repository contains the serverless backend infrastructure for the **MacroTracker** iOS application. 

It acts as a secure Backend-for-Frontend (BFF) proxy to Google's Gemini API, ensuring that third-party API keys are never shipped in the iOS app bundle. It also implements an Anonymous Identity pattern using DynamoDB to enforce daily rate limits and prevent abuse.

## Architecture

- **AWS Lambda (Rust):** High-performance, low-latency execution using the `provided.al2023` OS-only runtime on ARM64 Graviton processors.
- **AWS API Gateway:** HTTP API endpoint exposed to the iOS client.
- **Amazon DynamoDB:** Tracks daily usage quotas based on randomly generated UUIDs sent from the client (`X-Device-Id`).
- **Terraform:** Infrastructure as Code (IaC) for reproducible deployments.

## Prerequisites

1. **Rust & Cargo:** Install via [rustup](https://rustup.rs/).
2. **Cargo Lambda:** A subcommand for compiling Rust to AWS Lambda targets.
   ```bash
   brew tap cargo-lambda/cargo-lambda
   brew install cargo-lambda
   ```
3. **Terraform:** Install via `brew install terraform`.
4 **AWS CLI:** Configured with an IAM user that has permissions to deploy Lambda, API Gateway, and DynamoDB resources (e.g. `aws login`).

## Build Instructions

Before applying Terraform, you must compile the Rust binary for the AWS ARM64 architecture.

```bash
# 1. Build the release binary
cargo lambda build --release --arm64

# 2. Package it into a zip file for Terraform
(cd target/lambda/macrotracker-backend && zip bootstrap.zip bootstrap)
```

## Deployment via Terraform

1. Navigate to the Terraform directory:
  ```bash
  cd terraform
  ```
1. Initialize the Terraform workspace:
  ```bash
  terraform init
  ```
1. Create a secrets file:
  Create a file named `terraform.tfvars` inside the terraform directory. (This file is gitignored do not commit it).
  ```terraform
  gemini_api_key = "YOUR_GOOGLE_AI_STUDIO_KEY"
  ```
1. Review and Apply:
  ```bash
  terraform apply
  ```
  Type `yes` when prompted.

Once complete, Terraform will output your new API endpoint:

```text
Outputs:
api_endpoint = "[https://xyz123.execute-api.us-east-1.amazonaws.com/analyze](https://xyz123.execute-api.us-east-1.amazonaws.com/analyze)"
```

Copy this URL and update the proxyURL property in the MacroTracker iOS codebase.

## Tearing it down

> [!CAUTION]
> This will delete all persistent data (e.g. DynamoDB).

```bash
terraform destroy
```

## Testing

### `curl`ing your new URL

```bash
curl -X POST "https://YOUR_API_ID.execute-api.us-east-1.amazonaws.com/analyze" \
  -H "Content-Type: application/json" \
  -H "x-app-secret: mt_ios_super_secret_v1" \
  -H "x-device-id: terminal-test-user" \
  -d '{
    "contents": [
      {
        "parts": [
          {
            "text": "You are a nutritionist. Analyze this food log: \"1 large apple\". Return ONLY valid JSON matching this schema: {\"summary\": \"Apple\", \"total_calories\": 95, \"total_protein\": 0.5, \"total_carbs\": 25, \"total_fat\": 0.3, \"items\": []}"
          }
        ]
      }
    ],
    "generationConfig": {
      "response_mime_type": "application/json"
    }
  }'
```

### Locally

You can simulate AWS API Gateway locally using cargo-lambda:

```bash
# Start the local emulator
cargo lambda watch

# In a new terminal tab, test the endpoint
curl -X POST http://localhost:9000/ \
  -H "Content-Type: application/json" \
  -H "X-App-Secret: mt_ios_super_secret_v1" \
  -H "X-Device-Id: test-uuid-1234" \
  -d '{"contents": [{"parts": [{"text": "100g of chicken breast"}]}]}'
```
