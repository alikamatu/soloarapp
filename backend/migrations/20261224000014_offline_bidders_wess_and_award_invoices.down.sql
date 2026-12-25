ALTER TABLE auction_results DROP COLUMN IF EXISTS awarded_quantity;

DELETE FROM exports WHERE export_type IN ('wess_submission', 'verizon_sheet');
ALTER TABLE exports
    DROP CONSTRAINT IF EXISTS exports_export_type_check,
    ADD CONSTRAINT exports_export_type_check
        CHECK (export_type IN ('aggregated_highest', 'individual_customer', 'all_bids_detail'));

DROP VIEW IF EXISTS ranked_active_bids;

DELETE FROM auction_item_tie_overrides WHERE is_forced;
ALTER TABLE auction_item_tie_overrides DROP COLUMN IF EXISTS is_forced;
ALTER TABLE auctions DROP COLUMN IF EXISTS winner_rule;

DROP TABLE IF EXISTS auction_item_submission_prices;

UPDATE highest_bid_snapshots
SET deduction_scope = 'per_file'
WHERE deduction_scope IN ('per_customer', 'manual');
ALTER TABLE highest_bid_snapshots
    DROP CONSTRAINT IF EXISTS highest_bid_snapshots_deduction_scope_check,
    ADD CONSTRAINT highest_bid_snapshots_deduction_scope_check
        CHECK (deduction_scope IN ('none', 'global', 'per_file'));

DELETE FROM auction_bid_deductions WHERE customer_id IS NOT NULL;
DROP INDEX IF EXISTS uq_auction_bid_deductions_per_customer;
DROP INDEX IF EXISTS uq_auction_bid_deductions_global;
ALTER TABLE auction_bid_deductions
    DROP CONSTRAINT IF EXISTS chk_auction_bid_deductions_single_scope,
    DROP COLUMN IF EXISTS customer_id;
CREATE UNIQUE INDEX uq_auction_bid_deductions_global
    ON auction_bid_deductions (auction_id)
    WHERE import_id IS NULL;

ALTER TABLE bids
    DROP COLUMN IF EXISTS source_file_id,
    DROP COLUMN IF EXISTS source_filename;

DROP TABLE IF EXISTS sale_details;
DROP TABLE IF EXISTS bidder_profiles;
