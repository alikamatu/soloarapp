ALTER TABLE auction_results
    DROP COLUMN IF EXISTS applied_deduction,
    DROP COLUMN IF EXISTS verizon_award_price;

ALTER TABLE highest_bid_snapshots
    DROP COLUMN IF EXISTS adjusted_extended_total,
    DROP COLUMN IF EXISTS adjusted_unit_price,
    DROP COLUMN IF EXISTS deduction_scope,
    DROP COLUMN IF EXISTS deduction_amount;

DROP TABLE IF EXISTS auction_bid_deductions;
