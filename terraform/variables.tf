variable "aws_region" {
  description = "The AWS region to deploy to"
  type        = string
  default     = "us-east-1"
}

variable "gemini_api_key" {
  description = "The Google Gemini API Key injected into the Lambda environment"
  type        = string
  sensitive   = true
}
