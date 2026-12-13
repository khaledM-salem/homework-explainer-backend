-- Migration 0007: Google OAuth Support
-- Adds Google authentication fields to users table

-- Add Google OAuth columns
ALTER TABLE users 
ADD COLUMN IF NOT EXISTS google_id VARCHAR(255),
ADD COLUMN IF NOT EXISTS email VARCHAR(255),
ADD COLUMN IF NOT EXISTS display_name VARCHAR(255),
ADD COLUMN IF NOT EXISTS updated_at TIMESTAMP DEFAULT NOW();

-- Create unique index on google_id for fast lookups
CREATE UNIQUE INDEX IF NOT EXISTS idx_users_google_id ON users(google_id) WHERE google_id IS NOT NULL;

-- Create index on email for lookups
CREATE INDEX IF NOT EXISTS idx_users_email ON users(email) WHERE email IS NOT NULL;

-- Make device_fingerprint nullable (since OAuth users might not have it)
ALTER TABLE users ALTER COLUMN device_fingerprint DROP NOT NULL;

-- Add constraint: user must have either device_fingerprint OR google_id
ALTER TABLE users ADD CONSTRAINT check_user_identity 
CHECK (
    (device_fingerprint IS NOT NULL) OR 
    (google_id IS NOT NULL)
);

-- Update trigger to set updated_at
CREATE OR REPLACE FUNCTION update_updated_at_column()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER update_users_updated_at
    BEFORE UPDATE ON users
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();

-- Comments for documentation
COMMENT ON COLUMN users.google_id IS 'Google OAuth user ID (unique identifier from Google)';
COMMENT ON COLUMN users.email IS 'User email from Google OAuth';
COMMENT ON COLUMN users.display_name IS 'User display name from Google OAuth';
COMMENT ON COLUMN users.updated_at IS 'Last update timestamp (login, profile update, etc.)';
