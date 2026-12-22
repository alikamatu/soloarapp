use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;

use crate::config::database::{DbPool, DbTransaction};
use crate::shared::{AppResult, PaginationParams};

use super::dto::ListPriceProfilesQuery;
use super::model::{
    build_comparable_candidates, ComparableCandidate, ItemPricingMetadataRow, MatchTier,
    ObservationType, PriceObservationRow, PriceProfileRow, PricingThresholdRow,
};

/// Fetch the currently active pricing threshold configuration (auto-creating default if missing).
pub async fn get_active_threshold(pool: &DbPool) -> AppResult<PricingThresholdRow> {
    if let Some(row) = sqlx::query_as::<_, PricingThresholdRow>(
        r#"
        SELECT
            id,
            name,
            observation_type,
            min_sample_size,
            low_iqr_multiplier,
            high_iqr_multiplier,
            fallback_pct_low,
            fallback_pct_high,
            severe_low_ratio,
            severe_high_ratio,
            is_enabled,
            is_active,
            updated_at
        FROM pricing_thresholds
        WHERE is_active = TRUE
        LIMIT 1
        "#,
    )
    .fetch_optional(pool)
    .await?
    {
        return Ok(row);
    }

    let inserted = sqlx::query_as::<_, PricingThresholdRow>(
        r#"
        INSERT INTO pricing_thresholds (
            name,
            observation_type,
            min_sample_size,
            low_iqr_multiplier,
            high_iqr_multiplier,
            fallback_pct_low,
            fallback_pct_high,
            severe_low_ratio,
            severe_high_ratio,
            is_enabled,
            is_active
        )
        VALUES ('Default Verizon Price Guard', 'winning_price', 3, 1.5000, 1.5000, 0.3500, 0.3500, 0.4000, 2.5000, TRUE, TRUE)
        RETURNING
            id,
            name,
            observation_type,
            min_sample_size,
            low_iqr_multiplier,
            high_iqr_multiplier,
            fallback_pct_low,
            fallback_pct_high,
            severe_low_ratio,
            severe_high_ratio,
            is_enabled,
            is_active,
            updated_at
        "#,
    )
    .fetch_one(pool)
    .await?;

    Ok(inserted)
}

#[allow(clippy::too_many_arguments)]
pub async fn update_active_threshold_in_tx(
    tx: &mut DbTransaction<'_>,
    threshold_id: Uuid,
    is_enabled: bool,
    min_sample_size: i32,
    low_iqr_multiplier: Decimal,
    high_iqr_multiplier: Decimal,
    fallback_pct_low: Decimal,
    fallback_pct_high: Decimal,
    severe_low_ratio: Decimal,
    severe_high_ratio: Decimal,
    updated_by: Uuid,
) -> AppResult<PricingThresholdRow> {
    let row = sqlx::query_as::<_, PricingThresholdRow>(
        r#"
        UPDATE pricing_thresholds
        SET is_enabled = $2,
            min_sample_size = $3,
            low_iqr_multiplier = $4,
            high_iqr_multiplier = $5,
            fallback_pct_low = $6,
            fallback_pct_high = $7,
            severe_low_ratio = $8,
            severe_high_ratio = $9,
            updated_by = $10
        WHERE id = $1
        RETURNING
            id,
            name,
            observation_type,
            min_sample_size,
            low_iqr_multiplier,
            high_iqr_multiplier,
            fallback_pct_low,
            fallback_pct_high,
            severe_low_ratio,
            severe_high_ratio,
            is_enabled,
            is_active,
            updated_at
        "#,
    )
    .bind(threshold_id)
    .bind(is_enabled)
    .bind(min_sample_size)
    .bind(low_iqr_multiplier)
    .bind(high_iqr_multiplier)
    .bind(fallback_pct_low)
    .bind(fallback_pct_high)
    .bind(severe_low_ratio)
    .bind(severe_high_ratio)
    .bind(updated_by)
    .fetch_one(&mut **tx)
    .await?;

    Ok(row)
}

pub async fn count_profiles_and_observations(pool: &DbPool) -> AppResult<(i64, i64)> {
    let profiles: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM price_profiles WHERE observation_count > 0",
    )
    .fetch_one(pool)
    .await?;
    let observations: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM price_observations WHERE is_excluded = FALSE",
    )
    .fetch_one(pool)
    .await?;
    Ok((profiles, observations))
}

/// Fetch item metadata needed to compute comparable keys for a batch of `auction_item_id`s.
pub async fn fetch_items_metadata(
    pool: &DbPool,
    item_ids: &[Uuid],
) -> AppResult<Vec<ItemPricingMetadataRow>> {
    if item_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_as::<_, ItemPricingMetadataRow>(
        r#"
        SELECT
            id AS auction_item_id,
            source_item_id,
            category,
            grade,
            description,
            raw_row_data
        FROM auction_items
        WHERE id = ANY($1)
        "#,
    )
    .bind(item_ids)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

pub async fn fetch_items_metadata_in_tx(
    tx: &mut DbTransaction<'_>,
    item_ids: &[Uuid],
) -> AppResult<Vec<ItemPricingMetadataRow>> {
    if item_ids.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_as::<_, ItemPricingMetadataRow>(
        r#"
        SELECT
            id AS auction_item_id,
            source_item_id,
            category,
            grade,
            description,
            raw_row_data
        FROM auction_items
        WHERE id = ANY($1)
        "#,
    )
    .bind(item_ids)
    .fetch_all(&mut **tx)
    .await?;

    Ok(rows)
}

/// Batch fetch learned `price_profiles` matching any of the supplied `comparable_key`s.
pub async fn fetch_profiles_by_keys(
    pool: &DbPool,
    keys: &[String],
) -> AppResult<Vec<PriceProfileRow>> {
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_as::<_, PriceProfileRow>(
        r#"
        SELECT
            id,
            match_tier,
            comparable_key,
            display_label,
            sku,
            category,
            grade,
            observation_type,
            currency,
            observation_count,
            min_price,
            max_price,
            avg_price,
            p25_price,
            median_price,
            p75_price,
            most_recent_observation_at,
            calculated_at,
            updated_at
        FROM price_profiles
        WHERE comparable_key = ANY($1)
          AND currency = 'USD'
          AND observation_count > 0
        "#,
    )
    .bind(keys)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

pub async fn fetch_profiles_by_keys_in_tx(
    tx: &mut DbTransaction<'_>,
    keys: &[String],
) -> AppResult<Vec<PriceProfileRow>> {
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let rows = sqlx::query_as::<_, PriceProfileRow>(
        r#"
        SELECT
            id,
            match_tier,
            comparable_key,
            display_label,
            sku,
            category,
            grade,
            observation_type,
            currency,
            observation_count,
            min_price,
            max_price,
            avg_price,
            p25_price,
            median_price,
            p75_price,
            most_recent_observation_at,
            calculated_at,
            updated_at
        FROM price_profiles
        WHERE comparable_key = ANY($1)
          AND currency = 'USD'
          AND observation_count > 0
        "#,
    )
    .bind(keys)
    .fetch_all(&mut **tx)
    .await?;

    Ok(rows)
}

/// Upsert one `submitted_bid` observation per comparable tier for a bid item inside a transaction.
#[allow(clippy::too_many_arguments)]
pub async fn upsert_bid_observation_in_tx(
    tx: &mut DbTransaction<'_>,
    bid_item_id: Uuid,
    auction_item_id: Uuid,
    candidate: &ComparableCandidate,
    price: Decimal,
    observed_at: DateTime<Utc>,
    source_reference: &str,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO price_observations (
            auction_item_id,
            match_tier,
            comparable_key,
            sku,
            model,
            category,
            grade,
            observation_type,
            price,
            currency,
            observed_at,
            source_reference,
            source_bid_item_id
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, 'submitted_bid', $8, 'USD', $9, $10, $11)
        ON CONFLICT (source_bid_item_id, match_tier, observation_type)
        WHERE source_bid_item_id IS NOT NULL
        DO UPDATE SET
            comparable_key = EXCLUDED.comparable_key,
            sku = EXCLUDED.sku,
            model = EXCLUDED.model,
            category = EXCLUDED.category,
            grade = EXCLUDED.grade,
            price = EXCLUDED.price,
            observed_at = EXCLUDED.observed_at,
            source_reference = EXCLUDED.source_reference
        "#,
    )
    .bind(auction_item_id)
    .bind(candidate.match_tier.as_str())
    .bind(&candidate.comparable_key)
    .bind(&candidate.sku)
    .bind(&candidate.model)
    .bind(&candidate.category)
    .bind(&candidate.grade)
    .bind(price)
    .bind(observed_at)
    .bind(source_reference)
    .bind(bid_item_id)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

/// Upsert one `winning_price` or `final_price` observation per comparable tier for an auction result.
#[allow(clippy::too_many_arguments)]
pub async fn upsert_result_observation_in_tx(
    tx: &mut DbTransaction<'_>,
    result_id: Uuid,
    auction_item_id: Uuid,
    candidate: &ComparableCandidate,
    observation_type: ObservationType,
    price: Decimal,
    observed_at: DateTime<Utc>,
    source_reference: &str,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO price_observations (
            auction_item_id,
            match_tier,
            comparable_key,
            sku,
            model,
            category,
            grade,
            observation_type,
            price,
            currency,
            observed_at,
            source_reference,
            source_result_id
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'USD', $10, $11, $12)
        ON CONFLICT (source_result_id, match_tier, observation_type)
        WHERE source_result_id IS NOT NULL
        DO UPDATE SET
            comparable_key = EXCLUDED.comparable_key,
            sku = EXCLUDED.sku,
            model = EXCLUDED.model,
            category = EXCLUDED.category,
            grade = EXCLUDED.grade,
            price = EXCLUDED.price,
            observed_at = EXCLUDED.observed_at,
            source_reference = EXCLUDED.source_reference
        "#,
    )
    .bind(auction_item_id)
    .bind(candidate.match_tier.as_str())
    .bind(&candidate.comparable_key)
    .bind(&candidate.sku)
    .bind(&candidate.model)
    .bind(&candidate.category)
    .bind(&candidate.grade)
    .bind(observation_type.as_str())
    .bind(price)
    .bind(observed_at)
    .bind(source_reference)
    .bind(result_id)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

/// Recompute one `(comparable_key, observation_type)` row in `price_profiles` from non-excluded observations.
pub async fn recompute_profile_in_tx(
    tx: &mut DbTransaction<'_>,
    candidate: &ComparableCandidate,
    observation_type: ObservationType,
) -> AppResult<()> {
    sqlx::query(
        r#"
        WITH agg AS (
            SELECT
                COUNT(*)::INT AS obs_count,
                MIN(price)::NUMERIC(14, 2) AS min_price,
                MAX(price)::NUMERIC(14, 2) AS max_price,
                ROUND(AVG(price), 2)::NUMERIC(14, 2) AS avg_price,
                ROUND((PERCENTILE_CONT(0.25) WITHIN GROUP (ORDER BY price))::NUMERIC, 2)::NUMERIC(14, 2) AS p25_price,
                ROUND((PERCENTILE_CONT(0.50) WITHIN GROUP (ORDER BY price))::NUMERIC, 2)::NUMERIC(14, 2) AS median_price,
                ROUND((PERCENTILE_CONT(0.75) WITHIN GROUP (ORDER BY price))::NUMERIC, 2)::NUMERIC(14, 2) AS p75_price,
                MAX(observed_at) AS latest_at
            FROM price_observations
            WHERE comparable_key = $1
              AND observation_type = $2
              AND currency = 'USD'
              AND is_excluded = FALSE
        )
        INSERT INTO price_profiles (
            comparable_key,
            observation_type,
            currency,
            match_tier,
            display_label,
            sku,
            category,
            grade,
            observation_count,
            min_price,
            max_price,
            avg_price,
            p25_price,
            median_price,
            p75_price,
            most_recent_observation_at,
            calculated_at
        )
        SELECT
            $1,
            $2,
            'USD',
            $3,
            $4,
            $5,
            $6,
            $7,
            agg.obs_count,
            agg.min_price,
            agg.max_price,
            agg.avg_price,
            agg.p25_price,
            agg.median_price,
            agg.p75_price,
            agg.latest_at,
            NOW()
        FROM agg
        ON CONFLICT (comparable_key, observation_type, currency)
        DO UPDATE SET
            match_tier = EXCLUDED.match_tier,
            display_label = CASE
                WHEN EXCLUDED.display_label <> '' THEN EXCLUDED.display_label
                ELSE price_profiles.display_label
            END,
            sku = COALESCE(EXCLUDED.sku, price_profiles.sku),
            category = COALESCE(EXCLUDED.category, price_profiles.category),
            grade = COALESCE(EXCLUDED.grade, price_profiles.grade),
            observation_count = EXCLUDED.observation_count,
            min_price = EXCLUDED.min_price,
            max_price = EXCLUDED.max_price,
            avg_price = EXCLUDED.avg_price,
            p25_price = EXCLUDED.p25_price,
            median_price = EXCLUDED.median_price,
            p75_price = EXCLUDED.p75_price,
            most_recent_observation_at = EXCLUDED.most_recent_observation_at,
            calculated_at = NOW()
        "#,
    )
    .bind(&candidate.comparable_key)
    .bind(observation_type.as_str())
    .bind(candidate.match_tier.as_str())
    .bind(&candidate.display_label)
    .bind(&candidate.sku)
    .bind(&candidate.category)
    .bind(&candidate.grade)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

/// Recompute one profile strictly by `(comparable_key, observation_type)` (used after excluding an observation).
pub async fn recompute_profile_by_key_in_tx(
    tx: &mut DbTransaction<'_>,
    comparable_key: &str,
    observation_type: &str,
) -> AppResult<()> {
    sqlx::query(
        r#"
        WITH agg AS (
            SELECT
                COUNT(*)::INT AS obs_count,
                MIN(price)::NUMERIC(14, 2) AS min_price,
                MAX(price)::NUMERIC(14, 2) AS max_price,
                ROUND(AVG(price), 2)::NUMERIC(14, 2) AS avg_price,
                ROUND((PERCENTILE_CONT(0.25) WITHIN GROUP (ORDER BY price))::NUMERIC, 2)::NUMERIC(14, 2) AS p25_price,
                ROUND((PERCENTILE_CONT(0.50) WITHIN GROUP (ORDER BY price))::NUMERIC, 2)::NUMERIC(14, 2) AS median_price,
                ROUND((PERCENTILE_CONT(0.75) WITHIN GROUP (ORDER BY price))::NUMERIC, 2)::NUMERIC(14, 2) AS p75_price,
                MAX(observed_at) AS latest_at
            FROM price_observations
            WHERE comparable_key = $1
              AND observation_type = $2
              AND currency = 'USD'
              AND is_excluded = FALSE
        )
        UPDATE price_profiles p
        SET observation_count = agg.obs_count,
            min_price = agg.min_price,
            max_price = agg.max_price,
            avg_price = agg.avg_price,
            p25_price = agg.p25_price,
            median_price = agg.median_price,
            p75_price = agg.p75_price,
            most_recent_observation_at = agg.latest_at,
            calculated_at = NOW()
        FROM agg
        WHERE p.comparable_key = $1
          AND p.observation_type = $2
          AND p.currency = 'USD'
        "#,
    )
    .bind(comparable_key)
    .bind(observation_type)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

#[derive(Debug, sqlx::FromRow)]
struct HistoricalBidSeedRow {
    bid_item_id: Uuid,
    auction_item_id: Uuid,
    source_item_id: String,
    category: Option<String>,
    grade: Option<String>,
    description: Option<String>,
    raw_row_data: serde_json::Value,
    amount: Decimal,
    submitted_at: DateTime<Utc>,
}

#[derive(Debug, sqlx::FromRow)]
struct HistoricalResultSeedRow {
    result_id: Uuid,
    auction_item_id: Uuid,
    source_item_id: String,
    category: Option<String>,
    grade: Option<String>,
    description: Option<String>,
    raw_row_data: serde_json::Value,
    winning_bid_amount: Option<Decimal>,
    final_price: Option<Decimal>,
    result_date: DateTime<Utc>,
}

/// Backfill `price_observations` from all existing active bids and won auction results,
/// then rebuild all `price_profiles` atomically.
pub async fn backfill_and_recalculate_all_in_tx(
    tx: &mut DbTransaction<'_>,
) -> AppResult<(i64, i64)> {
    let bid_rows = sqlx::query_as::<_, HistoricalBidSeedRow>(
        r#"
        SELECT
            bi.id AS bid_item_id,
            bi.auction_item_id,
            ai.source_item_id,
            ai.category,
            ai.grade,
            ai.description,
            ai.raw_row_data,
            bi.amount,
            bi.submitted_at
        FROM bid_items bi
        JOIN auction_items ai ON ai.id = bi.auction_item_id
        WHERE bi.status IN ('submitted', 'revised', 'locked')
          AND bi.amount > 0
        "#,
    )
    .fetch_all(&mut **tx)
    .await?;

    let mut synced_obs = 0_i64;
    let mut touched: std::collections::HashMap<(String, ObservationType), ComparableCandidate> =
        std::collections::HashMap::new();

    for row in bid_rows {
        let candidates = build_comparable_candidates(
            row.category.as_deref(),
            row.grade.as_deref(),
            row.description.as_deref(),
            &row.raw_row_data,
        );
        let src = format!("bid:{}", row.source_item_id);
        for cand in candidates {
            upsert_bid_observation_in_tx(
                tx,
                row.bid_item_id,
                row.auction_item_id,
                &cand,
                row.amount,
                row.submitted_at,
                &src,
            )
            .await?;
            synced_obs += 1;
            touched
                .entry((cand.comparable_key.clone(), ObservationType::SubmittedBid))
                .or_insert(cand);
        }
    }

    let result_rows = sqlx::query_as::<_, HistoricalResultSeedRow>(
        r#"
        SELECT
            ar.id AS result_id,
            ar.auction_item_id,
            ai.source_item_id,
            ai.category,
            ai.grade,
            ai.description,
            ai.raw_row_data,
            ar.winning_bid_amount,
            ar.final_price,
            ar.result_date
        FROM auction_results ar
        JOIN auction_items ai ON ai.id = ar.auction_item_id
        WHERE ar.is_current = TRUE
          AND ar.outcome_status = 'won'
        "#,
    )
    .fetch_all(&mut **tx)
    .await?;

    for row in result_rows {
        let candidates = build_comparable_candidates(
            row.category.as_deref(),
            row.grade.as_deref(),
            row.description.as_deref(),
            &row.raw_row_data,
        );
        let src = format!("result:{}", row.source_item_id);

        if let Some(won_price) = row.final_price.or(row.winning_bid_amount) {
            if won_price > Decimal::ZERO {
                for cand in &candidates {
                    upsert_result_observation_in_tx(
                        tx,
                        row.result_id,
                        row.auction_item_id,
                        cand,
                        ObservationType::WinningPrice,
                        won_price,
                        row.result_date,
                        &src,
                    )
                    .await?;
                    synced_obs += 1;
                    touched
                        .entry((cand.comparable_key.clone(), ObservationType::WinningPrice))
                        .or_insert_with(|| cand.clone());
                }
            }
        }
        if let Some(final_price) = row.final_price {
            if final_price > Decimal::ZERO {
                for cand in &candidates {
                    upsert_result_observation_in_tx(
                        tx,
                        row.result_id,
                        row.auction_item_id,
                        cand,
                        ObservationType::FinalPrice,
                        final_price,
                        row.result_date,
                        &src,
                    )
                    .await?;
                    synced_obs += 1;
                    touched
                        .entry((cand.comparable_key.clone(), ObservationType::FinalPrice))
                        .or_insert_with(|| cand.clone());
                }
            }
        }
    }

    let mut profiles_updated = 0_i64;
    for ((_, obs_type), cand) in touched {
        recompute_profile_in_tx(tx, &cand, obs_type).await?;
        profiles_updated += 1;
    }

    // Also recompute any pre-existing profiles whose observations may have been excluded manually.
    let existing_keys: Vec<(String, String)> = sqlx::query_as(
        "SELECT comparable_key, observation_type FROM price_profiles WHERE currency = 'USD'",
    )
    .fetch_all(&mut **tx)
    .await?;
    for (k, obs_t) in existing_keys {
        recompute_profile_by_key_in_tx(tx, &k, &obs_t).await?;
    }

    Ok((synced_obs, profiles_updated))
}

/// Paginated list of learned statistical price profiles for admin inspection.
pub async fn list_price_profiles(
    pool: &DbPool,
    query: &ListPriceProfilesQuery,
    pagination: PaginationParams,
) -> AppResult<(Vec<PriceProfileRow>, u64)> {
    let mut count_qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        "SELECT COUNT(*)::BIGINT FROM price_profiles WHERE observation_count > 0",
    );
    push_profile_filters(&mut count_qb, query);
    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut list_qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            id,
            match_tier,
            comparable_key,
            display_label,
            sku,
            category,
            grade,
            observation_type,
            currency,
            observation_count,
            min_price,
            max_price,
            avg_price,
            p25_price,
            median_price,
            p75_price,
            most_recent_observation_at,
            calculated_at,
            updated_at
        FROM price_profiles
        WHERE observation_count > 0
        "#,
    );
    push_profile_filters(&mut list_qb, query);
    list_qb.push(" ORDER BY observation_count DESC, updated_at DESC LIMIT ");
    list_qb.push_bind(pagination.limit());
    list_qb.push(" OFFSET ");
    list_qb.push_bind(pagination.offset());

    let rows: Vec<PriceProfileRow> = list_qb.build_query_as().fetch_all(pool).await?;
    Ok((rows, u64::try_from(total.max(0)).unwrap_or(0)))
}

fn push_profile_filters(qb: &mut QueryBuilder<'_, Postgres>, query: &ListPriceProfilesQuery) {
    if let Some(tier) = query
        .match_tier
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
    {
        qb.push(" AND match_tier = ");
        qb.push_bind(tier.to_ascii_lowercase());
    }

    if let Some(obs) = query
        .observation_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
    {
        qb.push(" AND observation_type = ");
        qb.push_bind(obs.to_ascii_lowercase());
    }

    if let Some(search) = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{search}%");
        qb.push(" AND (");
        qb.push("display_label ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR comparable_key ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(sku, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(category, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(grade, '') ILIKE ");
        qb.push_bind(pattern);
        qb.push(")");
    }
}

pub async fn find_profile_by_id(pool: &DbPool, id: Uuid) -> AppResult<Option<PriceProfileRow>> {
    let row = sqlx::query_as::<_, PriceProfileRow>(
        r#"
        SELECT
            id,
            match_tier,
            comparable_key,
            display_label,
            sku,
            category,
            grade,
            observation_type,
            currency,
            observation_count,
            min_price,
            max_price,
            avg_price,
            p25_price,
            median_price,
            p75_price,
            most_recent_observation_at,
            calculated_at,
            updated_at
        FROM price_profiles
        WHERE id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    Ok(row)
}

pub async fn list_observations_for_profile(
    pool: &DbPool,
    comparable_key: &str,
    observation_type: &str,
    limit: i64,
) -> AppResult<Vec<PriceObservationRow>> {
    let rows = sqlx::query_as::<_, PriceObservationRow>(
        r#"
        SELECT
            id,
            auction_item_id,
            match_tier,
            comparable_key,
            sku,
            model,
            category,
            grade,
            observation_type,
            price,
            currency,
            observed_at,
            source_reference,
            is_excluded,
            exclusion_reason
        FROM price_observations
        WHERE comparable_key = $1
          AND observation_type = $2
          AND currency = 'USD'
        ORDER BY observed_at DESC
        LIMIT $3
        "#,
    )
    .bind(comparable_key)
    .bind(observation_type)
    .bind(limit.clamp(1, 100))
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

pub async fn set_observation_excluded_in_tx(
    tx: &mut DbTransaction<'_>,
    observation_id: Uuid,
    is_excluded: bool,
    reason: Option<&str>,
) -> AppResult<Option<PriceObservationRow>> {
    let row = sqlx::query_as::<_, PriceObservationRow>(
        r#"
        UPDATE price_observations
        SET is_excluded = $2,
            exclusion_reason = $3
        WHERE id = $1
        RETURNING
            id,
            auction_item_id,
            match_tier,
            comparable_key,
            sku,
            model,
            category,
            grade,
            observation_type,
            price,
            currency,
            observed_at,
            source_reference,
            is_excluded,
            exclusion_reason
        "#,
    )
    .bind(observation_id)
    .bind(is_excluded)
    .bind(reason)
    .fetch_optional(&mut **tx)
    .await?;

    Ok(row)
}

/// Unused helper guard so `MatchTier` stays imported cleanly if needed.
#[allow(dead_code)]
fn _tier_check(_: MatchTier) {}
