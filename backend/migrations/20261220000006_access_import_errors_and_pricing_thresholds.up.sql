-- Customer auction access control, configurable Excel column mappings,
-- paginated row-level import errors, and configurable statistical price-warning thresholds.

CREATE TABLE auction_customer_access (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_id  UUID NOT NULL REFERENCES auctions (id) ON DELETE CASCADE,
    customer_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    granted_by  UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_auction_customer_access UNIQUE (auction_id, customer_id)
);

CREATE INDEX idx_auction_customer_access_customer
    ON auction_customer_access (customer_id, auction_id);

CREATE TABLE import_column_mappings (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name           TEXT NOT NULL UNIQUE,
    description    TEXT,
    worksheet_name TEXT,
    mapping        JSONB NOT NULL,
    is_default     BOOLEAN NOT NULL DEFAULT FALSE,
    created_by     UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX uq_import_column_mappings_default
    ON import_column_mappings (is_default)
    WHERE is_default = TRUE;

CREATE TRIGGER trg_import_column_mappings_updated_at
    BEFORE UPDATE ON import_column_mappings
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

CREATE TABLE import_row_errors (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    import_id      UUID NOT NULL REFERENCES imports (id) ON DELETE CASCADE,
    row_number     INTEGER NOT NULL CHECK (row_number > 0),
    source_item_id TEXT,
    column_name    TEXT,
    error_code     TEXT NOT NULL,
    error_message  TEXT NOT NULL,
    raw_value      TEXT,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_import_row_errors_import_row
    ON import_row_errors (import_id, row_number, id);

CREATE TABLE pricing_thresholds (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name                TEXT NOT NULL UNIQUE,
    observation_type    TEXT NOT NULL DEFAULT 'winning_price'
                        CHECK (observation_type IN ('submitted_bid', 'winning_price', 'final_price')),
    min_sample_size     INTEGER NOT NULL DEFAULT 5 CHECK (min_sample_size > 0),
    low_iqr_multiplier  NUMERIC(8, 4) NOT NULL DEFAULT 1.5000 CHECK (low_iqr_multiplier > 0),
    high_iqr_multiplier NUMERIC(8, 4) NOT NULL DEFAULT 1.5000 CHECK (high_iqr_multiplier > 0),
    is_active           BOOLEAN NOT NULL DEFAULT FALSE,
    updated_by          UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX uq_pricing_thresholds_active
    ON pricing_thresholds (is_active)
    WHERE is_active = TRUE;

CREATE TRIGGER trg_pricing_thresholds_updated_at
    BEFORE UPDATE ON pricing_thresholds
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();
