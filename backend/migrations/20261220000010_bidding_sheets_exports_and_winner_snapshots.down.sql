DROP TABLE IF EXISTS highest_bid_snapshots;
DROP TABLE IF EXISTS export_preferences;

DROP INDEX IF EXISTS idx_exports_type_created;
DROP INDEX IF EXISTS idx_exports_auction_created;

ALTER TABLE exports
    DROP COLUMN IF EXISTS multi_sheet,
    DROP COLUMN IF EXISTS include_unbid_rows,
    DROP COLUMN IF EXISTS included_columns,
    DROP COLUMN IF EXISTS excluded_columns,
    DROP COLUMN IF EXISTS original_filename_stem,
    DROP COLUMN IF EXISTS customer_id,
    DROP COLUMN IF EXISTS import_id,
    DROP COLUMN IF EXISTS format,
    DROP COLUMN IF EXISTS export_type;

DROP TABLE IF EXISTS auction_item_tie_overrides;
DROP TABLE IF EXISTS customer_bid_drafts;

DROP INDEX IF EXISTS idx_bids_import_customer;
DROP INDEX IF EXISTS idx_bid_items_import_customer;
DROP INDEX IF EXISTS idx_bid_items_aggregation;
DROP INDEX IF EXISTS uq_bid_items_active_customer_item;

ALTER TABLE bid_items
    DROP COLUMN IF EXISTS submitted_username,
    DROP COLUMN IF EXISTS import_id;

ALTER TABLE bids
    DROP COLUMN IF EXISTS submitted_username,
    DROP COLUMN IF EXISTS import_id;
