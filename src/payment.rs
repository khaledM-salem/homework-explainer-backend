use std::{env, fmt};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::db;

const DEFAULT_PAYPAL_BASE_URL: &str = "https://api-m.paypal.com";
const DEFAULT_SUBSCRIPTION_AMOUNT_USD: &str = "1.00";
const DEFAULT_CURRENCY: &str = "USD";

#[derive(Clone, Debug)]
pub struct PaypalConfig {
    pub client_id: String,
    pub client_secret: String,
    pub base_url: String,
    pub amount: String,
    pub currency: String,
    pub return_url: String,
    pub cancel_url: String,
}

#[derive(Debug, Serialize)]
pub struct InitiatePaymentResult {
    pub approval_url: String,
    pub paypal_order_id: String,
    pub merchant_order_id: String,
    pub amount: String,
    pub currency: String,
}

#[derive(Debug, Serialize)]
pub struct CapturePaymentResult {
    pub paypal_order_id: String,
    pub status: String,
    pub is_paid: bool,
}

#[derive(Debug, Deserialize)]
pub struct CapturePaymentRequest {
    pub order_id: String,
}

#[derive(Debug, Clone)]
pub struct CreatePaypalProductInput {
    pub name: String,
    pub description: Option<String>,
    pub category: Option<String>,
    pub home_url: Option<String>,
    pub image_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CreatePaypalPlanInput {
    pub provider_product_id: String,
    pub internal_plan_key: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub amount_cents: i64,
    pub interval_unit: String,
    pub interval_count: i32,
}

#[derive(Debug, Clone)]
pub struct CreatePaypalProductResult {
    pub provider_product_id: String,
    pub name: String,
    pub description: Option<String>,
    pub product_type: String,
    pub category: Option<String>,
    pub home_url: Option<String>,
    pub image_url: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct CreatePaypalPlanResult {
    pub provider_plan_id: String,
    pub provider_product_id: String,
    pub internal_plan_key: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub status: String,
    pub currency_code: String,
    pub amount_cents: i64,
    pub interval_unit: String,
    pub interval_count: i32,
}

#[derive(Debug)]
pub enum PaymentError {
    MissingEnv(&'static str),
    Request(reqwest::Error),
    ApiStatus {
        status: reqwest::StatusCode,
        body: String,
    },
    MissingField(&'static str),
    InvalidOrderStatus(String),
    Database(sqlx::Error),
}

impl fmt::Display for PaymentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingEnv(name) => write!(f, "{name} is not configured"),
            Self::Request(error) => write!(f, "PayPal request failed: {error}"),
            Self::ApiStatus { status, body } => {
                write!(f, "PayPal API returned {status}: {body}")
            }
            Self::MissingField(field) => write!(f, "PayPal response is missing {field}"),
            Self::InvalidOrderStatus(status) => write!(f, "invalid_paypal_order_status: {status}"),
            Self::Database(error) => write!(f, "Database error: {error}"),
        }
    }
}

impl std::error::Error for PaymentError {}

impl From<reqwest::Error> for PaymentError {
    fn from(error: reqwest::Error) -> Self {
        Self::Request(error)
    }
}

impl From<sqlx::Error> for PaymentError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

impl PaypalConfig {
    pub fn from_env() -> Result<Self, PaymentError> {
        Ok(Self {
            client_id: required_env("PAYPAL_CLIENT_ID")?,
            client_secret: required_env("PAYPAL_CLIENT_SECRET")?,
            base_url: env::var("PAYPAL_BASE_URL")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_PAYPAL_BASE_URL.to_string())
                .trim_end_matches('/')
                .to_string(),
            amount: env::var("SUBSCRIPTION_AMOUNT_USD")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_SUBSCRIPTION_AMOUNT_USD.to_string()),
            currency: env::var("PAYPAL_CURRENCY")
                .ok()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_CURRENCY.to_string()),
            return_url: required_env("PAYPAL_RETURN_URL")?,
            cancel_url: required_env("PAYPAL_CANCEL_URL")?,
        })
    }
}

pub async fn initiate_payment(
    config: &PaypalConfig,
    user: &db::User,
) -> Result<InitiatePaymentResult, PaymentError> {
    let access_token = access_token(config).await?;
    let merchant_order_id = format!(
        "homework-user-{}-{}",
        user.id,
        chrono::Utc::now().timestamp_millis()
    );
    let payload = paypal_post(
        config,
        &access_token,
        "/v2/checkout/orders",
        json!({
            "intent": "CAPTURE",
            "purchase_units": [
                {
                    "reference_id": merchant_order_id,
                    "amount": {
                        "currency_code": config.currency,
                        "value": config.amount
                    }
                }
            ],
            "payment_source": {
                "paypal": {
                    "experience_context": {
                        "return_url": config.return_url,
                        "cancel_url": config.cancel_url,
                        "brand_name": "Homework Explainer",
                        "shipping_preference": "NO_SHIPPING",
                        "user_action": "PAY_NOW"
                    }
                }
            }
        }),
    )
    .await?;
    let paypal_order_id = read_string(&payload, "id").ok_or(PaymentError::MissingField("id"))?;
    let approval_url = approval_url(&payload).ok_or(PaymentError::MissingField("approval_url"))?;

    Ok(InitiatePaymentResult {
        approval_url,
        paypal_order_id,
        merchant_order_id,
        amount: config.amount.clone(),
        currency: config.currency.clone(),
    })
}

pub async fn capture_payment(
    config: &PaypalConfig,
    order_id: &str,
) -> Result<CapturePaymentResult, PaymentError> {
    let access_token = access_token(config).await?;
    let payload = paypal_post(
        config,
        &access_token,
        &format!("/v2/checkout/orders/{order_id}/capture"),
        json!({}),
    )
    .await?;
    let status = read_string(&payload, "status").ok_or(PaymentError::MissingField("status"))?;
    let is_paid = status == "COMPLETED";

    if !is_paid {
        return Err(PaymentError::InvalidOrderStatus(status));
    }

    Ok(CapturePaymentResult {
        paypal_order_id: order_id.to_string(),
        status,
        is_paid,
    })
}

pub async fn create_paypal_product(
    config: &PaypalConfig,
    input: CreatePaypalProductInput,
) -> Result<CreatePaypalProductResult, PaymentError> {
    let access_token = access_token(config).await?;
    let payload = paypal_post(
        config,
        &access_token,
        "/v1/catalogs/products",
        json!({
            "name": input.name,
            "description": input.description,
            "type": "SERVICE",
            "category": input.category,
            "home_url": input.home_url,
            "image_url": input.image_url
        }),
    )
    .await?;

    Ok(CreatePaypalProductResult {
        provider_product_id: read_string(&payload, "id").ok_or(PaymentError::MissingField("id"))?,
        name: read_string(&payload, "name").ok_or(PaymentError::MissingField("name"))?,
        description: payload
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_string),
        product_type: read_string(&payload, "type").unwrap_or_else(|| "SERVICE".to_string()),
        category: payload
            .get("category")
            .and_then(Value::as_str)
            .map(str::to_string),
        home_url: payload
            .get("home_url")
            .and_then(Value::as_str)
            .map(str::to_string),
        image_url: payload
            .get("image_url")
            .and_then(Value::as_str)
            .map(str::to_string),
        status: read_string(&payload, "status").unwrap_or_else(|| "ACTIVE".to_string()),
    })
}

pub async fn create_paypal_plan(
    config: &PaypalConfig,
    input: CreatePaypalPlanInput,
) -> Result<CreatePaypalPlanResult, PaymentError> {
    let access_token = access_token(config).await?;
    let amount_value = format_amount_cents(input.amount_cents);
    let payload = paypal_post(
        config,
        &access_token,
        "/v1/billing/plans",
        json!({
            "product_id": input.provider_product_id,
            "name": input.name,
            "description": input.description,
            "status": "ACTIVE",
            "billing_cycles": [
                {
                    "frequency": {
                        "interval_unit": input.interval_unit,
                        "interval_count": input.interval_count
                    },
                    "tenure_type": "REGULAR",
                    "sequence": 1,
                    "total_cycles": 0,
                    "pricing_scheme": {
                        "fixed_price": {
                            "value": amount_value,
                            "currency_code": config.currency
                        }
                    }
                }
            ],
            "payment_preferences": {
                "auto_bill_outstanding": true,
                "setup_fee_failure_action": "CONTINUE",
                "payment_failure_threshold": 3
            }
        }),
    )
    .await?;

    Ok(CreatePaypalPlanResult {
        provider_plan_id: read_string(&payload, "id").ok_or(PaymentError::MissingField("id"))?,
        provider_product_id: input.provider_product_id,
        internal_plan_key: input.internal_plan_key,
        name: input.name,
        description: input.description,
        status: read_string(&payload, "status").unwrap_or_else(|| "ACTIVE".to_string()),
        currency_code: config.currency.clone(),
        amount_cents: input.amount_cents,
        interval_unit: input.interval_unit,
        interval_count: input.interval_count,
    })
}

async fn access_token(config: &PaypalConfig) -> Result<String, PaymentError> {
    let response = reqwest::Client::new()
        .post(format!("{}/v1/oauth2/token", config.base_url))
        .basic_auth(&config.client_id, Some(&config.client_secret))
        .header("content-type", "application/x-www-form-urlencoded")
        .body("grant_type=client_credentials")
        .send()
        .await?;
    let status = response.status();
    let body = response.text().await?;

    if !status.is_success() {
        return Err(PaymentError::ApiStatus { status, body });
    }

    let payload: Value =
        serde_json::from_str(&body).map_err(|_| PaymentError::MissingField("json body"))?;
    read_string(&payload, "access_token").ok_or(PaymentError::MissingField("access_token"))
}

async fn paypal_post(
    config: &PaypalConfig,
    access_token: &str,
    path: &str,
    payload: Value,
) -> Result<Value, PaymentError> {
    let response = reqwest::Client::new()
        .post(format!("{}{}", config.base_url, path))
        .bearer_auth(access_token)
        .header("content-type", "application/json")
        .json(&payload)
        .send()
        .await?;
    let status = response.status();
    let body = response.text().await?;

    if !status.is_success() {
        return Err(PaymentError::ApiStatus { status, body });
    }

    serde_json::from_str(&body).map_err(|_| PaymentError::MissingField("json body"))
}

fn approval_url(payload: &Value) -> Option<String> {
    // PayPal returns "payer-action" in live and some sandbox responses,
    // and "approve" in older sandbox flows — accept both.
    payload
        .get("links")?
        .as_array()?
        .iter()
        .find(|link| {
            matches!(
                link.get("rel").and_then(Value::as_str),
                Some("approve") | Some("payer-action")
            )
        })
        .and_then(|link| link.get("href"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn read_string(payload: &Value, key: &'static str) -> Option<String> {
    payload.get(key).and_then(|value| match value {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        _ => None,
    })
}

fn format_amount_cents(cents: i64) -> String {
    let whole = cents / 100;
    let fractional = cents.abs() % 100;
    format!("{whole}.{fractional:02}")
}

fn required_env(name: &'static str) -> Result<String, PaymentError> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or(PaymentError::MissingEnv(name))
}

#[derive(Debug, Deserialize)]
pub struct WebhookEvent {
    pub event_type: String,
    pub resource: Value,
}

pub async fn handle_webhook(pool: &sqlx::PgPool, event: WebhookEvent) -> Result<(), PaymentError> {
    let paypal_order_id = event
        .resource
        .get("id")
        .and_then(Value::as_str)
        .map(String::from);

    // Log the webhook event
    let event_json = serde_json::to_value(&event.resource)
        .map_err(|_| PaymentError::MissingField("resource json"))?;

    sqlx::query(
        "INSERT INTO webhook_events (event_type, paypal_order_id, payload, processed)
         VALUES ($1, $2, $3, false)",
    )
    .bind(&event.event_type)
    .bind(&paypal_order_id)
    .bind(&event_json)
    .execute(pool)
    .await?;

    // Process CHECKOUT.ORDER.COMPLETED events
    if event.event_type == "CHECKOUT.ORDER.COMPLETED" {
        if let Some(ref order_id) = paypal_order_id {
            db::update_payment_order_status(pool, order_id, "COMPLETED").await?;

            // Mark the order as webhook received
            let _ = sqlx::query(
                "UPDATE paypal_orders 
                 SET webhook_received = true, webhook_received_at = NOW(), completed_at = NOW()
                 WHERE paypal_order_id = $1",
            )
            .bind(order_id)
            .execute(pool)
            .await;

            let _ = db::mark_user_paid_for_paypal_order(pool, order_id).await;
        }
    }

    // Mark webhook as processed
    if let Some(order_id) = &paypal_order_id {
        let _ = sqlx::query(
            "UPDATE webhook_events 
             SET processed = true, processed_at = NOW()
             WHERE paypal_order_id = $1 AND event_type = $2",
        )
        .bind(order_id)
        .bind(&event.event_type)
        .execute(pool)
        .await;
    }

    Ok(())
}
