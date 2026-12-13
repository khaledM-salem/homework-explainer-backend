ALTER TABLE users ADD COLUMN IF NOT EXISTS current_plan_key TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS payment_source TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS paid_at TIMESTAMPTZ;

ALTER TABLE paypal_orders ADD COLUMN IF NOT EXISTS internal_plan_key TEXT;
ALTER TABLE paypal_orders ADD COLUMN IF NOT EXISTS provider_plan_id TEXT;

CREATE TABLE IF NOT EXISTS payment_plans (
    id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    description TEXT,
    price_cents BIGINT NOT NULL,
    currency TEXT NOT NULL DEFAULT 'USD',
    interval TEXT NOT NULL DEFAULT 'ONE_TIME',
    quota_total BIGINT,
    quota_monthly BIGINT,
    benefits TEXT[] NOT NULL DEFAULT '{}',
    active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS paypal_products (
    provider_product_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT,
    product_type TEXT NOT NULL DEFAULT 'SERVICE',
    category TEXT,
    home_url TEXT,
    image_url TEXT,
    status TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS paypal_plans (
    provider_plan_id TEXT PRIMARY KEY,
    provider_product_id TEXT NOT NULL REFERENCES paypal_products(provider_product_id) ON DELETE CASCADE,
    internal_plan_key TEXT REFERENCES payment_plans(id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    description TEXT,
    status TEXT NOT NULL,
    currency_code TEXT NOT NULL,
    amount_cents BIGINT NOT NULL,
    interval_unit TEXT NOT NULL,
    interval_count INT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_payment_plans_active ON payment_plans(active, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_paypal_plans_internal_plan_key ON paypal_plans(internal_plan_key);
CREATE INDEX IF NOT EXISTS idx_paypal_orders_internal_plan_key ON paypal_orders(internal_plan_key);

INSERT INTO payment_plans (
    id,
    display_name,
    description,
    price_cents,
    currency,
    interval,
    quota_total,
    quota_monthly,
    benefits,
    active
)
SELECT
    'lifetime-unlimited',
    'Lifetime access',
    'One-time payment with unlimited explanations.',
    100,
    'USD',
    'ONE_TIME',
    NULL,
    NULL,
    ARRAY['Unlimited explanations', 'Lifetime access'],
    TRUE
WHERE NOT EXISTS (
    SELECT 1 FROM payment_plans WHERE id = 'lifetime-unlimited'
);

UPDATE users
SET
    current_plan_key = COALESCE(current_plan_key, 'lifetime-unlimited'),
    payment_source = COALESCE(payment_source, 'paypal'),
    paid_at = COALESCE(paid_at, NOW())
WHERE is_paid = TRUE;