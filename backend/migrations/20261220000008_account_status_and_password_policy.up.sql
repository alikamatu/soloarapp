-- Account status transition metadata (reason, timestamp, actor)
-- and optional forced password rotation on next login.

ALTER TABLE users
    ADD COLUMN status_reason        TEXT,
    ADD COLUMN status_changed_at    TIMESTAMPTZ,
    ADD COLUMN status_changed_by    UUID REFERENCES users (id) ON DELETE SET NULL,
    ADD COLUMN must_change_password BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX idx_users_status_changed
    ON users (status, status_changed_at DESC);
