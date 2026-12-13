-- Track what topics parents are requesting to discover trending topics and improve curriculum
CREATE TABLE IF NOT EXISTS topic_requests (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    education_type VARCHAR(50) NOT NULL,
    grade VARCHAR(100) NOT NULL,
    subject VARCHAR(200) NOT NULL,
    topic_text TEXT NOT NULL,
    age INT NOT NULL,
    success BOOLEAN DEFAULT TRUE,
    error_message TEXT,
    created_at TIMESTAMP DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_topic_requests_analytics 
    ON topic_requests(education_type, grade, subject, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_topic_requests_user 
    ON topic_requests(user_id, created_at DESC);

CREATE INDEX IF NOT EXISTS idx_topic_requests_trending 
    ON topic_requests(subject, created_at DESC) 
    WHERE success = TRUE;

-- Track trending topics for the last 30 days (can be used for recommendations)
CREATE OR REPLACE VIEW trending_topics AS
SELECT 
    education_type,
    grade,
    subject,
    COUNT(*) as request_count,
    COUNT(DISTINCT user_id) as unique_users,
    MAX(created_at) as last_requested
FROM topic_requests
WHERE created_at > NOW() - INTERVAL '30 days'
  AND success = TRUE
GROUP BY education_type, grade, subject
ORDER BY request_count DESC
LIMIT 100;

-- Add explanation_count to users for analytics
ALTER TABLE users ADD COLUMN IF NOT EXISTS explanation_count INT DEFAULT 0;

-- Update explanation count when usage is recorded (will be called from app)
-- Note: This should be handled in application code, not as a trigger for better control
