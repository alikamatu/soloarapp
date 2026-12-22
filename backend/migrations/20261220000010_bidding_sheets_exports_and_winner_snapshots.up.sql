-- Verizon Excel-sheet bidding (file-level + bulk), auto-saved customer drafts,
-- deterministic tie overrides, configurable CSV/Excel exports + default settings,
-- and permanent highest-bid winner attribution snapshots for Verizon Won-Bid matching.

-- 1. Extend bids and bid_items with source bid sheet (`import_id`) and username snapshot.
ALTER TABLE bids
    ADD COLUMN import_id          UUID REFERENCES imports (id) ON DELETE SET NULL,
    ADD COLUMN submitted_username TEXT NOT NULL DEFAULT '';

ALTER TABLE bid_items
    ADD COLUMN import_id          UUID REFERENCES imports (id) ON DELETE SET NULL,
    ADD COLUMN submitted_username TEXT NOT NULL DEFAULT '';

-- Backfill username for any pre-existing rows (safe no-op on fresh databases).
UPDATE bids b
SET submitted_username = COALESCE(NULLIF(u.username, ''), split_part(u.email, '@', 1))
FROM users u
WHERE u.id = b.customer_id
  AND b.submitted_username = '';

UPDATE bid_items bi
SET submitted_username = COALESCE(NULLIF(u.username, ''), split_part(u.email, '@', 1))
FROM users u
WHERE u.id = bi.customer_id
  AND bi.submitted_username = '';

UPDATE bid_items bi
SET import_id = ai.import_id
FROM auction_items ai
WHERE ai.id = bi.auction_item_id
  AND bi.import_id IS NULL;

-- Each customer holds at most ONE active offer per auction item (Listing Id).
-- Revising a bid updates the active bid_item and appends an immutable `bid_revisions` record.
CREATE UNIQUE INDEX uq_bid_items_active_customer_item
    ON bid_items (customer_id, auction_item_id)
    WHERE status IN ('submitted', 'revised', 'locked');

-- Fast highest-bid aggregation with earliest-timestamp tie-break order.
CREATE INDEX idx_bid_items_aggregation
    ON bid_items (auction_id, auction_item_id, amount DESC, submitted_at ASC)
    WHERE status IN ('submitted', 'revised', 'locked');

CREATE INDEX idx_bid_items_import_customer
    ON bid_items (import_id, customer_id, status)
    WHERE import_id IS NOT NULL;

CREATE INDEX idx_bids_import_customer
    ON bids (import_id, customer_id, submitted_at DESC)
    WHERE import_id IS NOT NULL;

-- 2. Auto-saved customer bid drafts so customers can switch freely between Verizon files
--    (e.g. 122126-1I, 122126-2T, 122126-3T, 122126-4I) without losing unsubmitted prices.
CREATE TABLE customer_bid_drafts (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_id      UUID NOT NULL,
    import_id       UUID NOT NULL REFERENCES imports (id) ON DELETE CASCADE,
    auction_item_id UUID NOT NULL,
    customer_id     UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    draft_amount    NUMERIC(14, 2) NOT NULL CHECK (draft_amount > 0),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_customer_bid_drafts_item_auction
        FOREIGN KEY (auction_item_id, auction_id)
        REFERENCES auction_items (id, auction_id)
        ON DELETE CASCADE,
    CONSTRAINT uq_customer_bid_drafts_customer_item
        UNIQUE (customer_id, auction_item_id)
);

CREATE INDEX idx_customer_bid_drafts_customer_auction_import
    ON customer_bid_drafts (customer_id, auction_id, import_id);

CREATE TRIGGER trg_customer_bid_drafts_updated_at
    BEFORE UPDATE ON customer_bid_drafts
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- 3. Explicit admin tie-breaker overrides when two or more customers tie on highest Unit Offer Price.
CREATE TABLE auction_item_tie_overrides (
    id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_id           UUID NOT NULL,
    auction_item_id      UUID NOT NULL,
    selected_bid_item_id UUID NOT NULL REFERENCES bid_items (id) ON DELETE CASCADE,
    selected_customer_id UUID NOT NULL REFERENCES users (id) ON DELETE RESTRICT,
    selected_username    TEXT NOT NULL,
    reason               TEXT,
    overridden_by        UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_tie_overrides_item_auction
        FOREIGN KEY (auction_item_id, auction_id)
        REFERENCES auction_items (id, auction_id)
        ON DELETE CASCADE,
    CONSTRAINT uq_tie_overrides_item UNIQUE (auction_item_id)
);

CREATE TRIGGER trg_tie_overrides_updated_at
    BEFORE UPDATE ON auction_item_tie_overrides
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- 4. Extend exports table for flexible CSV/Excel, per-sheet or combined, individual customer files,
--    and column exclusion (`except columns`).
ALTER TABLE exports
    ALTER COLUMN auction_batch_id DROP NOT NULL,
    ADD COLUMN export_type            TEXT NOT NULL DEFAULT 'aggregated_highest'
                                      CHECK (export_type IN (
                                          'aggregated_highest',
                                          'individual_customer',
                                          'all_bids_detail'
                                      )),
    ADD COLUMN format                 TEXT NOT NULL DEFAULT 'xlsx'
                                      CHECK (format IN ('xlsx', 'csv')),
    ADD COLUMN import_id              UUID REFERENCES imports (id) ON DELETE SET NULL,
    ADD COLUMN customer_id            UUID REFERENCES users (id) ON DELETE SET NULL,
    ADD COLUMN original_filename_stem TEXT,
    ADD COLUMN excluded_columns       JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN included_columns       JSONB NOT NULL DEFAULT '[]'::jsonb,
    ADD COLUMN include_unbid_rows     BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN multi_sheet            BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX idx_exports_auction_created
    ON exports (auction_id, created_at DESC);

CREATE INDEX idx_exports_type_created
    ON exports (export_type, created_at DESC);

-- 5. Saved admin default export/download preferences.
CREATE TABLE export_preferences (
    id                       UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id                  UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    default_format           TEXT NOT NULL DEFAULT 'xlsx'
                             CHECK (default_format IN ('xlsx', 'csv')),
    excluded_columns         JSONB NOT NULL DEFAULT '[]'::jsonb,
    default_filename_pattern TEXT NOT NULL DEFAULT '{original_name}_highest_bids',
    include_unbid_rows       BOOLEAN NOT NULL DEFAULT TRUE,
    preserve_worksheet_name  BOOLEAN NOT NULL DEFAULT TRUE,
    multi_sheet_default      BOOLEAN NOT NULL DEFAULT TRUE,
    created_at               TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at               TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT uq_export_preferences_user UNIQUE (user_id)
);

CREATE TRIGGER trg_export_preferences_updated_at
    BEFORE UPDATE ON export_preferences
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- 6. Permanent highest-bid winner attribution snapshots linked to every aggregated export.
--    Retains winning_customer_id + winning_username even when Username is excluded from the
--    file exported to Verizon, enabling instant winner resolution when Verizon Won Bids arrive.
CREATE TABLE highest_bid_snapshots (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    export_id           UUID NOT NULL REFERENCES exports (id) ON DELETE CASCADE,
    auction_id          UUID NOT NULL,
    import_id           UUID REFERENCES imports (id) ON DELETE SET NULL,
    auction_item_id     UUID NOT NULL,
    source_item_id      TEXT NOT NULL,
    original_filename   TEXT NOT NULL,
    worksheet_name      TEXT,
    quantity            INTEGER NOT NULL DEFAULT 1 CHECK (quantity > 0),
    winning_bid_item_id UUID REFERENCES bid_items (id) ON DELETE SET NULL,
    winning_customer_id UUID REFERENCES users (id) ON DELETE SET NULL,
    winning_username    TEXT,
    winning_unit_price  NUMERIC(14, 2) CHECK (winning_unit_price IS NULL OR winning_unit_price > 0),
    extended_total      NUMERIC(16, 2) CHECK (extended_total IS NULL OR extended_total >= 0),
    bid_count           INTEGER NOT NULL DEFAULT 0 CHECK (bid_count >= 0),
    runner_up_price     NUMERIC(14, 2) CHECK (runner_up_price IS NULL OR runner_up_price > 0),
    has_tie             BOOLEAN NOT NULL DEFAULT FALSE,
    row_snapshot        JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_highest_bid_snapshots_item_auction
        FOREIGN KEY (auction_item_id, auction_id)
        REFERENCES auction_items (id, auction_id)
        ON DELETE RESTRICT,
    CONSTRAINT uq_highest_bid_snapshots_export_item
        UNIQUE (export_id, auction_item_id)
);

CREATE INDEX idx_highest_bid_snapshots_auction_listing
    ON highest_bid_snapshots (auction_id, source_item_id, created_at DESC);

CREATE INDEX idx_highest_bid_snapshots_export_listing
    ON highest_bid_snapshots (export_id, source_item_id);

CREATE INDEX idx_highest_bid_snapshots_winner
    ON highest_bid_snapshots (winning_customer_id, created_at DESC)
    WHERE winning_customer_id IS NOT NULL;
