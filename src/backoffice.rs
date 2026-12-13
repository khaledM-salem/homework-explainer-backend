use std::{env, fmt};

use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::Sha256;
use sqlx::FromRow;

use crate::{db, payment};

const ADMIN_HEADER_NAME: &str = "x-homework-admin-token";
const ADMIN_TOKEN_TTL_SECONDS: i64 = 60 * 60 * 24;

pub fn router() -> Router<db::AppState> {
    Router::new()
        .route("/backoffice/auth/login", post(login))
        .route("/backoffice/users", get(list_users))
        .route("/backoffice/users/:id", get(user_detail))
        .route(
            "/backoffice/payment-plans",
            get(list_payment_plans).post(upsert_payment_plan),
        )
        .route("/backoffice/payment-plans/:id", delete(delete_payment_plan))
        .route(
            "/backoffice/payment-plans/:id/delete",
            post(delete_payment_plan),
        )
        .route(
            "/backoffice/paypal/products",
            get(list_paypal_products).post(create_paypal_product),
        )
        .route(
            "/backoffice/paypal/plans",
            get(list_paypal_plans).post(create_paypal_plan),
        )
        .route("/backoffice/paypal/plans/:id", post(update_paypal_plan))
}

#[derive(Debug, Serialize, FromRow)]
struct PaymentPlanCheckoutView {
    provider_plan_id: String,
    amount_cents: i64,
    currency_code: String,
    interval_unit: String,
    interval_count: i32,
    status: String,
}

#[derive(Debug)]
enum BackofficeError {
    Unauthorized,
    MissingEnv(&'static str),
    Validation(String),
    NotFound(&'static str),
    Database(sqlx::Error),
    Payment(payment::PaymentError),
    Json(serde_json::Error),
}

impl fmt::Display for BackofficeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized => write!(f, "unauthorized"),
            Self::MissingEnv(name) => write!(f, "{name} is not configured"),
            Self::Validation(message) => write!(f, "validation_error: {message}"),
            Self::NotFound(name) => write!(f, "not_found: {name}"),
            Self::Database(error) => write!(f, "database_error: {error}"),
            Self::Payment(error) => write!(f, "{error}"),
            Self::Json(error) => write!(f, "json_error: {error}"),
        }
    }
}

impl std::error::Error for BackofficeError {}

impl From<sqlx::Error> for BackofficeError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

impl From<payment::PaymentError> for BackofficeError {
    fn from(error: payment::PaymentError) -> Self {
        Self::Payment(error)
    }
}

impl From<serde_json::Error> for BackofficeError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

impl IntoResponse for BackofficeError {
    fn into_response(self) -> Response {
        let status = match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::MissingEnv(_) | Self::Database(_) | Self::Json(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            Self::Validation(_) => StatusCode::BAD_REQUEST,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Payment(payment::PaymentError::MissingEnv(_))
            | Self::Payment(payment::PaymentError::Database(_)) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            Self::Payment(payment::PaymentError::Request(_))
            | Self::Payment(payment::PaymentError::ApiStatus { .. })
            | Self::Payment(payment::PaymentError::MissingField(_)) => StatusCode::BAD_GATEWAY,
            Self::Payment(payment::PaymentError::InvalidOrderStatus(_)) => StatusCode::BAD_REQUEST,
        };

        (status, Json(json!({ "error": self.to_string() }))).into_response()
    }
}

#[derive(Debug, Deserialize)]
struct LoginRequest {
    email: String,
    password: String,
}

#[derive(Debug, Serialize)]
struct LoginResponse {
    admin_token: String,
}

#[derive(Debug, Serialize)]
struct BackofficeUserSummary {
    user_id: i64,
    email: String,
    name: String,
    created_at: DateTime<Utc>,
    is_paid: bool,
    payment_source: Option<String>,
    current_plan_key: Option<String>,
    used_total: i64,
    used_monthly: i64,
    quota_monthly: Option<i64>,
    unlimited: bool,
}

#[derive(Debug, Serialize, FromRow)]
struct TopicRequestSummary {
    id: i64,
    education_type: String,
    grade: String,
    subject: String,
    topic_text: String,
    age: i32,
    success: bool,
    error_message: Option<String>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
struct PaypalOrderSummary {
    paypal_order_id: String,
    merchant_order_id: String,
    amount: String,
    currency: String,
    status: String,
    internal_plan_key: Option<String>,
    webhook_received: Option<bool>,
    completed_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
struct BackofficeUserDetail {
    user: BackofficeUserSummary,
    recent_requests: Vec<TopicRequestSummary>,
    paypal_orders: Vec<PaypalOrderSummary>,
}

#[derive(Debug, Serialize)]
struct PaymentPlanView {
    id: String,
    display_name: String,
    description: Option<String>,
    quota_monthly: Option<i64>,
    benefits: Vec<String>,
    benefits_ar: Vec<String>,
    active: bool,
    paypal_plan_ids: Vec<String>,
    checkout_plan: Option<PaymentPlanCheckoutView>,
}

#[derive(Debug, Deserialize)]
struct UpsertPaymentPlanRequest {
    id: String,
    display_name: String,
    description: Option<String>,
    quota_monthly: Option<String>,
    benefits: Vec<String>,
    benefits_ar: Vec<String>,
    active: bool,
}

#[derive(Debug, Deserialize)]
struct CreatePaypalProductRequest {
    name: String,
    description: Option<String>,
    category: Option<String>,
    home_url: Option<String>,
    image_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CreatePaypalPlanRequest {
    provider_product_id: String,
    internal_plan_key: Option<String>,
    name: String,
    description: Option<String>,
    amount_usd: String,
    interval_unit: String,
    interval_count: i32,
}

#[derive(Debug, Serialize, FromRow)]
struct PaypalProductView {
    provider_product_id: String,
    name: String,
    description: Option<String>,
    product_type: String,
    category: Option<String>,
    home_url: Option<String>,
    image_url: Option<String>,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, FromRow)]
struct PaypalPlanView {
    provider_plan_id: String,
    provider_product_id: String,
    internal_plan_key: Option<String>,
    name: String,
    description: Option<String>,
    status: String,
    currency_code: String,
    amount_cents: i64,
    interval_unit: String,
    interval_count: i32,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
struct UpdatePaypalPlanRequest {
    internal_plan_key: Option<String>,
    name: String,
    description: Option<String>,
    amount_usd: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct AdminTokenClaims {
    email: String,
    exp: i64,
}

async fn login(
    State(state): State<db::AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, BackofficeError> {
    let admin_email = required_env("BOOTSTRAP_ADMIN_EMAIL")?;
    let admin_password = required_env("BOOTSTRAP_ADMIN_PASSWORD")?;

    if payload.email.trim() != admin_email || payload.password != admin_password {
        return Err(BackofficeError::Unauthorized);
    }

    Ok(Json(LoginResponse {
        admin_token: sign_admin_token(&state.oauth.jwt_secret, &payload.email)?,
    }))
}

async fn list_users(
    State(state): State<db::AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<BackofficeUserSummary>>, BackofficeError> {
    require_admin(&state, &headers)?;

    let users = sqlx::query_as::<_, db::User>(
        r#"
        SELECT
            id,
            google_id,
            email,
            COALESCE(name, email) AS name,
            picture,
            created_at,
            is_paid,
            current_plan_key,
            payment_source
        FROM users
        ORDER BY created_at DESC
        "#,
    )
    .fetch_all(&state.db)
    .await?;

    let mut output = Vec::with_capacity(users.len());
    for user in users {
        let quota = db::usage_quota_for_user(&state.db, &user).await?;
        output.push(summarize_user(user, quota));
    }

    Ok(Json(output))
}

async fn user_detail(
    State(state): State<db::AppState>,
    headers: HeaderMap,
    Path(user_id): Path<i64>,
) -> Result<Json<BackofficeUserDetail>, BackofficeError> {
    require_admin(&state, &headers)?;

    let user = db::user_by_id(&state.db, user_id)
        .await?
        .ok_or(BackofficeError::NotFound("user"))?;
    let quota = db::usage_quota_for_user(&state.db, &user).await?;
    let recent_requests = sqlx::query_as::<_, TopicRequestSummary>(
        r#"
        SELECT
            id,
            education_type,
            grade,
            subject,
            topic_text,
            age,
            success,
            error_message,
            created_at
        FROM topic_requests
        WHERE user_id = $1
        ORDER BY created_at DESC
        LIMIT 25
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await?;
    let paypal_orders = sqlx::query_as::<_, PaypalOrderSummary>(
        r#"
        SELECT
            paypal_order_id,
            merchant_order_id,
            amount,
            currency,
            status,
            internal_plan_key,
            webhook_received,
            completed_at,
            created_at
        FROM paypal_orders
        WHERE user_id = $1
        ORDER BY created_at DESC
        LIMIT 25
        "#,
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(BackofficeUserDetail {
        user: summarize_user(user, quota),
        recent_requests,
        paypal_orders,
    }))
}

async fn list_payment_plans(
    State(state): State<db::AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PaymentPlanView>>, BackofficeError> {
    require_admin(&state, &headers)?;

    let plans = sqlx::query_as::<_, db::PaymentPlan>(
        r#"
        SELECT
            id,
            display_name,
            description,
            price_cents,
            currency,
            interval,
            quota_total,
            quota_monthly,
            benefits,
            benefits_ar,
            active,
            created_at,
            updated_at
        FROM payment_plans
        ORDER BY created_at DESC
        "#,
    )
    .fetch_all(&state.db)
    .await?;

    let mut output = Vec::with_capacity(plans.len());
    for plan in plans {
        let paypal_plan_ids = sqlx::query_as::<_, (String,)>(
            r#"
            SELECT provider_plan_id
            FROM paypal_plans
            WHERE internal_plan_key = $1
            ORDER BY created_at DESC
            "#,
        )
        .bind(&plan.id)
        .fetch_all(&state.db)
        .await?
        .into_iter()
        .map(|(provider_plan_id,)| provider_plan_id)
        .collect();
        let checkout_plan = mapped_checkout_plan(&state.db, &plan.id).await?;
        output.push(payment_plan_view(plan, paypal_plan_ids, checkout_plan));
    }

    Ok(Json(output))
}

async fn upsert_payment_plan(
    State(state): State<db::AppState>,
    headers: HeaderMap,
    Json(payload): Json<UpsertPaymentPlanRequest>,
) -> Result<Json<PaymentPlanView>, BackofficeError> {
    require_admin(&state, &headers)?;

    let quota_monthly = optional_i64(payload.quota_monthly.as_deref())?;
    let existing_plan = db::payment_plan_by_id(&state.db, payload.id.trim()).await?;
    let checkout_plan = mapped_checkout_plan(&state.db, payload.id.trim()).await?;
    let price_cents = checkout_plan
        .as_ref()
        .map(|plan| plan.amount_cents)
        .or(existing_plan.as_ref().map(|plan| plan.price_cents))
        .unwrap_or(0);
    let currency = checkout_plan
        .as_ref()
        .map(|plan| plan.currency_code.clone())
        .or(existing_plan.as_ref().map(|plan| plan.currency.clone()))
        .unwrap_or_else(|| "USD".to_string());
    let interval = checkout_plan
        .as_ref()
        .map(|plan| paypal_interval_label(&plan.interval_unit, plan.interval_count))
        .or(existing_plan.as_ref().map(|plan| plan.interval.clone()))
        .unwrap_or_else(|| "MONTH".to_string());
    let plan = sqlx::query_as::<_, db::PaymentPlan>(
        r#"
        INSERT INTO payment_plans (
            id,
            display_name,
            description,
            price_cents,
            currency,
            interval,
            quota_monthly,
            benefits,
            benefits_ar,
            active
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        ON CONFLICT (id)
        DO UPDATE SET
            display_name = EXCLUDED.display_name,
            description = EXCLUDED.description,
            price_cents = EXCLUDED.price_cents,
            currency = EXCLUDED.currency,
            interval = EXCLUDED.interval,
            quota_total = NULL,
            quota_monthly = EXCLUDED.quota_monthly,
            benefits = EXCLUDED.benefits,
            benefits_ar = EXCLUDED.benefits_ar,
            active = EXCLUDED.active,
            updated_at = NOW()
        RETURNING
            id,
            display_name,
            description,
            price_cents,
            currency,
            interval,
            quota_total,
            quota_monthly,
            benefits,
            benefits_ar,
            active,
            created_at,
            updated_at
        "#,
    )
    .bind(payload.id.trim())
    .bind(payload.display_name.trim())
    .bind(blank_to_none(payload.description.as_deref()))
    .bind(price_cents)
    .bind(currency)
    .bind(interval)
    .bind(quota_monthly)
    .bind(payload.benefits)
    .bind(payload.benefits_ar)
    .bind(payload.active)
    .fetch_one(&state.db)
    .await?;

    let plan_id = plan.id.clone();
    let checkout_plan = mapped_checkout_plan(&state.db, &plan_id).await?;

    Ok(Json(payment_plan_view(
        plan,
        sqlx::query_as::<_, (String,)>(
            "SELECT provider_plan_id FROM paypal_plans WHERE internal_plan_key = $1 ORDER BY created_at DESC",
        )
        .bind(&plan_id)
        .fetch_all(&state.db)
        .await?
        .into_iter()
        .map(|(provider_plan_id,)| provider_plan_id)
        .collect(),
        checkout_plan,
    )))
}

async fn delete_payment_plan(
    State(state): State<db::AppState>,
    headers: HeaderMap,
    Path(plan_id): Path<String>,
) -> Result<StatusCode, BackofficeError> {
    require_admin(&state, &headers)?;

    let deleted = sqlx::query("DELETE FROM payment_plans WHERE id = $1")
        .bind(plan_id)
        .execute(&state.db)
        .await?;

    if deleted.rows_affected() == 0 {
        return Err(BackofficeError::NotFound("payment_plan"));
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn list_paypal_products(
    State(state): State<db::AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PaypalProductView>>, BackofficeError> {
    require_admin(&state, &headers)?;

    Ok(Json(
        sqlx::query_as::<_, PaypalProductView>(
            r#"
            SELECT
                provider_product_id,
                name,
                description,
                product_type,
                category,
                home_url,
                image_url,
                status,
                created_at,
                updated_at
            FROM paypal_products
            ORDER BY updated_at DESC
            "#,
        )
        .fetch_all(&state.db)
        .await?,
    ))
}

async fn create_paypal_product(
    State(state): State<db::AppState>,
    headers: HeaderMap,
    Json(payload): Json<CreatePaypalProductRequest>,
) -> Result<Json<PaypalProductView>, BackofficeError> {
    require_admin(&state, &headers)?;

    let created = payment::create_paypal_product(
        &state.payment,
        payment::CreatePaypalProductInput {
            name: payload.name,
            description: payload.description,
            category: payload.category,
            home_url: payload.home_url,
            image_url: payload.image_url,
        },
    )
    .await?;
    let product = sqlx::query_as::<_, PaypalProductView>(
        r#"
        INSERT INTO paypal_products (
            provider_product_id,
            name,
            description,
            product_type,
            category,
            home_url,
            image_url,
            status,
            updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NOW())
        ON CONFLICT (provider_product_id)
        DO UPDATE SET
            name = EXCLUDED.name,
            description = EXCLUDED.description,
            product_type = EXCLUDED.product_type,
            category = EXCLUDED.category,
            home_url = EXCLUDED.home_url,
            image_url = EXCLUDED.image_url,
            status = EXCLUDED.status,
            updated_at = NOW()
        RETURNING
            provider_product_id,
            name,
            description,
            product_type,
            category,
            home_url,
            image_url,
            status,
            created_at,
            updated_at
        "#,
    )
    .bind(created.provider_product_id)
    .bind(created.name)
    .bind(created.description)
    .bind(created.product_type)
    .bind(created.category)
    .bind(created.home_url)
    .bind(created.image_url)
    .bind(created.status)
    .fetch_one(&state.db)
    .await?;

    Ok(Json(product))
}

async fn list_paypal_plans(
    State(state): State<db::AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<PaypalPlanView>>, BackofficeError> {
    require_admin(&state, &headers)?;

    Ok(Json(
        sqlx::query_as::<_, PaypalPlanView>(
            r#"
            SELECT
                provider_plan_id,
                provider_product_id,
                internal_plan_key,
                name,
                description,
                status,
                currency_code,
                amount_cents,
                interval_unit,
                interval_count,
                created_at,
                updated_at
            FROM paypal_plans
            ORDER BY updated_at DESC
            "#,
        )
        .fetch_all(&state.db)
        .await?,
    ))
}

async fn create_paypal_plan(
    State(state): State<db::AppState>,
    headers: HeaderMap,
    Json(payload): Json<CreatePaypalPlanRequest>,
) -> Result<Json<PaypalPlanView>, BackofficeError> {
    require_admin(&state, &headers)?;

    let created = payment::create_paypal_plan(
        &state.payment,
        payment::CreatePaypalPlanInput {
            provider_product_id: payload.provider_product_id,
            internal_plan_key: blank_to_none(payload.internal_plan_key.as_deref()),
            name: payload.name,
            description: payload.description,
            amount_cents: price_usd_to_cents(&payload.amount_usd)?,
            interval_unit: payload.interval_unit,
            interval_count: payload.interval_count,
        },
    )
    .await?;
    let plan = sqlx::query_as::<_, PaypalPlanView>(
        r#"
        INSERT INTO paypal_plans (
            provider_plan_id,
            provider_product_id,
            internal_plan_key,
            name,
            description,
            status,
            currency_code,
            amount_cents,
            interval_unit,
            interval_count,
            updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW())
        ON CONFLICT (provider_plan_id)
        DO UPDATE SET
            provider_product_id = EXCLUDED.provider_product_id,
            internal_plan_key = EXCLUDED.internal_plan_key,
            name = EXCLUDED.name,
            description = EXCLUDED.description,
            status = EXCLUDED.status,
            currency_code = EXCLUDED.currency_code,
            amount_cents = EXCLUDED.amount_cents,
            interval_unit = EXCLUDED.interval_unit,
            interval_count = EXCLUDED.interval_count,
            updated_at = NOW()
        RETURNING
            provider_plan_id,
            provider_product_id,
            internal_plan_key,
            name,
            description,
            status,
            currency_code,
            amount_cents,
            interval_unit,
            interval_count,
            created_at,
            updated_at
        "#,
    )
    .bind(created.provider_plan_id)
    .bind(created.provider_product_id)
    .bind(created.internal_plan_key)
    .bind(created.name)
    .bind(created.description)
    .bind(created.status)
    .bind(created.currency_code)
    .bind(created.amount_cents)
    .bind(created.interval_unit)
    .bind(created.interval_count)
    .fetch_one(&state.db)
    .await?;

    sync_payment_plan_checkout_metadata(&state.db, plan.internal_plan_key.as_deref(), &plan)
        .await?;

    Ok(Json(plan))
}

async fn update_paypal_plan(
    State(state): State<db::AppState>,
    headers: HeaderMap,
    Path(plan_id): Path<String>,
    Json(payload): Json<UpdatePaypalPlanRequest>,
) -> Result<Json<PaypalPlanView>, BackofficeError> {
    require_admin(&state, &headers)?;

    let plan = sqlx::query_as::<_, PaypalPlanView>(
        r#"
        UPDATE paypal_plans
        SET
            internal_plan_key = NULLIF($2, ''),
            name = $3,
            description = $4,
            amount_cents = $5,
            updated_at = NOW()
        WHERE provider_plan_id = $1
        RETURNING
            provider_plan_id,
            provider_product_id,
            internal_plan_key,
            name,
            description,
            status,
            currency_code,
            amount_cents,
            interval_unit,
            interval_count,
            created_at,
            updated_at
        "#,
    )
    .bind(plan_id)
    .bind(blank_to_none(payload.internal_plan_key.as_deref()))
    .bind(payload.name.trim())
    .bind(blank_to_none(payload.description.as_deref()))
    .bind(price_usd_to_cents(&payload.amount_usd)?)
    .fetch_optional(&state.db)
    .await?
    .ok_or(BackofficeError::NotFound("paypal_plan"))?;

    sync_payment_plan_checkout_metadata(&state.db, plan.internal_plan_key.as_deref(), &plan)
        .await?;

    Ok(Json(plan))
}

fn summarize_user(user: db::User, quota: db::UsageQuota) -> BackofficeUserSummary {
    BackofficeUserSummary {
        user_id: user.id,
        email: user.email,
        name: user.name,
        created_at: user.created_at,
        is_paid: user.is_paid,
        payment_source: user.payment_source,
        current_plan_key: user.current_plan_key,
        used_total: quota.used_total,
        used_monthly: quota.used_monthly,
        quota_monthly: quota.monthly_limit,
        unlimited: quota.is_unlimited,
    }
}

fn payment_plan_view(
    plan: db::PaymentPlan,
    paypal_plan_ids: Vec<String>,
    checkout_plan: Option<PaymentPlanCheckoutView>,
) -> PaymentPlanView {
    PaymentPlanView {
        id: plan.id,
        display_name: plan.display_name,
        description: plan.description,
        quota_monthly: plan.quota_monthly,
        benefits: plan.benefits,
        benefits_ar: plan.benefits_ar,
        active: plan.active,
        paypal_plan_ids,
        checkout_plan,
    }
}

async fn mapped_checkout_plan(
    pool: &sqlx::PgPool,
    plan_id: &str,
) -> Result<Option<PaymentPlanCheckoutView>, sqlx::Error> {
    sqlx::query_as::<_, PaymentPlanCheckoutView>(
        r#"
        SELECT
            provider_plan_id,
            amount_cents,
            currency_code,
            interval_unit,
            interval_count,
            status
        FROM paypal_plans
        WHERE internal_plan_key = $1
        ORDER BY CASE WHEN status = 'ACTIVE' THEN 0 ELSE 1 END, updated_at DESC
        LIMIT 1
        "#,
    )
    .bind(plan_id)
    .fetch_optional(pool)
    .await
}

async fn sync_payment_plan_checkout_metadata(
    pool: &sqlx::PgPool,
    internal_plan_key: Option<&str>,
    paypal_plan: &PaypalPlanView,
) -> Result<(), sqlx::Error> {
    let Some(internal_plan_key) = internal_plan_key else {
        return Ok(());
    };

    sqlx::query(
        r#"
        UPDATE payment_plans
        SET
            price_cents = $2,
            currency = $3,
            interval = $4,
            updated_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(internal_plan_key)
    .bind(paypal_plan.amount_cents)
    .bind(&paypal_plan.currency_code)
    .bind(paypal_interval_label(
        &paypal_plan.interval_unit,
        paypal_plan.interval_count,
    ))
    .execute(pool)
    .await?;

    Ok(())
}

fn paypal_interval_label(interval_unit: &str, interval_count: i32) -> String {
    if interval_count <= 1 {
        interval_unit.to_string()
    } else {
        format!("{interval_unit}:{interval_count}")
    }
}

fn required_env(name: &'static str) -> Result<String, BackofficeError> {
    env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or(BackofficeError::MissingEnv(name))
}

fn require_admin(
    state: &db::AppState,
    headers: &HeaderMap,
) -> Result<AdminTokenClaims, BackofficeError> {
    let token = headers
        .get(ADMIN_HEADER_NAME)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or(BackofficeError::Unauthorized)?;

    verify_admin_token(&state.oauth.jwt_secret, token)
}

fn sign_admin_token(secret: &str, email: &str) -> Result<String, BackofficeError> {
    let claims = AdminTokenClaims {
        email: email.to_string(),
        exp: Utc::now().timestamp() + ADMIN_TOKEN_TTL_SECONDS,
    };
    let payload = serde_json::to_string(&claims)?;
    let payload_hex = hex::encode(payload.as_bytes());
    let signature = hex::encode(hmac_sha256(secret.as_bytes(), payload_hex.as_bytes()));

    Ok(format!("{payload_hex}.{signature}"))
}

fn verify_admin_token(secret: &str, token: &str) -> Result<AdminTokenClaims, BackofficeError> {
    let (payload_hex, signature_hex) =
        token.split_once('.').ok_or(BackofficeError::Unauthorized)?;
    let expected = hex::encode(hmac_sha256(secret.as_bytes(), payload_hex.as_bytes()));
    if expected != signature_hex {
        return Err(BackofficeError::Unauthorized);
    }

    let payload = hex::decode(payload_hex).map_err(|_| BackofficeError::Unauthorized)?;
    let claims: AdminTokenClaims = serde_json::from_slice(&payload)?;
    if claims.exp <= Utc::now().timestamp() {
        return Err(BackofficeError::Unauthorized);
    }

    Ok(claims)
}

fn hmac_sha256(key: &[u8], value: &[u8]) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("admin token HMAC key must be valid");
    mac.update(value);
    mac.finalize().into_bytes().to_vec()
}

fn blank_to_none(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn optional_i64(value: Option<&str>) -> Result<Option<i64>, BackofficeError> {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => value
            .parse::<i64>()
            .map(Some)
            .map_err(|_| BackofficeError::Validation(format!("invalid integer: {value}"))),
        None => Ok(None),
    }
}

fn price_usd_to_cents(value: &str) -> Result<i64, BackofficeError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(BackofficeError::Validation(
            "price_usd is required".to_string(),
        ));
    }
    let (whole, fractional) = value.split_once('.').unwrap_or((value, "0"));
    let whole = whole
        .parse::<i64>()
        .map_err(|_| BackofficeError::Validation(format!("invalid price: {value}")))?;
    let mut cents = fractional.chars().take(2).collect::<String>();
    while cents.len() < 2 {
        cents.push('0');
    }
    let cents = cents
        .parse::<i64>()
        .map_err(|_| BackofficeError::Validation(format!("invalid price: {value}")))?;

    Ok((whole * 100) + cents)
}
