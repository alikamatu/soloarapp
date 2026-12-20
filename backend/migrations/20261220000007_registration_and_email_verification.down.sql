DROP TABLE IF EXISTS email_verification_tokens;
DROP INDEX IF EXISTS uq_users_username_lower;

ALTER TABLE users
    DROP COLUMN IF EXISTS privacy_policy_accepted_at,
    DROP COLUMN IF EXISTS terms_accepted_at,
    DROP COLUMN IF EXISTS email_verified_at,
    DROP COLUMN IF EXISTS username;
