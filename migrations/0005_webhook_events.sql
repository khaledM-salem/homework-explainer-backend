-- Track webhook events for debugging and reliability
CREATE TABLE IF NOT EXISTS webhook_events (
    id BIGSERIAL PRIMARY KEY,
    event_type VARCHAR(100) NOT NULL,
    paypal_order_id VARCHAR(100),
    payload JSONB NOT NULL,
    processed BOOLEAN DEFAULT FALSE,
    processed_at TIMESTAMP,
    error_message TEXT,
    retry_count INT DEFAULT 0,
    created_at TIMESTAMP DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_webhook_events_order 
    ON webhook_events(paypal_order_id);

CREATE INDEX IF NOT EXISTS idx_webhook_events_processing 
    ON webhook_events(processed, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_webhook_events_type 
    ON webhook_events(event_type, created_at DESC);

-- Enhance paypal_orders table with more tracking
ALTER TABLE paypal_orders ADD COLUMN IF NOT EXISTS webhook_received BOOLEAN DEFAULT FALSE;
ALTER TABLE paypal_orders ADD COLUMN IF NOT EXISTS webhook_received_at TIMESTAMP;
ALTER TABLE paypal_orders ADD COLUMN IF NOT EXISTS completed_at TIMESTAMP;

-- Add subscription expiry tracking to users
ALTER TABLE users ADD COLUMN IF NOT EXISTS subscription_expires_at TIMESTAMP;
ALTER TABLE users ADD COLUMN IF NOT EXISTS subscription_type VARCHAR(50) DEFAULT 'lifetime';

-- Index for finding expired subscriptions
CREATE INDEX IF NOT EXISTS idx_users_subscription 
    ON users(is_paid, subscription_expires_at) 
    WHERE is_paid = TRUE;
