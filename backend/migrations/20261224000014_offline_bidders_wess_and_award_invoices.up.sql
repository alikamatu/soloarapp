-- Full bid cycle: offline (spreadsheet) bidders, per-bidder commission, WESS submission files,
-- editable submission prices, and per-winner Award Invoices.

-- 1. Bidder naming used on files. `short_name` drives filenames ("MOBI 122226-4T.xlsx",
--    "MOBI Award 122226-4T.xlsx"); `bill_to_name` is the legal name on the Award Invoice.
CREATE TABLE bidder_profiles (
    customer_id  UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    short_name   TEXT CHECK (short_name IS NULL OR LENGTH(TRIM(short_name)) > 0),
    bill_to_name TEXT CHECK (bill_to_name IS NULL OR LENGTH(TRIM(bill_to_name)) > 0),
    -- Bids by spreadsheet only; has no usable login until an admin attaches a real email.
    is_offline   BOOLEAN NOT NULL DEFAULT FALSE,
    -- Lowercase filename prefixes confirmed by an admin ("trillin"), used to recognise later files.
    file_aliases TEXT[] NOT NULL DEFAULT '{}',
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE UNIQUE INDEX uq_bidder_profiles_short_name_lower
    ON bidder_profiles (LOWER(short_name))
    WHERE short_name IS NOT NULL;

CREATE TRIGGER trg_bidder_profiles_updated_at
    BEFORE UPDATE ON bidder_profiles
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- 2. Sale code ("122226-4T") and Verizon lot number ("101625") per published bid sheet.
CREATE TABLE sale_details (
    import_id     UUID PRIMARY KEY REFERENCES imports (id) ON DELETE CASCADE,
    sale_code     TEXT CHECK (sale_code IS NULL OR LENGTH(TRIM(sale_code)) > 0),
    lot_number    TEXT CHECK (lot_number IS NULL OR LENGTH(TRIM(lot_number)) > 0),
    award_date    DATE,
    award_file_id UUID REFERENCES original_files (id) ON DELETE SET NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TRIGGER trg_sale_details_updated_at
    BEFORE UPDATE ON sale_details
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- 3. Remember which returned spreadsheet an offline bid came from ("Sales Customer" on the WESS file).
ALTER TABLE bids
    ADD COLUMN source_filename TEXT,
    ADD COLUMN source_file_id  UUID REFERENCES original_files (id) ON DELETE SET NULL;

-- 4. Per-bidder commission alongside the existing auction-wide and per-file rules.
ALTER TABLE auction_bid_deductions
    ADD COLUMN customer_id UUID REFERENCES users (id) ON DELETE CASCADE,
    ADD CONSTRAINT chk_auction_bid_deductions_single_scope
        CHECK (import_id IS NULL OR customer_id IS NULL);

DROP INDEX uq_auction_bid_deductions_global;
CREATE UNIQUE INDEX uq_auction_bid_deductions_global
    ON auction_bid_deductions (auction_id)
    WHERE import_id IS NULL AND customer_id IS NULL;

CREATE UNIQUE INDEX uq_auction_bid_deductions_per_customer
    ON auction_bid_deductions (auction_id, customer_id)
    WHERE customer_id IS NOT NULL;

ALTER TABLE highest_bid_snapshots
    DROP CONSTRAINT highest_bid_snapshots_deduction_scope_check,
    ADD CONSTRAINT highest_bid_snapshots_deduction_scope_check
        CHECK (deduction_scope IN ('none', 'global', 'per_file', 'per_customer', 'manual'));

-- 5. Hand-edited price sent to Verizon for one lot (never above the winning bidder's own bid).
CREATE TABLE auction_item_submission_prices (
    auction_item_id UUID PRIMARY KEY REFERENCES auction_items (id) ON DELETE CASCADE,
    auction_id      UUID NOT NULL REFERENCES auctions (id) ON DELETE CASCADE,
    unit_price      NUMERIC(14, 2) NOT NULL CHECK (unit_price > 0),
    updated_by      UUID REFERENCES users (id) ON DELETE SET NULL,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX idx_auction_item_submission_prices_auction
    ON auction_item_submission_prices (auction_id);

-- 6. How the winning bidder is chosen, plus an explicit admin choice that outranks price.
ALTER TABLE auctions
    ADD COLUMN winner_rule TEXT NOT NULL DEFAULT 'highest_bid'
               CHECK (winner_rule IN ('highest_bid', 'highest_after_commission'));

ALTER TABLE auction_item_tie_overrides
    ADD COLUMN is_forced BOOLEAN NOT NULL DEFAULT FALSE;

-- Single source of truth for bid ranking. Both partition columns are filterable by callers, so
-- PostgreSQL pushes `auction_id` / `auction_item_id` predicates below the window functions.
CREATE VIEW ranked_active_bids AS
WITH priced AS (
    SELECT
        bi.id AS bid_item_id,
        bi.auction_id,
        bi.auction_item_id,
        bi.customer_id,
        bi.amount,
        bi.submitted_at,
        a.winner_rule,
        CASE
            WHEN bi.amount > rule.commission THEN bi.amount - rule.commission
            ELSE bi.amount
        END AS net_amount,
        COALESCE(tov.selected_bid_item_id = bi.id, FALSE) AS is_selected,
        COALESCE(tov.selected_bid_item_id = bi.id AND tov.is_forced, FALSE) AS is_forced
    FROM bid_items bi
    JOIN auctions a ON a.id = bi.auction_id
    JOIN auction_items ai ON ai.id = bi.auction_item_id
    LEFT JOIN auction_item_tie_overrides tov ON tov.auction_item_id = bi.auction_item_id
    LEFT JOIN auction_bid_deductions dc
        ON dc.auction_id = bi.auction_id AND dc.customer_id = bi.customer_id
    LEFT JOIN auction_bid_deductions df
        ON df.auction_id = bi.auction_id AND df.import_id = ai.import_id
    LEFT JOIN auction_bid_deductions dg
        ON dg.auction_id = bi.auction_id AND dg.import_id IS NULL AND dg.customer_id IS NULL
    CROSS JOIN LATERAL (
        SELECT COALESCE(dc.deduction_amount, df.deduction_amount, dg.deduction_amount, 0) AS commission
    ) rule
    WHERE bi.status IN ('submitted', 'revised', 'locked')
),
scored AS (
    SELECT
        priced.*,
        CASE WHEN winner_rule = 'highest_after_commission' THEN net_amount ELSE amount END AS rank_amount
    FROM priced
)
SELECT
    scored.*,
    ROW_NUMBER() OVER (
        PARTITION BY auction_id, auction_item_id
        ORDER BY
            is_forced DESC,
            rank_amount DESC,
            is_selected DESC,
            submitted_at ASC,
            bid_item_id ASC
    ) AS rn,
    MAX(rank_amount) OVER (PARTITION BY auction_id, auction_item_id) AS max_rank_amount,
    MAX(amount) OVER (PARTITION BY auction_id, auction_item_id) AS max_amount,
    MAX(net_amount) OVER (PARTITION BY auction_id, auction_item_id) AS max_net_amount,
    COUNT(*) OVER (PARTITION BY auction_id, auction_item_id) AS bid_count
FROM scored;

-- 7. WESS and Verizon-format submission files as first-class exports.
ALTER TABLE exports
    DROP CONSTRAINT exports_export_type_check,
    ADD CONSTRAINT exports_export_type_check
        CHECK (export_type IN (
            'aggregated_highest',
            'individual_customer',
            'all_bids_detail',
            'wess_submission',
            'verizon_sheet'
        ));

-- 8. Quantity Verizon actually awarded, when its file states one.
ALTER TABLE auction_results
    ADD COLUMN awarded_quantity INTEGER CHECK (awarded_quantity IS NULL OR awarded_quantity > 0);
