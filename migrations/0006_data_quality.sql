-- Add constraints for data quality and validation

-- Ensure age is reasonable (6-25 years old for students)
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1
        FROM pg_constraint
        WHERE conname = 'check_age_range'
          AND conrelid = 'topic_requests'::regclass
    ) THEN
        ALTER TABLE topic_requests
            ADD CONSTRAINT check_age_range
            CHECK (age >= 6 AND age <= 25);
    END IF;
END $$;

-- Add last_used tracking to users for retention analysis
ALTER TABLE users ADD COLUMN IF NOT EXISTS last_used_at TIMESTAMP DEFAULT NOW();

CREATE INDEX IF NOT EXISTS idx_users_activity 
    ON users(last_used_at DESC) 
    WHERE is_paid = TRUE;

-- Create materialized view for user engagement metrics
CREATE MATERIALIZED VIEW IF NOT EXISTS user_engagement_stats AS
SELECT 
    DATE(created_at) as date,
    COUNT(DISTINCT user_id) as active_users,
    COUNT(*) as total_explanations,
    COUNT(*) FILTER (WHERE success = TRUE) as successful_explanations,
    COUNT(*) FILTER (WHERE success = FALSE) as failed_explanations,
    ROUND(AVG(age), 1) as avg_child_age
FROM topic_requests
WHERE created_at > NOW() - INTERVAL '90 days'
GROUP BY DATE(created_at)
ORDER BY date DESC;

-- Refresh schedule (call this periodically from application or cron)
-- REFRESH MATERIALIZED VIEW user_engagement_stats;

-- Add metadata columns to paypal_orders for better tracking
ALTER TABLE paypal_orders ADD COLUMN IF NOT EXISTS user_email VARCHAR(255);
ALTER TABLE paypal_orders ADD COLUMN IF NOT EXISTS user_ip VARCHAR(45);
ALTER TABLE paypal_orders ADD COLUMN IF NOT EXISTS notes TEXT;
