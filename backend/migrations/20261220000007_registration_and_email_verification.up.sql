-- Customer self-registration fields (username, terms & privacy policy acceptance,
-- email verification timestamp) and single-use email verification tokens.

ALTER TABLE users
    ADD COLUMN username                   TEXT,
    ADD COLUMN email_verified_at          TIMESTAMPTZ,
    ADD COLUMN terms_accepted_at          TIMESTAMPTZ,
    ADD COLUMN privacy_policy_accepted_at TIMESTAMPTZ;

CREATE UNIQUE INDEX uq_users_username_lower
    ON users (LOWER(username))
    WHERE username IS NOT NULL;

CREATE TABLE email_verification_tokens (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash  TEXT NOT NULL UNIQUE,
    expires_at  TIMESTAMPTZ NOT NULL,
    verified_at TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_email_verification_tokens_user_active
    ON email_verification_tokens (user_id, expires_at)
    WHERE verified_at IS NULL;
