-- Auctions, daily batches, uploaded source workbooks, import jobs, and normalized inventory.

CREATE TABLE auctions (
    id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    title          TEXT NOT NULL,
    reference_code TEXT,
    description    TEXT,
    status         TEXT NOT NULL DEFAULT 'draft'
                   CHECK (status IN ('draft', 'published', 'closed', 'archived')),
    access_scope   TEXT NOT NULL DEFAULT 'all_customers'
                   CHECK (access_scope IN ('all_customers', 'selected_customers')),
    timezone       TEXT NOT NULL DEFAULT 'UTC',
    opens_at       TIMESTAMPTZ,
    closes_at      TIMESTAMPTZ,
    published_at   TIMESTAMPTZ,
    closed_at      TIMESTAMPTZ,
    archived_at    TIMESTAMPTZ,
    created_by     UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT chk_auctions_window
        CHECK (opens_at IS NULL OR closes_at IS NULL OR closes_at > opens_at)
);

CREATE UNIQUE INDEX uq_auctions_reference_code
    ON auctions (reference_code)
    WHERE reference_code IS NOT NULL;

CREATE INDEX idx_auctions_status_closes_at
    ON auctions (status, closes_at);

CREATE TRIGGER trg_auctions_updated_at
    BEFORE UPDATE ON auctions
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

CREATE TABLE auction_batches (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_id   UUID NOT NULL REFERENCES auctions (id) ON DELETE CASCADE,
    batch_name   TEXT NOT NULL,
    batch_date   DATE,
    status       TEXT NOT NULL DEFAULT 'draft'
                 CHECK (status IN ('draft', 'ready_for_review', 'published', 'closed', 'archived')),
    published_at TIMESTAMPTZ,
    created_by   UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_auction_batches_id_auction UNIQUE (id, auction_id)
);

CREATE INDEX idx_auction_batches_auction_status
    ON auction_batches (auction_id, status);

CREATE TRIGGER trg_auction_batches_updated_at
    BEFORE UPDATE ON auction_batches
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

CREATE TABLE original_files (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_batch_id  UUID REFERENCES auction_batches (id) ON DELETE SET NULL,
    file_purpose      TEXT NOT NULL
                      CHECK (file_purpose IN ('auction_import', 'results_import')),
    original_filename TEXT NOT NULL,
    content_type      TEXT NOT NULL,
    byte_size         BIGINT NOT NULL CHECK (byte_size >= 0),
    sha256_checksum   TEXT NOT NULL,
    storage_key       TEXT NOT NULL UNIQUE,
    uploaded_by       UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_original_files_batch ON original_files (auction_batch_id);
CREATE INDEX idx_original_files_checksum ON original_files (sha256_checksum);

CREATE TABLE imports (
    id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_batch_id   UUID NOT NULL REFERENCES auction_batches (id) ON DELETE CASCADE,
    original_file_id   UUID NOT NULL REFERENCES original_files (id) ON DELETE RESTRICT,
    status             TEXT NOT NULL DEFAULT 'UPLOADED'
                       CHECK (status IN (
                           'UPLOADED',
                           'VALIDATING',
                           'PROCESSING',
                           'READY_FOR_REVIEW',
                           'PUBLISHED',
                           'FAILED'
                       )),
    worksheet_name     TEXT,
    column_mapping     JSONB NOT NULL DEFAULT '{}'::jsonb,
    total_rows         INTEGER NOT NULL DEFAULT 0 CHECK (total_rows >= 0),
    valid_rows         INTEGER NOT NULL DEFAULT 0 CHECK (valid_rows >= 0),
    error_rows         INTEGER NOT NULL DEFAULT 0 CHECK (error_rows >= 0),
    validation_summary JSONB NOT NULL DEFAULT '{}'::jsonb,
    error_message      TEXT,
    started_at         TIMESTAMPTZ,
    completed_at       TIMESTAMPTZ,
    confirmed_by       UUID REFERENCES users (id) ON DELETE SET NULL,
    confirmed_at       TIMESTAMPTZ,
    created_by         UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_imports_batch_created
    ON imports (auction_batch_id, created_at DESC);

CREATE INDEX idx_imports_active_jobs
    ON imports (status, created_at)
    WHERE status IN ('UPLOADED', 'VALIDATING', 'PROCESSING');

CREATE TRIGGER trg_imports_updated_at
    BEFORE UPDATE ON imports
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

CREATE TABLE auction_items (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_id          UUID NOT NULL,
    auction_batch_id    UUID NOT NULL,
    import_id           UUID REFERENCES imports (id) ON DELETE SET NULL,
    source_item_id      TEXT NOT NULL,
    source_row_number   INTEGER NOT NULL CHECK (source_row_number > 0),
    model               TEXT,
    category            TEXT,
    grade               TEXT,
    condition           TEXT,
    description         TEXT,
    quantity            INTEGER NOT NULL DEFAULT 1 CHECK (quantity > 0),
    reference_price     NUMERIC(14, 2) CHECK (reference_price IS NULL OR reference_price >= 0),
    availability_status TEXT NOT NULL DEFAULT 'draft'
                        CHECK (availability_status IN ('draft', 'published', 'closed', 'unavailable')),
    raw_row_data        JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_auction_items_batch_auction
        FOREIGN KEY (auction_batch_id, auction_id)
        REFERENCES auction_batches (id, auction_id)
        ON DELETE CASCADE,
    CONSTRAINT uq_auction_items_id_auction UNIQUE (id, auction_id),
    CONSTRAINT uq_auction_items_id_batch_auction UNIQUE (id, auction_batch_id, auction_id),
    CONSTRAINT uq_auction_items_batch_source_item UNIQUE (auction_batch_id, source_item_id),
    CONSTRAINT uq_auction_items_batch_source_row UNIQUE (auction_batch_id, source_row_number)
);

CREATE INDEX idx_auction_items_auction_status
    ON auction_items (auction_id, availability_status);

CREATE INDEX idx_auction_items_filters
    ON auction_items (auction_id, grade, category, condition);

CREATE INDEX idx_auction_items_source_item_id_trgm
    ON auction_items USING GIN (source_item_id gin_trgm_ops);

CREATE INDEX idx_auction_items_model_trgm
    ON auction_items USING GIN (model gin_trgm_ops);

CREATE INDEX idx_auction_items_description_trgm
    ON auction_items USING GIN (description gin_trgm_ops);

CREATE TRIGGER trg_auction_items_updated_at
    BEFORE UPDATE ON auction_items
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

CREATE TABLE item_attributes (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_item_id UUID NOT NULL REFERENCES auction_items (id) ON DELETE CASCADE,
    attribute_key   TEXT NOT NULL,
    attribute_value TEXT NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_item_attributes_item_key UNIQUE (auction_item_id, attribute_key)
);

CREATE INDEX idx_item_attributes_key_value
    ON item_attributes (attribute_key, attribute_value);
