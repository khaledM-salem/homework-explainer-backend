# Homework Explainer Backend

Standalone Rust REST API scaffold built with Axum and Tokio.

## Requirements

- Rust stable
- Cargo
- PostgreSQL

## Setup

Copy the example environment file and fill in your local values:

```sh
cp .env.example .env
```

Do not commit real API keys or database credentials.

Required payment variables:

```sh
HOST=0.0.0.0
PORT=8080
RUST_LOG=info
ANTHROPIC_API_KEY=your_anthropic_api_key
ANTHROPIC_MODEL=claude-sonnet-4-6
ANTHROPIC_MAX_TOKENS=2200
DATABASE_URL=postgresql://user:password@localhost:5432/homework_explainer
PAYPAL_CLIENT_ID=your_paypal_client_id
PAYPAL_CLIENT_SECRET=your_paypal_client_secret
PAYPAL_RETURN_URL=http://localhost:5173/?paypal=success
PAYPAL_CANCEL_URL=http://localhost:5173/?paypal=cancel
```

Optional payment variables:

```sh
PAYPAL_BASE_URL=https://api-m.paypal.com
PAYPAL_CURRENCY=USD
SUBSCRIPTION_AMOUNT_USD=1.00
```

## Run Locally

```sh
cargo run
```

The API listens on `http://0.0.0.0:8080` by default. Override `HOST` or `PORT` in `.env` if needed.

The app initializes the required Postgres tables on startup using `DATABASE_URL`.

Requests are logged with `tracing`, and the API applies a rate limit of 20 requests per minute per IP address. Set `RUST_LOG=debug` for more verbose local logs.

## Endpoints

### `GET /health`

Response:

```json
{
  "status": "ok"
}
```

### `POST /api/auth/identify`

Creates or retrieves a user by device fingerprint.

Request:

```json
{
  "device_fingerprint": "browser-or-device-generated-id"
}
```

Response:

```json
{
  "user": {
    "id": 1,
    "device_fingerprint": "browser-or-device-generated-id",
    "created_at": "2026-05-31T20:00:00Z",
    "is_paid": false
  },
  "used": 0,
  "limit": 5,
  "is_paid": false
}
```

### `POST /api/explain`

Requires the `x-device-fingerprint` header. Free users are limited to 5 successful explanations.
The AI prompt receives curriculum context for the selected grade and subject when available.

Request:

```json
{
  "education_type": "general",
  "subject": "رياضيات",
  "grade": "general-primary-5",
  "age": 10,
  "topic": "fractions"
}
```

Response:

```json
{
  "explanation": "Stub explanation for fractions in math for grade 5, age 10."
}
```

### `GET /api/usage`

Requires the `x-device-fingerprint` header.

Response:

```json
{
  "used": 0,
  "limit": 5,
  "is_paid": false
}
```

When a free user has used all 5 explanations, `POST /api/explain` returns:

```json
{
  "error": "upgrade_required"
}
```

### `GET /api/curriculum`

Returns education types, stages, grades, subjects, and topic suggestions for frontend dropdowns.

Response:

```json
{
  "education_types": [
    {
      "key": "general",
      "label": "تعليم عام",
      "ui_language": "ar",
      "stages": []
    }
  ]
}
```

### `POST /api/payment/initiate`

Requires the `x-device-fingerprint` header. Creates a PayPal checkout order for the monthly subscription, then returns the approval URL for the frontend.

Response:

```json
{
  "approval_url": "https://www.paypal.com/checkoutnow?token=ORDER_ID",
  "paypal_order_id": "ORDER_ID",
  "merchant_order_id": "homework-user-1-1780000000000",
  "amount": "1.00",
  "currency": "USD"
}
```

### `POST /api/payment/capture`

Captures a PayPal order after the buyer approves it. On a completed capture, the related user is marked as paid.

Request:

```json
{
  "order_id": "ORDER_ID"
}
```

Response:

```json
{
  "ok": true,
  "is_paid": true
}
```

### `GET /api/payment/status`

Requires the `x-device-fingerprint` header.

Response:

```json
{
  "is_paid": true
}
```

## Docker

Build and run:

```sh
docker build -t homework-explainer-backend .
docker run --env-file .env -p 8080:8080 homework-explainer-backend
```

The Dockerfile uses a Rust builder stage and a distroless runtime stage. The final runtime image is designed to stay under 50MB.
