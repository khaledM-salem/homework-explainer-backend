CREATE TABLE IF NOT EXISTS anonymous_usage (
    id BIGSERIAL PRIMARY KEY,
    client_key TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_anonymous_usage_client_key_created_at
    ON anonymous_usage(client_key, created_at);
