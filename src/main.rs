use std::{env, net::SocketAddr};

mod anthropic;
mod backoffice;
mod curriculum;
mod db;
mod oauth;
mod payment;
mod rate_limit;

use axum::{
    extract::{ConnectInfo, State},
    http::{
        header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, SET_COOKIE},
        HeaderName,
        HeaderMap, HeaderValue, Method, Request, StatusCode,
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tower::ServiceBuilder;
use tower_http::{
    cors::CorsLayer,
    trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer},
};
use tracing::{info, Level};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

const AUTH_COOKIE_NAME: &str = "homework_auth";

#[derive(Debug, Deserialize)]
struct ExplainRequest {
    education_type: String,
    subject: String,
    grade: String,
    age: u8,
    topic: String,
}

impl ExplainRequest {
    fn validate(&self) -> Result<(), String> {
        if self.age < 6 || self.age > 25 {
            return Err("Age must be between 6 and 25".to_string());
        }

        if ![
            "general",
            "languages",
            "international",
            "experimental",
            "azhar",
            "stem",
        ]
        .contains(&self.education_type.as_str())
        {
            return Err("Invalid education type".to_string());
        }

        if self.topic.trim().is_empty() {
            return Err("Topic cannot be empty".to_string());
        }

        if self.topic.len() > 500 {
            return Err("Topic is too long (max 500 characters)".to_string());
        }

        if self.subject.trim().is_empty() || self.grade.trim().is_empty() {
            return Err("Subject and grade are required".to_string());
        }

        Ok(())
    }
}

#[derive(Debug, Deserialize)]
struct GoogleAuthRequest {
    credential: String,
}

#[derive(Debug, Serialize)]
struct AuthResponse {
    token: String,
    user: db::User,
    redirect: &'static str,
}

#[derive(Debug, Serialize)]
struct ExplainResponse {
    explanation: String,
}

#[derive(Debug, Serialize)]
struct UsageResponse {
    used: i64,
    limit: i64,
    unlimited: bool,
    is_paid: bool,
}

#[derive(Debug, Serialize)]
struct PaymentStatusResponse {
    is_paid: bool,
}

#[derive(Debug, Serialize)]
struct PaymentVerifyResponse {
    ok: bool,
    is_paid: bool,
    token: String,
    user: db::User,
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
}

#[derive(Debug)]
enum ApiError {
    Unauthorized,
    RateLimited,
    UpgradeRequired,
    UnknownPaymentOrder,
    ValidationError(String),
    Database(sqlx::Error),
    Anthropic(anthropic::AppError),
    OAuth(oauth::OAuthError),
    Payment(payment::PaymentError),
}

#[tokio::main]
async fn main() {
    dotenvy::from_filename(".env.local").ok();
    dotenvy::dotenv().ok();
    init_tracing();

    let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = env::var("PORT")
        .ok()
        .and_then(|port| port.parse::<u16>().ok())
        .unwrap_or(8080);
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .expect("HOST and PORT must form a valid socket address");
    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be configured");
    let db = db::connect(&database_url)
        .await
        .expect("failed to connect to Postgres");
    db::init_schema(&db)
        .await
        .expect("failed to initialize database schema");
    let payment = payment::PaypalConfig::from_env().expect("failed to load PayPal configuration");
    let oauth = oauth::OAuthConfig::from_env().expect("failed to load Google OAuth configuration");

    let state = db::AppState {
        db,
        payment,
        oauth,
        rate_limiter: rate_limit::RateLimiter::default(),
    };

    let cors = CorsLayer::new()
        .allow_origin([
            "http://localhost:3000"
                .parse::<HeaderValue>()
                .expect("localhost:3000 CORS origin must be valid"),
            "http://localhost:5173"
                .parse::<HeaderValue>()
                .expect("localhost:5173 CORS origin must be valid"),
            "http://127.0.0.1:5173"
                .parse::<HeaderValue>()
                .expect("127.0.0.1:5173 CORS origin must be valid"),
            "http://localhost:5174"
                .parse::<HeaderValue>()
                .expect("localhost:5174 CORS origin must be valid"),
            "http://127.0.0.1:5174"
                .parse::<HeaderValue>()
                .expect("127.0.0.1:5174 CORS origin must be valid"),
            "https://homeworkexplainet.online"
                .parse::<HeaderValue>()
                .expect("127.0.0.1:5174 CORS origin must be valid"),
        ])
        .allow_methods([Method::GET, Method::POST, Method::DELETE])
        .allow_headers([
            CONTENT_TYPE,
            AUTHORIZATION,
            HeaderName::from_static("x-homework-admin-token"),
        ])
        .allow_credentials(true);

    let app = Router::new()
        .route("/health", get(health))
        .route("/api/auth/google", post(google_auth))
        .route("/api/auth/me", get(auth_me))
        .route("/api/auth/logout", post(auth_logout))
        .route("/api/curriculum", get(curriculum))
        .route("/api/plans", get(plans))
        .route("/api/payment/initiate", post(initiate_payment))
        .route("/api/payment/verify", post(verify_payment))
        .route("/api/payment/capture", post(verify_payment))
        .route("/api/payment/webhook", post(payment_webhook))
        .route("/api/payment/status", get(payment_status))
        .route("/api/usage", get(usage))
        .route("/api/explain", post(explain))
        .merge(backoffice::router())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            enforce_rate_limit,
        ))
        .layer(
            ServiceBuilder::new()
                .layer(
                    TraceLayer::new_for_http()
                        .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                        .on_response(DefaultOnResponse::new().level(Level::INFO)),
                )
                .layer(cors),
        )
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("failed to bind HTTP listener");

    info!(%addr, "listening");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .expect("server failed unexpectedly");
}

async fn google_auth(
    State(state): State<db::AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(payload): Json<GoogleAuthRequest>,
) -> Result<(HeaderMap, Json<AuthResponse>), ApiError> {
    let profile = oauth::verify_google_credential(&state.oauth, &payload.credential).await?;
    let user = db::create_or_update_google_user(
        &state.db,
        &profile.google_id,
        &profile.email,
        &profile.name,
        profile.picture.as_deref(),
    )
    .await?;
    let client_key = anonymous_client_key(&headers, addr);
    db::transfer_anonymous_usage_to_user(&state.db, &client_key, user.id).await?;
    let user = db::user_by_id(&state.db, user.id)
        .await?
        .ok_or(ApiError::Unauthorized)?;
    let token = oauth::create_jwt(user.id, &state.oauth.jwt_secret)?;
    let quota = db::usage_quota_for_user(&state.db, &user).await?;
    let redirect = if quota.is_exceeded() {
        "checkout"
    } else {
        "home"
    };

    Ok((
        auth_response_headers(&token),
        Json(AuthResponse {
            token,
            user,
            redirect,
        }),
    ))
}

async fn auth_me(
    State(state): State<db::AppState>,
    headers: HeaderMap,
) -> Result<Json<db::User>, ApiError> {
    Ok(Json(authenticated_user(&state, &headers).await?))
}

async fn auth_logout() -> (HeaderMap, Json<serde_json::Value>) {
    let mut headers = HeaderMap::new();
    headers.insert(
        SET_COOKIE,
        HeaderValue::from_str(&expired_auth_cookie()).expect("auth cookie header must be valid"),
    );

    (headers, Json(json!({ "ok": true })))
}

async fn explain(
    State(state): State<db::AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(payload): Json<ExplainRequest>,
) -> Result<Json<ExplainResponse>, ApiError> {
    let user = optional_authenticated_user(&state, &headers).await?;
    payload.validate().map_err(ApiError::ValidationError)?;

    if let Some(user) = &user {
        let quota = db::usage_quota_for_user(&state.db, user).await?;
        if quota.is_exceeded() {
            return Err(ApiError::UpgradeRequired);
        }
    } else {
        let client_key = anonymous_client_key(&headers, addr);
        let used = db::anonymous_usage_count(&state.db, &client_key).await?;
        if used >= db::FREE_USAGE_LIMIT {
            return Err(ApiError::UpgradeRequired);
        }
    }

    let explanation = match anthropic::explain(
        &payload.education_type,
        &payload.subject,
        &payload.grade,
        payload.age,
        &payload.topic,
        curriculum::get_curriculum_context(
            &payload.education_type,
            &payload.grade,
            &payload.subject,
        ),
    )
    .await
    {
        Ok(explanation) => explanation,
        Err(error) => {
            if let Some(user) = &user {
                let _ = db::record_topic_request(
                    &state.db,
                    user.id,
                    &payload.education_type,
                    &payload.grade,
                    &payload.subject,
                    &payload.topic,
                    payload.age,
                    false,
                    Some(&error.to_string()),
                )
                .await;
            }
            return Err(error.into());
        }
    };

    if let Some(user) = &user {
        db::record_topic_request(
            &state.db,
            user.id,
            &payload.education_type,
            &payload.grade,
            &payload.subject,
            &payload.topic,
            payload.age,
            true,
            None,
        )
        .await?;
        db::record_usage(&state.db, user.id).await?;
    } else {
        let client_key = anonymous_client_key(&headers, addr);
        db::record_anonymous_usage(&state.db, &client_key).await?;
    }

    Ok(Json(ExplainResponse { explanation }))
}

async fn curriculum() -> Json<curriculum::Curriculum> {
    Json(curriculum::curriculum())
}

async fn plans(
    State(state): State<db::AppState>,
) -> Result<Json<Vec<db::PublicPlanOption>>, ApiError> {
    let plans = db::list_public_plan_options(&state.db).await?;
    Ok(Json(plans))
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

async fn usage(
    State(state): State<db::AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Json<UsageResponse>, ApiError> {
    let user = optional_authenticated_user(&state, &headers).await?;
    let (used, limit, unlimited, is_paid) = if let Some(user) = user {
        let quota = db::usage_quota_for_user(&state.db, &user).await?;
        (
            quota.effective_used(),
            quota.effective_limit().unwrap_or(-1),
            quota.is_unlimited,
            user.is_paid,
        )
    } else {
        let client_key = anonymous_client_key(&headers, addr);
        (
            db::anonymous_usage_count(&state.db, &client_key).await?,
            db::FREE_USAGE_LIMIT,
            false,
            false,
        )
    };

    Ok(Json(UsageResponse {
        used,
        limit,
        unlimited,
        is_paid,
    }))
}

async fn initiate_payment(
    State(state): State<db::AppState>,
    headers: HeaderMap,
) -> Result<Json<payment::InitiatePaymentResult>, ApiError> {
    let user = authenticated_user(&state, &headers).await?;
    let checkout_plan = db::active_checkout_plan(&state.db).await?;
    let mut payment_config = state.payment.clone();

    let checkout_plan = checkout_plan.ok_or_else(|| {
        ApiError::ValidationError(
            "no active PayPal plan is mapped to an active local plan".to_string(),
        )
    })?;
    payment_config.amount = amount_from_cents(checkout_plan.amount_cents);
    payment_config.currency = checkout_plan.currency_code.clone();

    let payment = payment::initiate_payment(&payment_config, &user).await?;

    db::create_payment_order(
        &state.db,
        user.id,
        &payment.paypal_order_id,
        &payment.merchant_order_id,
        &payment.amount,
        &payment.currency,
        Some(checkout_plan.internal_plan_key.as_str()),
        Some(checkout_plan.provider_plan_id.as_str()),
    )
    .await?;

    Ok(Json(payment))
}

async fn verify_payment(
    State(state): State<db::AppState>,
    Json(payload): Json<payment::CapturePaymentRequest>,
) -> Result<(HeaderMap, Json<PaymentVerifyResponse>), ApiError> {
    let capture = payment::capture_payment(&state.payment, &payload.order_id).await?;
    db::update_payment_order_status(&state.db, &payload.order_id, &capture.status).await?;
    let user = db::mark_user_paid_for_paypal_order(&state.db, &payload.order_id)
        .await?
        .ok_or(ApiError::UnknownPaymentOrder)?;
    let token = oauth::create_jwt(user.id, &state.oauth.jwt_secret)?;

    Ok((
        auth_response_headers(&token),
        Json(PaymentVerifyResponse {
            ok: true,
            is_paid: user.is_paid,
            token,
            user,
        }),
    ))
}

async fn payment_status(
    State(state): State<db::AppState>,
    headers: HeaderMap,
) -> Result<Json<PaymentStatusResponse>, ApiError> {
    let user = authenticated_user(&state, &headers).await?;

    Ok(Json(PaymentStatusResponse {
        is_paid: user.is_paid,
    }))
}

async fn payment_webhook(
    State(state): State<db::AppState>,
    Json(payload): Json<payment::WebhookEvent>,
) -> Result<Json<serde_json::Value>, ApiError> {
    payment::handle_webhook(&state.db, payload).await?;

    Ok(Json(json!({ "ok": true })))
}

async fn enforce_rate_limit(
    State(state): State<db::AppState>,
    request: Request<axum::body::Body>,
    next: Next,
) -> Result<Response, ApiError> {
    let ip = request_ip(&request);

    if !state.rate_limiter.check(ip).await {
        return Err(ApiError::RateLimited);
    }

    Ok(next.run(request).await)
}

async fn authenticated_user(
    state: &db::AppState,
    headers: &HeaderMap,
) -> Result<db::User, ApiError> {
    let token = auth_token(headers).ok_or(ApiError::Unauthorized)?;
    let user_id = oauth::verify_jwt(token, &state.oauth.jwt_secret)?;
    db::user_by_id(&state.db, user_id)
        .await?
        .ok_or(ApiError::Unauthorized)
}

async fn optional_authenticated_user(
    state: &db::AppState,
    headers: &HeaderMap,
) -> Result<Option<db::User>, ApiError> {
    let Some(token) = auth_token(headers) else {
        return Ok(None);
    };
    let user_id = oauth::verify_jwt(token, &state.oauth.jwt_secret)?;
    db::user_by_id(&state.db, user_id)
        .await?
        .map(Some)
        .ok_or(ApiError::Unauthorized)
}

fn auth_token(headers: &HeaderMap) -> Option<&str> {
    bearer_token(headers).or_else(|| cookie_token(headers))
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn cookie_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(COOKIE)
        .and_then(|value| value.to_str().ok())
        .and_then(|cookies| {
            cookies.split(';').find_map(|cookie| {
                let (name, value) = cookie.trim().split_once('=')?;
                (name == AUTH_COOKIE_NAME && !value.is_empty()).then_some(value)
            })
        })
}

fn request_ip(request: &Request<axum::body::Body>) -> std::net::IpAddr {
    request
        .headers()
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .and_then(|value| value.trim().parse().ok())
        .or_else(|| {
            request
                .extensions()
                .get::<ConnectInfo<SocketAddr>>()
                .map(|connect_info| connect_info.0.ip())
        })
        .unwrap_or(std::net::IpAddr::from([0, 0, 0, 0]))
}

fn anonymous_client_key(headers: &HeaderMap, addr: SocketAddr) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| addr.ip().to_string())
}

fn auth_response_headers(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        SET_COOKIE,
        HeaderValue::from_str(&auth_cookie(token)).expect("auth cookie header must be valid"),
    );
    headers
}

fn auth_cookie(token: &str) -> String {
    format!(
        "{AUTH_COOKIE_NAME}={token}; Path=/; Max-Age=604800; HttpOnly; SameSite=Lax{}",
        secure_cookie_suffix()
    )
}

fn expired_auth_cookie() -> String {
    format!(
        "{AUTH_COOKIE_NAME}=; Path=/; Max-Age=0; HttpOnly; SameSite=Lax{}",
        secure_cookie_suffix()
    )
}

fn secure_cookie_suffix() -> &'static str {
    match env::var("AUTH_COOKIE_SECURE") {
        Ok(value) if value.eq_ignore_ascii_case("true") => "; Secure",
        _ => "",
    }
}

fn amount_from_cents(cents: i64) -> String {
    let whole = cents / 100;
    let fractional = cents.abs() % 100;
    format!("{whole}.{fractional:02}")
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

impl From<anthropic::AppError> for ApiError {
    fn from(error: anthropic::AppError) -> Self {
        Self::Anthropic(error)
    }
}

impl From<oauth::OAuthError> for ApiError {
    fn from(error: oauth::OAuthError) -> Self {
        Self::OAuth(error)
    }
}

impl From<payment::PaymentError> for ApiError {
    fn from(error: payment::PaymentError) -> Self {
        Self::Payment(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            Self::UpgradeRequired => StatusCode::PAYMENT_REQUIRED,
            Self::UnknownPaymentOrder => StatusCode::NOT_FOUND,
            Self::ValidationError(_) => StatusCode::BAD_REQUEST,
            Self::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Anthropic(anthropic::AppError::MissingAnthropicApiKey) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            Self::Anthropic(anthropic::AppError::Request(_)) => StatusCode::BAD_GATEWAY,
            Self::Anthropic(anthropic::AppError::ApiStatus { status, .. }) => {
                StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY)
            }
            Self::Anthropic(anthropic::AppError::MissingExplanation) => StatusCode::BAD_GATEWAY,
            Self::OAuth(oauth::OAuthError::MissingEnv(_)) => StatusCode::INTERNAL_SERVER_ERROR,
            Self::OAuth(oauth::OAuthError::Request(_))
            | Self::OAuth(oauth::OAuthError::GoogleStatus { .. }) => StatusCode::BAD_GATEWAY,
            Self::OAuth(oauth::OAuthError::InvalidGoogleToken(_))
            | Self::OAuth(oauth::OAuthError::InvalidJwt)
            | Self::OAuth(oauth::OAuthError::Json(_)) => StatusCode::UNAUTHORIZED,
            Self::Payment(payment::PaymentError::MissingEnv(_)) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            Self::Payment(payment::PaymentError::Request(_))
            | Self::Payment(payment::PaymentError::ApiStatus { .. })
            | Self::Payment(payment::PaymentError::MissingField(_)) => StatusCode::BAD_GATEWAY,
            Self::Payment(payment::PaymentError::InvalidOrderStatus(_)) => StatusCode::BAD_REQUEST,
            Self::Payment(payment::PaymentError::Database(_)) => StatusCode::INTERNAL_SERVER_ERROR,
        };

        let error = match &self {
            Self::Unauthorized => "unauthorized".to_string(),
            Self::RateLimited => "rate_limited".to_string(),
            Self::UpgradeRequired => "upgrade_required".to_string(),
            Self::UnknownPaymentOrder => "unknown_payment_order".to_string(),
            Self::ValidationError(message) => format!("validation_error: {message}"),
            Self::Database(error) => format!("database_error: {error}"),
            Self::Anthropic(error) => error.to_string(),
            Self::OAuth(error) => error.to_string(),
            Self::Payment(error) => error.to_string(),
        };

        (status, Json(json!({ "error": error }))).into_response()
    }
}

fn init_tracing() {
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(tracing_subscriber::fmt::layer())
        .init();
}

async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "failed to listen for shutdown signal");
        return;
    }

    info!("shutdown signal received");
}
