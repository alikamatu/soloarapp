-- Extend deterministic statistical price-range guard configuration and tiered comparable matching.

ALTER TABLE pricing_thresholds
    ADD COLUMN IF NOT EXISTS is_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    ADD COLUMN IF NOT EXISTS fallback_pct_low NUMERIC(6, 4) NOT NULL DEFAULT 0.3500
        CHECK (fallback_pct_low > 0 AND fallback_pct_low < 1),
    ADD COLUMN IF NOT EXISTS fallback_pct_high NUMERIC(6, 4) NOT NULL DEFAULT 0.3500
        CHECK (fallback_pct_high > 0 AND fallback_pct_high <= 5),
    ADD COLUMN IF NOT EXISTS severe_low_ratio NUMERIC(6, 4) NOT NULL DEFAULT 0.4000
        CHECK (severe_low_ratio > 0 AND severe_low_ratio < 1),
    ADD COLUMN IF NOT EXISTS severe_high_ratio NUMERIC(6, 4) NOT NULL DEFAULT 2.5000
        CHECK (severe_high_ratio > 1 AND severe_high_ratio <= 20);

ALTER TABLE price_observations
    ADD COLUMN IF NOT EXISTS sku TEXT,
    ADD COLUMN IF NOT EXISTS match_tier TEXT NOT NULL DEFAULT 'sku_grade'
        CHECK (match_tier IN ('sku_grade', 'desc_grade', 'category_grade')),
    ADD COLUMN IF NOT EXISTS source_bid_item_id UUID REFERENCES bid_items (id) ON DELETE SET NULL,
    ADD COLUMN IF NOT EXISTS source_result_id UUID REFERENCES auction_results (id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS idx_price_observations_tier_group
    ON price_observations (match_tier, comparable_key, observation_type, currency, observed_at DESC)
    WHERE is_excluded = FALSE;

CREATE UNIQUE INDEX IF NOT EXISTS uq_price_observations_bid_item_tier
    ON price_observations (source_bid_item_id, match_tier, observation_type)
    WHERE source_bid_item_id IS NOT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS uq_price_observations_result_tier
    ON price_observations (source_result_id, match_tier, observation_type)
    WHERE source_result_id IS NOT NULL;

ALTER TABLE price_profiles
    ADD COLUMN IF NOT EXISTS match_tier TEXT NOT NULL DEFAULT 'sku_grade'
        CHECK (match_tier IN ('sku_grade', 'desc_grade', 'category_grade')),
    ADD COLUMN IF NOT EXISTS display_label TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS sku TEXT,
    ADD COLUMN IF NOT EXISTS category TEXT,
    ADD COLUMN IF NOT EXISTS grade TEXT;

CREATE INDEX IF NOT EXISTS idx_price_profiles_tier_lookup
    ON price_profiles (match_tier, comparable_key, observation_type, currency);

CREATE INDEX IF NOT EXISTS idx_price_profiles_count_updated
    ON price_profiles (observation_count DESC, updated_at DESC);

-- Seed default active statistical price guard rule if no active rule exists yet.
INSERT INTO pricing_thresholds (
    name,
    observation_type,
    min_sample_size,
    low_iqr_multiplier,
    high_iqr_multiplier,
    is_active,
    is_enabled,
    fallback_pct_low,
    fallback_pct_high,
    severe_low_ratio,
    severe_high_ratio
)
SELECT
    'Default Verizon Price Guard',
    'winning_price',
    3,
    1.5000,
    1.5000,
    TRUE,
    TRUE,
    0.3500,
    0.3500,
    0.4000,
    2.5000
WHERE NOT EXISTS (
    SELECT 1 FROM pricing_thresholds WHERE is_active = TRUE
);
