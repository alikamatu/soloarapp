-- Admin-only invisible unit price deductions (global across all aggregated bids
-- or per-file overrides per Verizon sheet) + snapshot retention + post-award add-back.

CREATE TABLE auction_bid_deductions (
    id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    auction_id       UUID NOT NULL REFERENCES auctions (id) ON DELETE CASCADE,
    import_id        UUID REFERENCES imports (id) ON DELETE CASCADE,
    deduction_amount NUMERIC(14, 2) NOT NULL CHECK (deduction_amount >= 0),
    notes            TEXT,
    updated_by       UUID REFERENCES users (id) ON DELETE SET NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- At most one Global (All Aggregation) deduction per auction (`import_id IS NULL`)
CREATE UNIQUE INDEX uq_auction_bid_deductions_global
    ON auction_bid_deductions (auction_id)
    WHERE import_id IS NULL;

-- At most one Per-File deduction per (auction_id, import_id)
CREATE UNIQUE INDEX uq_auction_bid_deductions_per_file
    ON auction_bid_deductions (auction_id, import_id)
    WHERE import_id IS NOT NULL;

CREATE INDEX idx_auction_bid_deductions_auction
    ON auction_bid_deductions (auction_id);

CREATE TRIGGER trg_auction_bid_deductions_updated_at
    BEFORE UPDATE ON auction_bid_deductions
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- Retain the invisible deduction & Verizon-adjusted offer on every highest-bid snapshot
-- so when Verizon returns the Award Winners file we can automatically add the deduction back.
ALTER TABLE highest_bid_snapshots
    ADD COLUMN deduction_amount        NUMERIC(14, 2) NOT NULL DEFAULT 0
                                       CHECK (deduction_amount >= 0),
    ADD COLUMN deduction_scope         TEXT NOT NULL DEFAULT 'none'
                                       CHECK (deduction_scope IN ('none', 'global', 'per_file')),
    ADD COLUMN adjusted_unit_price     NUMERIC(14, 2)
                                       CHECK (adjusted_unit_price IS NULL OR adjusted_unit_price > 0),
    ADD COLUMN adjusted_extended_total NUMERIC(16, 2)
                                       CHECK (adjusted_extended_total IS NULL OR adjusted_extended_total >= 0);

-- Persist Verizon's awarded cost + invisible deduction added back on auction_results
-- (`final_price` stores the restored customer unit price = verizon_award_price + applied_deduction).
ALTER TABLE auction_results
    ADD COLUMN verizon_award_price NUMERIC(14, 2)
                                   CHECK (verizon_award_price IS NULL OR verizon_award_price >= 0),
    ADD COLUMN applied_deduction   NUMERIC(14, 2) NOT NULL DEFAULT 0
                                   CHECK (applied_deduction >= 0);
