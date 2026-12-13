use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{postgres::PgPoolOptions, FromRow, PgPool};

use crate::rate_limit::RateLimiter;

pub const FREE_USAGE_LIMIT: i64 = 3;

#[derive(Clone, Debug, FromRow, Serialize)]
pub struct User {
    pub id: i64,
    pub google_id: String,
    pub email: String,
    pub name: String,
    pub picture: Option<String>,
    pub created_at: DateTime<Utc>,
    pub is_paid: bool,
    pub current_plan_key: Option<String>,
    pub payment_source: Option<String>,
}

#[derive(Clone, Debug, FromRow, Serialize)]
pub struct PaymentPlan {
    pub id: String,
    pub display_name: String,
    pub description: Option<String>,
    pub price_cents: i64,
    pub currency: String,
    pub interval: String,
    pub quota_total: Option<i64>,
    pub quota_monthly: Option<i64>,
    pub benefits: Vec<String>,
    pub benefits_ar: Vec<String>,
    pub active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, FromRow)]
pub struct ActiveCheckoutPlan {
    pub internal_plan_key: String,
    pub provider_plan_id: String,
    pub amount_cents: i64,
    pub currency_code: String,
}

#[derive(Clone, Debug, FromRow)]
pub struct PaypalPlanSnapshot {
    pub provider_plan_id: String,
    pub amount_cents: i64,
    pub currency_code: String,
    pub interval_unit: String,
    pub interval_count: i32,
}

#[derive(Clone, Debug, FromRow, Serialize)]
pub struct PublicPlanOption {
    pub plan_key: String,
    pub display_name: String,
    pub description: Option<String>,
    pub quota_monthly: Option<i64>,
    pub benefits: Vec<String>,
    pub benefits_ar: Vec<String>,
    pub provider_plan_id: String,
    pub amount_cents: i64,
    pub currency_code: String,
    pub interval_unit: String,
    pub interval_count: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct UsageQuota {
    pub used_total: i64,
    pub used_monthly: i64,
    pub total_limit: Option<i64>,
    pub monthly_limit: Option<i64>,
    pub is_paid: bool,
    pub is_unlimited: bool,
}

impl UsageQuota {
    pub fn effective_used(&self) -> i64 {
        if self.monthly_limit.is_some() {
            self.used_monthly
        } else {
            self.used_total
        }
    }

    pub fn effective_limit(&self) -> Option<i64> {
        self.monthly_limit.or(self.total_limit)
    }

    pub fn is_exceeded(&self) -> bool {
        if self.is_unlimited {
            return false;
        }

        self.total_limit
            .is_some_and(|limit| self.used_total >= limit)
            || self
                .monthly_limit
                .is_some_and(|limit| self.used_monthly >= limit)
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub payment: crate::payment::PaypalConfig,
    pub oauth: crate::oauth::OAuthConfig,
    pub rate_limiter: RateLimiter,
}

pub async fn connect(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await
}

pub async fn init_schema(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(include_str!("../migrations/0001_auth_usage.sql"))
        .execute(pool)
        .await?;
    sqlx::raw_sql(include_str!("../migrations/0002_payment_orders.sql"))
        .execute(pool)
        .await?;
    sqlx::raw_sql(include_str!("../migrations/0003_paypal_orders.sql"))
        .execute(pool)
        .await?;
    sqlx::raw_sql(include_str!("../migrations/0004_topic_analytics.sql"))
        .execute(pool)
        .await?;
    sqlx::raw_sql(include_str!("../migrations/0005_webhook_events.sql"))
        .execute(pool)
        .await?;
    sqlx::raw_sql(include_str!("../migrations/0006_data_quality.sql"))
        .execute(pool)
        .await?;
    sqlx::raw_sql(include_str!("../migrations/0008_google_auth_clean.sql"))
        .execute(pool)
        .await?;
    sqlx::raw_sql(include_str!("../migrations/0009_anonymous_usage.sql"))
        .execute(pool)
        .await?;
    sqlx::raw_sql(include_str!("../migrations/0010_backoffice_quota.sql"))
        .execute(pool)
        .await?;
    sqlx::raw_sql(include_str!("../migrations/0011_benefits_ar.sql"))
        .execute(pool)
        .await?;

    Ok(())
}

pub async fn user_by_id(pool: &PgPool, user_id: i64) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(USER_SELECT_BY_ID)
        .bind(user_id)
        .fetch_optional(pool)
        .await
}

pub async fn create_or_update_google_user(
    pool: &PgPool,
    google_id: &str,
    email: &str,
    name: &str,
    picture: Option<&str>,
) -> Result<User, sqlx::Error> {
    sqlx::query_as::<_, User>(
        r#"
        INSERT INTO users (google_id, email, name, picture, is_paid)
        VALUES ($1, $2, $3, $4, FALSE)
        ON CONFLICT (google_id)
        DO UPDATE SET
            email = EXCLUDED.email,
            name = EXCLUDED.name,
            picture = EXCLUDED.picture,
            updated_at = NOW()
        RETURNING
            id,
            google_id,
            email,
            COALESCE(name, email) AS name,
            picture,
            created_at,
            is_paid,
            current_plan_key,
            payment_source
        "#,
    )
    .bind(google_id)
    .bind(email)
    .bind(name)
    .bind(picture)
    .fetch_one(pool)
    .await
}

pub async fn usage_count(pool: &PgPool, user_id: i64) -> Result<i64, sqlx::Error> {
    let (used,) = sqlx::query_as::<_, (i64,)>("SELECT COUNT(*) FROM usage WHERE user_id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await?;

    Ok(used)
}

pub async fn monthly_usage_count(pool: &PgPool, user_id: i64) -> Result<i64, sqlx::Error> {
    let (used,) = sqlx::query_as::<_, (i64,)>(
        r#"
        SELECT COUNT(*)
        FROM usage
        WHERE user_id = $1
          AND created_at >= DATE_TRUNC('month', NOW())
        "#,
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?;

    Ok(used)
}

pub async fn anonymous_usage_count(pool: &PgPool, client_key: &str) -> Result<i64, sqlx::Error> {
    let (used,) =
        sqlx::query_as::<_, (i64,)>("SELECT COUNT(*) FROM anonymous_usage WHERE client_key = $1")
            .bind(client_key)
            .fetch_one(pool)
            .await?;

    Ok(used)
}

pub async fn record_usage(pool: &PgPool, user_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO usage (user_id) VALUES ($1)")
        .bind(user_id)
        .execute(pool)
        .await?;

    sqlx::query(
        r#"
        UPDATE users
        SET
            last_used_at = NOW(),
            explanation_count = COALESCE(explanation_count, 0) + 1,
            updated_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(user_id)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn record_anonymous_usage(pool: &PgPool, client_key: &str) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO anonymous_usage (client_key) VALUES ($1)")
        .bind(client_key)
        .execute(pool)
        .await?;

    Ok(())
}

pub async fn transfer_anonymous_usage_to_user(
    pool: &PgPool,
    client_key: &str,
    user_id: i64,
) -> Result<i64, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let (anonymous_count,) =
        sqlx::query_as::<_, (i64,)>("SELECT COUNT(*) FROM anonymous_usage WHERE client_key = $1")
            .bind(client_key)
            .fetch_one(&mut *transaction)
            .await?;

    if anonymous_count > 0 {
        sqlx::query(
            r#"
            INSERT INTO usage (user_id, created_at)
            SELECT $1, created_at
            FROM anonymous_usage
            WHERE client_key = $2
            "#,
        )
        .bind(user_id)
        .bind(client_key)
        .execute(&mut *transaction)
        .await?;

        sqlx::query(
            r#"
            UPDATE users
            SET
                last_used_at = NOW(),
                explanation_count = COALESCE(explanation_count, 0) + $2,
                updated_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(user_id)
        .bind(anonymous_count as i32)
        .execute(&mut *transaction)
        .await?;

        sqlx::query("DELETE FROM anonymous_usage WHERE client_key = $1")
            .bind(client_key)
            .execute(&mut *transaction)
            .await?;
    }

    transaction.commit().await?;

    Ok(anonymous_count)
}

pub async fn record_topic_request(
    pool: &PgPool,
    user_id: i64,
    education_type: &str,
    grade: &str,
    subject: &str,
    topic: &str,
    age: u8,
    success: bool,
    error_message: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO topic_requests (
            user_id,
            education_type,
            grade,
            subject,
            topic_text,
            age,
            success,
            error_message
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(user_id)
    .bind(education_type)
    .bind(grade)
    .bind(subject)
    .bind(topic)
    .bind(age as i32)
    .bind(success)
    .bind(error_message)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn create_payment_order(
    pool: &PgPool,
    user_id: i64,
    paypal_order_id: &str,
    merchant_order_id: &str,
    amount: &str,
    currency: &str,
    internal_plan_key: Option<&str>,
    provider_plan_id: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO paypal_orders (
            user_id,
            paypal_order_id,
            merchant_order_id,
            amount,
            currency,
            internal_plan_key,
            provider_plan_id,
            status
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, 'CREATED')
        ON CONFLICT (paypal_order_id)
        DO UPDATE SET
            status = EXCLUDED.status,
            amount = EXCLUDED.amount,
            currency = EXCLUDED.currency,
            internal_plan_key = COALESCE(EXCLUDED.internal_plan_key, paypal_orders.internal_plan_key),
            provider_plan_id = COALESCE(EXCLUDED.provider_plan_id, paypal_orders.provider_plan_id)
        "#,
    )
    .bind(user_id)
    .bind(paypal_order_id)
    .bind(merchant_order_id)
    .bind(amount)
    .bind(currency)
    .bind(internal_plan_key)
    .bind(provider_plan_id)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn update_payment_order_status(
    pool: &PgPool,
    paypal_order_id: &str,
    status: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE paypal_orders
        SET
            status = $1,
            completed_at = CASE WHEN $1 = 'COMPLETED' THEN NOW() ELSE completed_at END
        WHERE paypal_order_id = $2
        "#,
    )
    .bind(status)
    .bind(paypal_order_id)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn mark_user_paid_for_paypal_order(
    pool: &PgPool,
    paypal_order_id: &str,
) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>(
        r#"
        UPDATE users
        SET
            is_paid = TRUE,
            current_plan_key = COALESCE(paypal_orders.internal_plan_key, users.current_plan_key),
            payment_source = 'paypal',
            paid_at = COALESCE(users.paid_at, NOW()),
            subscription_type = 'lifetime',
            subscription_expires_at = NULL,
            updated_at = NOW()
        FROM paypal_orders
        WHERE users.id = paypal_orders.user_id
          AND paypal_orders.paypal_order_id = $1
        RETURNING
            users.id,
            users.google_id,
            users.email,
            COALESCE(users.name, users.email) AS name,
            users.picture,
            users.created_at,
            users.is_paid,
            users.current_plan_key,
            users.payment_source
        "#,
    )
    .bind(paypal_order_id)
    .fetch_optional(pool)
    .await
}

pub async fn active_checkout_plan(
    pool: &PgPool,
) -> Result<Option<ActiveCheckoutPlan>, sqlx::Error> {
    sqlx::query_as::<_, ActiveCheckoutPlan>(
        r#"
        SELECT
            payment_plans.id AS internal_plan_key,
            paypal_plans.provider_plan_id,
            paypal_plans.amount_cents,
            paypal_plans.currency_code
        FROM payment_plans
        INNER JOIN paypal_plans ON paypal_plans.internal_plan_key = payment_plans.id
        WHERE payment_plans.active = TRUE
          AND paypal_plans.status = 'ACTIVE'
        ORDER BY payment_plans.created_at ASC, paypal_plans.updated_at DESC
        LIMIT 1
        "#,
    )
    .fetch_optional(pool)
    .await
}

pub async fn checkout_plan_for_key(
    pool: &PgPool,
    plan_key: &str,
) -> Result<Option<ActiveCheckoutPlan>, sqlx::Error> {
    sqlx::query_as::<_, ActiveCheckoutPlan>(
        r#"
        SELECT
            payment_plans.id AS internal_plan_key,
            paypal_plans.provider_plan_id,
            paypal_plans.amount_cents,
            paypal_plans.currency_code
        FROM payment_plans
        INNER JOIN paypal_plans ON paypal_plans.internal_plan_key = payment_plans.id
        WHERE payment_plans.id = $1
          AND payment_plans.active = TRUE
          AND paypal_plans.status = 'ACTIVE'
        ORDER BY paypal_plans.updated_at DESC
        LIMIT 1
        "#,
    )
    .bind(plan_key)
    .fetch_optional(pool)
    .await
}

pub async fn list_public_plan_options(pool: &PgPool) -> Result<Vec<PublicPlanOption>, sqlx::Error> {
    sqlx::query_as::<_, PublicPlanOption>(
        r#"
        SELECT
            payment_plans.id AS plan_key,
            payment_plans.display_name,
            payment_plans.description,
            payment_plans.quota_monthly,
            payment_plans.benefits,
            payment_plans.benefits_ar,
            paypal_plans.provider_plan_id,
            paypal_plans.amount_cents,
            paypal_plans.currency_code,
            paypal_plans.interval_unit,
            paypal_plans.interval_count
        FROM payment_plans
        INNER JOIN paypal_plans ON paypal_plans.internal_plan_key = payment_plans.id
        WHERE payment_plans.active = TRUE
          AND paypal_plans.status = 'ACTIVE'
        ORDER BY paypal_plans.amount_cents ASC, payment_plans.created_at ASC
        "#,
    )
    .fetch_all(pool)
    .await
}

pub async fn primary_paypal_plan_for_internal_key(
    pool: &PgPool,
    internal_plan_key: &str,
) -> Result<Option<PaypalPlanSnapshot>, sqlx::Error> {
    sqlx::query_as::<_, PaypalPlanSnapshot>(
        r#"
        SELECT
            provider_plan_id,
            amount_cents,
            currency_code,
            interval_unit,
            interval_count
        FROM paypal_plans
        WHERE internal_plan_key = $1
          AND status = 'ACTIVE'
        ORDER BY updated_at DESC, created_at DESC
        LIMIT 1
        "#,
    )
    .bind(internal_plan_key)
    .fetch_optional(pool)
    .await
}

pub async fn payment_plan_by_id(
    pool: &PgPool,
    plan_id: &str,
) -> Result<Option<PaymentPlan>, sqlx::Error> {
    sqlx::query_as::<_, PaymentPlan>(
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
        WHERE id = $1
        "#,
    )
    .bind(plan_id)
    .fetch_optional(pool)
    .await
}

pub async fn usage_quota_for_user(pool: &PgPool, user: &User) -> Result<UsageQuota, sqlx::Error> {
    let used_total = usage_count(pool, user.id).await?;
    let used_monthly = monthly_usage_count(pool, user.id).await?;

    if !user.is_paid {
        return Ok(UsageQuota {
            used_total,
            used_monthly,
            total_limit: Some(FREE_USAGE_LIMIT),
            monthly_limit: None,
            is_paid: false,
            is_unlimited: false,
        });
    }

    let plan = match &user.current_plan_key {
        Some(plan_key) => payment_plan_by_id(pool, plan_key).await?,
        None => None,
    };

    let (total_limit, monthly_limit, is_unlimited) = match plan {
        Some(plan) => {
            let unlimited = plan.quota_monthly.is_none();
            (None, plan.quota_monthly, unlimited)
        }
        None => (None, None, true),
    };

    Ok(UsageQuota {
        used_total,
        used_monthly,
        total_limit,
        monthly_limit,
        is_paid: true,
        is_unlimited,
    })
}

const USER_SELECT_BY_ID: &str = r#"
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
    WHERE id = $1
"#;
