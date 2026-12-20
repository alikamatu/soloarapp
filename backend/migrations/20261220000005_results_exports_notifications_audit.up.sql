-- Auction outcomes (append-only corrections), consolidated exports, notifications, and immutable audit logs.

CREATE TABLE auction_results (
    id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_id           UUID NOT NULL,
    auction_batch_id     UUID NOT NULL,
    auction_item_id      UUID NOT NULL,
    winning_customer_id  UUID REFERENCES users (id) ON DELETE SET NULL,
    winning_bid_item_id  UUID REFERENCES bid_items (id) ON DELETE SET NULL,
    winning_bid_amount   NUMERIC(14, 2) CHECK (winning_bid_amount IS NULL OR winning_bid_amount >= 0),
    final_price          NUMERIC(14, 2) CHECK (final_price IS NULL OR final_price >= 0),
    currency             TEXT NOT NULL DEFAULT 'USD'
                         CHECK (currency ~ '^[A-Z]{3}$'),
    outcome_status       TEXT NOT NULL
                         CHECK (outcome_status IN ('won', 'lost', 'unsold', 'cancelled', 'pending')),
    result_date          TIMESTAMPTZ NOT NULL,
    source_file_id       UUID REFERENCES original_files (id) ON DELETE SET NULL,
    recorded_by          UUID REFERENCES users (id) ON DELETE SET NULL,
    supersedes_result_id UUID REFERENCES auction_results (id) ON DELETE RESTRICT,
    is_current           BOOLEAN NOT NULL DEFAULT TRUE,
    correction_reason    TEXT,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_auction_results_item_batch_auction
        FOREIGN KEY (auction_item_id, auction_batch_id, auction_id)
        REFERENCES auction_items (id, auction_batch_id, auction_id)
        ON DELETE RESTRICT
);

-- Preserve historical records on correction: only one current result per item at a time.
CREATE UNIQUE INDEX uq_auction_results_current_item
    ON auction_results (auction_item_id)
    WHERE is_current = TRUE;

CREATE INDEX idx_auction_results_auction_status
    ON auction_results (auction_id, outcome_status)
    WHERE is_current = TRUE;

CREATE INDEX idx_auction_results_winner
    ON auction_results (winning_customer_id, result_date DESC)
    WHERE winning_customer_id IS NOT NULL AND is_current = TRUE;

CREATE TABLE exports (
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_id       UUID NOT NULL,
    auction_batch_id UUID NOT NULL,
    status           TEXT NOT NULL DEFAULT 'PENDING'
                     CHECK (status IN ('PENDING', 'PROCESSING', 'COMPLETED', 'FAILED')),
    filename         TEXT NOT NULL,
    storage_key      TEXT UNIQUE,
    sha256_checksum  TEXT,
    byte_size        BIGINT CHECK (byte_size IS NULL OR byte_size >= 0),
    row_count        INTEGER NOT NULL DEFAULT 0 CHECK (row_count >= 0),
    aggregation_rule TEXT,
    data_snapshot    JSONB NOT NULL DEFAULT '{}'::jsonb,
    error_message    TEXT,
    created_by       UUID REFERENCES users (id) ON DELETE SET NULL,
    started_at       TIMESTAMPTZ,
    completed_at     TIMESTAMPTZ,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_exports_batch_auction
        FOREIGN KEY (auction_batch_id, auction_id)
        REFERENCES auction_batches (id, auction_id)
        ON DELETE RESTRICT
);

CREATE INDEX idx_exports_batch_created
    ON exports (auction_batch_id, created_at DESC);

CREATE INDEX idx_exports_active_jobs
    ON exports (status, created_at)
    WHERE status IN ('PENDING', 'PROCESSING');

CREATE TRIGGER trg_exports_updated_at
    BEFORE UPDATE ON exports
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

CREATE TABLE notifications (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id           UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    notification_type TEXT NOT NULL,
    title             TEXT NOT NULL,
    body              TEXT NOT NULL,
    metadata          JSONB NOT NULL DEFAULT '{}'::jsonb,
    read_at           TIMESTAMPTZ,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_notifications_user_unread
    ON notifications (user_id, created_at DESC)
    WHERE read_at IS NULL;

CREATE INDEX idx_notifications_user_all
    ON notifications (user_id, created_at DESC);

CREATE TABLE audit_logs (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    actor_user_id UUID REFERENCES users (id) ON DELETE SET NULL,
    action        TEXT NOT NULL,
    entity_type   TEXT NOT NULL,
    entity_id     UUID,
    ip_address    TEXT,
    user_agent    TEXT,
    request_id    TEXT,
    metadata      JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_audit_logs_actor_created
    ON audit_logs (actor_user_id, created_at DESC);

CREATE INDEX idx_audit_logs_entity
    ON audit_logs (entity_type, entity_id, created_at DESC);

CREATE INDEX idx_audit_logs_created
    ON audit_logs (created_at DESC);

CREATE TRIGGER trg_audit_logs_immutable
    BEFORE UPDATE OR DELETE ON audit_logs
    FOR EACH ROW
    EXECUTE FUNCTION prevent_audit_log_mutation();
