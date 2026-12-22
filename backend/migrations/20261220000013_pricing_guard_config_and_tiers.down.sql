DELETE FROM pricing_thresholds WHERE name = 'Default Verizon Price Guard';

DROP INDEX IF EXISTS idx_price_profiles_count_updated;
DROP INDEX IF EXISTS idx_price_profiles_tier_lookup;

ALTER TABLE price_profiles
    DROP COLUMN IF EXISTS grade,
    DROP COLUMN IF EXISTS category,
    DROP COLUMN IF EXISTS sku,
    DROP COLUMN IF EXISTS display_label,
    DROP COLUMN IF EXISTS match_tier;

DROP INDEX IF EXISTS uq_price_observations_result_tier;
DROP INDEX IF EXISTS uq_price_observations_bid_item_tier;
DROP INDEX IF EXISTS idx_price_observations_tier_group;

ALTER TABLE price_observations
    DROP COLUMN IF EXISTS source_result_id,
    DROP COLUMN IF EXISTS source_bid_item_id,
    DROP COLUMN IF EXISTS match_tier,
    DROP COLUMN IF EXISTS sku;

ALTER TABLE pricing_thresholds
    DROP COLUMN IF EXISTS severe_high_ratio,
    DROP COLUMN IF EXISTS severe_low_ratio,
    DROP COLUMN IF EXISTS fallback_pct_high,
    DROP COLUMN IF EXISTS fallback_pct_low,
    DROP COLUMN IF EXISTS is_enabled;
