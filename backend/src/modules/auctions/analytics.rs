use chrono::{DateTime, Duration, NaiveDate, Utc};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::api::AppState;
use crate::modules::bidding::service::format_money;
use crate::shared::AppResult;

/// Query parameters for `GET /api/v1/auctions/analytics`.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct DashboardAnalyticsQuery {
    /// Time window: `7d`, `30d` (default), `90d`, or `all`.
    pub range: Option<String>,
}

/// Executive financial, participation, coverage, and price-guard KPIs.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AnalyticsOverviewKpis {
    pub range: String,
    pub total_gross_bid_value: String,
    pub total_won_customer_value: String,
    pub total_verizon_award_cost: String,
    pub total_realized_margin: String,
    pub margin_percent: String,
    pub published_listings: i64,
    pub listings_with_bids: i64,
    pub bid_coverage_percent: String,
    pub total_active_bids: i64,
    pub avg_bids_per_covered_listing: String,
    pub participating_customers: i64,
    pub won_lots_count: i64,
    pub price_warnings_caught: i64,
    pub price_warnings_acknowledged: i64,
    pub learned_price_profiles: i64,
}

/// Daily bid volume & offered value point for the trend chart.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DailyBidActivityPoint {
    pub date: String,
    pub bid_count: i64,
    pub unique_bidders: i64,
    pub total_bid_value: String,
    pub total_bid_value_num: f64,
}

/// Per-auction performance comparison row.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuctionPerformanceRowDto {
    pub auction_id: Uuid,
    pub title: String,
    pub status: String,
    pub total_listings: i64,
    pub covered_listings: i64,
    pub coverage_percent: String,
    pub active_bidders: i64,
    pub gross_highest_bid_value: String,
    pub won_customer_value: String,
    pub realized_margin: String,
    pub created_at: DateTime<Utc>,
}

/// Top bidding & winning customer leaderboard row.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TopCustomerPerformanceDto {
    pub customer_id: Uuid,
    pub username: String,
    pub full_name: String,
    pub company_name: Option<String>,
    pub bids_placed: i64,
    pub won_lots: i64,
    pub win_rate_percent: String,
    pub total_bid_value: String,
    pub total_won_value: String,
}

/// Demand & average pricing breakdown by OEM category or Disposition grade.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct InventoryDemandBreakdownDto {
    pub label: String,
    pub listings_count: i64,
    pub covered_listings: i64,
    pub coverage_percent: String,
    pub total_bids: i64,
    pub avg_unit_price: Option<String>,
    pub gross_bid_value: String,
}

/// Full administrator dashboard analytics payload (`GET /api/v1/auctions/analytics`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AdminDashboardAnalyticsResponse {
    pub kpis: AnalyticsOverviewKpis,
    pub daily_activity: Vec<DailyBidActivityPoint>,
    pub auction_performance: Vec<AuctionPerformanceRowDto>,
    pub top_customers: Vec<TopCustomerPerformanceDto>,
    pub category_breakdown: Vec<InventoryDemandBreakdownDto>,
    pub grade_breakdown: Vec<InventoryDemandBreakdownDto>,
}

#[derive(Debug, FromRow)]
struct KpiDbRow {
    total_gross_bid_value: Decimal,
    total_won_customer_value: Decimal,
    total_verizon_award_cost: Decimal,
    total_realized_margin: Decimal,
    published_listings: i64,
    listings_with_bids: i64,
    total_active_bids: i64,
    participating_customers: i64,
    won_lots_count: i64,
    price_warnings_caught: i64,
    price_warnings_acknowledged: i64,
    learned_price_profiles: i64,
}

#[derive(Debug, FromRow)]
struct DailyActivityDbRow {
    day: NaiveDate,
    bid_count: i64,
    unique_bidders: i64,
    total_bid_value: Decimal,
}

#[derive(Debug, FromRow)]
struct AuctionPerfDbRow {
    auction_id: Uuid,
    title: String,
    status: String,
    total_listings: i64,
    covered_listings: i64,
    active_bidders: i64,
    gross_highest_bid_value: Decimal,
    won_customer_value: Decimal,
    realized_margin: Decimal,
    created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
struct TopCustomerDbRow {
    customer_id: Uuid,
    username: String,
    full_name: String,
    company_name: Option<String>,
    bids_placed: i64,
    won_lots: i64,
    total_bid_value: Decimal,
    total_won_value: Decimal,
}

#[derive(Debug, FromRow)]
struct DemandBreakdownDbRow {
    label: String,
    listings_count: i64,
    covered_listings: i64,
    total_bids: i64,
    avg_unit_price: Option<Decimal>,
    gross_bid_value: Decimal,
}

fn format_pct(numerator: f64, denominator: f64) -> String {
    if denominator <= 0.0 {
        return "0.0".to_string();
    }
    format!("{:.1}", (numerator / denominator) * 100.0)
}

fn resolve_range(raw: Option<&str>) -> (&'static str, Option<DateTime<Utc>>) {
    let now = Utc::now();
    match raw.map(str::trim).unwrap_or("30d").to_ascii_lowercase().as_str() {
        "7d" => ("7d", Some(now - Duration::days(7))),
        "90d" => ("90d", Some(now - Duration::days(90))),
        "all" => ("all", None),
        _ => ("30d", Some(now - Duration::days(30))),
    }
}

/// Compute executive analytics for the administrator dashboard over `7d`, `30d`, `90d`, or `all`.
pub async fn get_admin_dashboard_analytics(
    state: &AppState,
    query: DashboardAnalyticsQuery,
) -> AppResult<AdminDashboardAnalyticsResponse> {
    let (range_label, since) = resolve_range(query.range.as_deref());

    let kpi_row = sqlx::query_as::<_, KpiDbRow>(
        r#"
        WITH active_bids AS (
            SELECT
                bi.id,
                bi.auction_item_id,
                bi.customer_id,
                bi.amount,
                bi.price_warning_triggered,
                bi.price_warning_acknowledged,
                ai.quantity
            FROM bid_items bi
            JOIN auction_items ai ON ai.id = bi.auction_item_id
            WHERE bi.status IN ('submitted', 'revised', 'locked')
              AND ($1::TIMESTAMPTZ IS NULL OR bi.submitted_at >= $1)
        ),
        highest_per_item AS (
            SELECT
                auction_item_id,
                MAX(amount) AS max_amount,
                MAX(quantity) AS quantity
            FROM active_bids
            GROUP BY auction_item_id
        ),
        won_results AS (
            SELECT
                ar.id,
                COALESCE(ar.final_price, ar.winning_bid_amount, 0) * COALESCE(ar.awarded_quantity, ai.quantity) AS customer_ext,
                COALESCE(ar.verizon_award_price, ar.final_price, ar.winning_bid_amount, 0) * COALESCE(ar.awarded_quantity, ai.quantity) AS vz_ext,
                COALESCE(ar.applied_deduction, 0) * COALESCE(ar.awarded_quantity, ai.quantity) AS margin_ext
            FROM auction_results ar
            JOIN auction_items ai ON ai.id = ar.auction_item_id
            WHERE ar.is_current = TRUE
              AND ar.outcome_status = 'won'
              AND ($1::TIMESTAMPTZ IS NULL OR ar.result_date >= $1)
        )
        SELECT
            COALESCE((SELECT SUM(max_amount * quantity) FROM highest_per_item), 0)::NUMERIC(16, 2) AS total_gross_bid_value,
            COALESCE((SELECT SUM(customer_ext) FROM won_results), 0)::NUMERIC(16, 2) AS total_won_customer_value,
            COALESCE((SELECT SUM(vz_ext) FROM won_results), 0)::NUMERIC(16, 2) AS total_verizon_award_cost,
            COALESCE((SELECT SUM(margin_ext) FROM won_results), 0)::NUMERIC(16, 2) AS total_realized_margin,
            (
                SELECT COUNT(*)::BIGINT
                FROM auction_items ai
                JOIN auctions a ON a.id = ai.auction_id
                WHERE ai.availability_status IN ('published', 'closed')
                  AND ($1::TIMESTAMPTZ IS NULL OR a.created_at >= $1)
            ) AS published_listings,
            (SELECT COUNT(*)::BIGINT FROM highest_per_item) AS listings_with_bids,
            (SELECT COUNT(*)::BIGINT FROM active_bids) AS total_active_bids,
            (SELECT COUNT(DISTINCT customer_id)::BIGINT FROM active_bids) AS participating_customers,
            (SELECT COUNT(*)::BIGINT FROM won_results) AS won_lots_count,
            (SELECT COUNT(*) FILTER (WHERE price_warning_triggered)::BIGINT FROM active_bids) AS price_warnings_caught,
            (SELECT COUNT(*) FILTER (WHERE price_warning_triggered AND price_warning_acknowledged)::BIGINT FROM active_bids) AS price_warnings_acknowledged,
            (SELECT COUNT(*)::BIGINT FROM price_profiles WHERE observation_count > 0) AS learned_price_profiles
        "#,
    )
    .bind(since)
    .fetch_one(&state.db)
    .await?;

    let daily_rows = sqlx::query_as::<_, DailyActivityDbRow>(
        r#"
        SELECT
            DATE_TRUNC('day', bi.submitted_at AT TIME ZONE 'UTC')::DATE AS day,
            COUNT(bi.id)::BIGINT AS bid_count,
            COUNT(DISTINCT bi.customer_id)::BIGINT AS unique_bidders,
            COALESCE(SUM(bi.amount * ai.quantity), 0)::NUMERIC(16, 2) AS total_bid_value
        FROM bid_items bi
        JOIN auction_items ai ON ai.id = bi.auction_item_id
        WHERE bi.status IN ('submitted', 'revised', 'locked')
          AND ($1::TIMESTAMPTZ IS NULL OR bi.submitted_at >= $1)
        GROUP BY 1
        ORDER BY 1 ASC
        LIMIT 90
        "#,
    )
    .bind(since)
    .fetch_all(&state.db)
    .await?;

    let auction_rows = sqlx::query_as::<_, AuctionPerfDbRow>(
        r#"
        WITH item_high AS (
            SELECT
                bi.auction_id,
                bi.auction_item_id,
                MAX(bi.amount) AS max_amount,
                MAX(ai.quantity) AS quantity
            FROM bid_items bi
            JOIN auction_items ai ON ai.id = bi.auction_item_id
            WHERE bi.status IN ('submitted', 'revised', 'locked')
            GROUP BY bi.auction_id, bi.auction_item_id
        ),
        auction_bidders AS (
            SELECT
                auction_id,
                COUNT(DISTINCT customer_id)::BIGINT AS active_bidders
            FROM bid_items
            WHERE status IN ('submitted', 'revised', 'locked')
            GROUP BY auction_id
        ),
        auction_wins AS (
            SELECT
                ar.auction_id,
                COALESCE(SUM(COALESCE(ar.final_price, ar.winning_bid_amount, 0) * COALESCE(ar.awarded_quantity, ai.quantity)), 0)::NUMERIC(16, 2) AS won_customer_value,
                COALESCE(SUM(COALESCE(ar.applied_deduction, 0) * COALESCE(ar.awarded_quantity, ai.quantity)), 0)::NUMERIC(16, 2) AS realized_margin
            FROM auction_results ar
            JOIN auction_items ai ON ai.id = ar.auction_item_id
            WHERE ar.is_current = TRUE
              AND ar.outcome_status = 'won'
            GROUP BY ar.auction_id
        )
        SELECT
            a.id AS auction_id,
            a.title,
            a.status,
            (SELECT COUNT(*)::BIGINT FROM auction_items ai WHERE ai.auction_id = a.id) AS total_listings,
            COALESCE((SELECT COUNT(*)::BIGINT FROM item_high ih WHERE ih.auction_id = a.id), 0) AS covered_listings,
            COALESCE(ab.active_bidders, 0) AS active_bidders,
            COALESCE((SELECT SUM(ih.max_amount * ih.quantity) FROM item_high ih WHERE ih.auction_id = a.id), 0)::NUMERIC(16, 2) AS gross_highest_bid_value,
            COALESCE(aw.won_customer_value, 0)::NUMERIC(16, 2) AS won_customer_value,
            COALESCE(aw.realized_margin, 0)::NUMERIC(16, 2) AS realized_margin,
            a.created_at
        FROM auctions a
        LEFT JOIN auction_bidders ab ON ab.auction_id = a.id
        LEFT JOIN auction_wins aw ON aw.auction_id = a.id
        WHERE ($1::TIMESTAMPTZ IS NULL OR a.created_at >= $1)
        ORDER BY a.created_at DESC
        LIMIT 8
        "#,
    )
    .bind(since)
    .fetch_all(&state.db)
    .await?;

    let customer_rows = sqlx::query_as::<_, TopCustomerDbRow>(
        r#"
        WITH cust_bids AS (
            SELECT
                bi.customer_id,
                COUNT(bi.id)::BIGINT AS bids_placed,
                COALESCE(SUM(bi.amount * ai.quantity), 0)::NUMERIC(16, 2) AS total_bid_value
            FROM bid_items bi
            JOIN auction_items ai ON ai.id = bi.auction_item_id
            WHERE bi.status IN ('submitted', 'revised', 'locked')
              AND ($1::TIMESTAMPTZ IS NULL OR bi.submitted_at >= $1)
            GROUP BY bi.customer_id
        ),
        cust_wins AS (
            SELECT
                ar.winning_customer_id AS customer_id,
                COUNT(ar.id)::BIGINT AS won_lots,
                COALESCE(SUM(COALESCE(ar.final_price, ar.winning_bid_amount, 0) * COALESCE(ar.awarded_quantity, ai.quantity)), 0)::NUMERIC(16, 2) AS total_won_value
            FROM auction_results ar
            JOIN auction_items ai ON ai.id = ar.auction_item_id
            WHERE ar.is_current = TRUE
              AND ar.outcome_status = 'won'
              AND ar.winning_customer_id IS NOT NULL
              AND ($1::TIMESTAMPTZ IS NULL OR ar.result_date >= $1)
            GROUP BY ar.winning_customer_id
        )
        SELECT
            u.id AS customer_id,
            COALESCE(NULLIF(bp.short_name, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS username,
            u.full_name,
            u.company_name,
            COALESCE(cb.bids_placed, 0) AS bids_placed,
            COALESCE(cw.won_lots, 0) AS won_lots,
            COALESCE(cb.total_bid_value, 0)::NUMERIC(16, 2) AS total_bid_value,
            COALESCE(cw.total_won_value, 0)::NUMERIC(16, 2) AS total_won_value
        FROM users u
        JOIN roles r ON r.id = u.role_id AND r.name = 'customer'
        LEFT JOIN bidder_profiles bp ON bp.customer_id = u.id
        LEFT JOIN cust_bids cb ON cb.customer_id = u.id
        LEFT JOIN cust_wins cw ON cw.customer_id = u.id
        WHERE COALESCE(cb.bids_placed, 0) > 0 OR COALESCE(cw.won_lots, 0) > 0
        ORDER BY COALESCE(cw.total_won_value, 0) DESC, COALESCE(cb.total_bid_value, 0) DESC
        LIMIT 8
        "#,
    )
    .bind(since)
    .fetch_all(&state.db)
    .await?;

    let category_rows = sqlx::query_as::<_, DemandBreakdownDbRow>(
        r#"
        WITH item_bids AS (
            SELECT
                bi.auction_item_id,
                COUNT(bi.id)::BIGINT AS bid_count,
                MAX(bi.amount) AS max_amount
            FROM bid_items bi
            WHERE bi.status IN ('submitted', 'revised', 'locked')
              AND ($1::TIMESTAMPTZ IS NULL OR bi.submitted_at >= $1)
            GROUP BY bi.auction_item_id
        )
        SELECT
            COALESCE(NULLIF(TRIM(ai.category), ''), 'Uncategorized') AS label,
            COUNT(ai.id)::BIGINT AS listings_count,
            COUNT(ib.auction_item_id)::BIGINT AS covered_listings,
            COALESCE(SUM(COALESCE(ib.bid_count, 0)), 0)::BIGINT AS total_bids,
            ROUND(AVG(ib.max_amount), 2)::NUMERIC(14, 2) AS avg_unit_price,
            COALESCE(SUM(COALESCE(ib.max_amount, 0) * ai.quantity), 0)::NUMERIC(16, 2) AS gross_bid_value
        FROM auction_items ai
        JOIN auctions a ON a.id = ai.auction_id
        LEFT JOIN item_bids ib ON ib.auction_item_id = ai.id
        WHERE ($1::TIMESTAMPTZ IS NULL OR a.created_at >= $1)
        GROUP BY 1
        ORDER BY gross_bid_value DESC, listings_count DESC
        LIMIT 8
        "#,
    )
    .bind(since)
    .fetch_all(&state.db)
    .await?;

    let grade_rows = sqlx::query_as::<_, DemandBreakdownDbRow>(
        r#"
        WITH item_bids AS (
            SELECT
                bi.auction_item_id,
                COUNT(bi.id)::BIGINT AS bid_count,
                MAX(bi.amount) AS max_amount
            FROM bid_items bi
            WHERE bi.status IN ('submitted', 'revised', 'locked')
              AND ($1::TIMESTAMPTZ IS NULL OR bi.submitted_at >= $1)
            GROUP BY bi.auction_item_id
        )
        SELECT
            COALESCE(NULLIF(TRIM(ai.grade), ''), 'Unspecified') AS label,
            COUNT(ai.id)::BIGINT AS listings_count,
            COUNT(ib.auction_item_id)::BIGINT AS covered_listings,
            COALESCE(SUM(COALESCE(ib.bid_count, 0)), 0)::BIGINT AS total_bids,
            ROUND(AVG(ib.max_amount), 2)::NUMERIC(14, 2) AS avg_unit_price,
            COALESCE(SUM(COALESCE(ib.max_amount, 0) * ai.quantity), 0)::NUMERIC(16, 2) AS gross_bid_value
        FROM auction_items ai
        JOIN auctions a ON a.id = ai.auction_id
        LEFT JOIN item_bids ib ON ib.auction_item_id = ai.id
        WHERE ($1::TIMESTAMPTZ IS NULL OR a.created_at >= $1)
        GROUP BY 1
        ORDER BY gross_bid_value DESC, listings_count DESC
        LIMIT 8
        "#,
    )
    .bind(since)
    .fetch_all(&state.db)
    .await?;

    let margin_pct = format_pct(
        kpi_row.total_realized_margin.to_f64().unwrap_or(0.0),
        kpi_row.total_won_customer_value.to_f64().unwrap_or(0.0),
    );
    let coverage_pct = format_pct(
        kpi_row.listings_with_bids as f64,
        kpi_row.published_listings as f64,
    );
    let avg_bids_per_lot = if kpi_row.listings_with_bids > 0 {
        format!(
            "{:.1}",
            kpi_row.total_active_bids as f64 / kpi_row.listings_with_bids as f64
        )
    } else {
        "0.0".to_string()
    };

    Ok(AdminDashboardAnalyticsResponse {
        kpis: AnalyticsOverviewKpis {
            range: range_label.to_string(),
            total_gross_bid_value: format_money(kpi_row.total_gross_bid_value),
            total_won_customer_value: format_money(kpi_row.total_won_customer_value),
            total_verizon_award_cost: format_money(kpi_row.total_verizon_award_cost),
            total_realized_margin: format_money(kpi_row.total_realized_margin),
            margin_percent: margin_pct,
            published_listings: kpi_row.published_listings,
            listings_with_bids: kpi_row.listings_with_bids,
            bid_coverage_percent: coverage_pct,
            total_active_bids: kpi_row.total_active_bids,
            avg_bids_per_covered_listing: avg_bids_per_lot,
            participating_customers: kpi_row.participating_customers,
            won_lots_count: kpi_row.won_lots_count,
            price_warnings_caught: kpi_row.price_warnings_caught,
            price_warnings_acknowledged: kpi_row.price_warnings_acknowledged,
            learned_price_profiles: kpi_row.learned_price_profiles,
        },
        daily_activity: daily_rows
            .into_iter()
            .map(|r| DailyBidActivityPoint {
                date: r.day.format("%Y-%m-%d").to_string(),
                bid_count: r.bid_count,
                unique_bidders: r.unique_bidders,
                total_bid_value: format_money(r.total_bid_value),
                total_bid_value_num: r.total_bid_value.to_f64().unwrap_or(0.0),
            })
            .collect(),
        auction_performance: auction_rows
            .into_iter()
            .map(|r| AuctionPerformanceRowDto {
                auction_id: r.auction_id,
                title: r.title,
                status: r.status,
                total_listings: r.total_listings,
                covered_listings: r.covered_listings,
                coverage_percent: format_pct(r.covered_listings as f64, r.total_listings as f64),
                active_bidders: r.active_bidders,
                gross_highest_bid_value: format_money(r.gross_highest_bid_value),
                won_customer_value: format_money(r.won_customer_value),
                realized_margin: format_money(r.realized_margin),
                created_at: r.created_at,
            })
            .collect(),
        top_customers: customer_rows
            .into_iter()
            .map(|r| TopCustomerPerformanceDto {
                customer_id: r.customer_id,
                username: r.username,
                full_name: r.full_name,
                company_name: r.company_name,
                bids_placed: r.bids_placed,
                won_lots: r.won_lots,
                win_rate_percent: format_pct(r.won_lots as f64, r.bids_placed as f64),
                total_bid_value: format_money(r.total_bid_value),
                total_won_value: format_money(r.total_won_value),
            })
            .collect(),
        category_breakdown: category_rows
            .into_iter()
            .map(|r| InventoryDemandBreakdownDto {
                label: r.label,
                listings_count: r.listings_count,
                covered_listings: r.covered_listings,
                coverage_percent: format_pct(r.covered_listings as f64, r.listings_count as f64),
                total_bids: r.total_bids,
                avg_unit_price: r.avg_unit_price.map(format_money),
                gross_bid_value: format_money(r.gross_bid_value),
            })
            .collect(),
        grade_breakdown: grade_rows
            .into_iter()
            .map(|r| InventoryDemandBreakdownDto {
                label: r.label,
                listings_count: r.listings_count,
                covered_listings: r.covered_listings,
                coverage_percent: format_pct(r.covered_listings as f64, r.listings_count as f64),
                total_bids: r.total_bids,
                avg_unit_price: r.avg_unit_price.map(format_money),
                gross_bid_value: format_money(r.gross_bid_value),
            })
            .collect(),
    })
}
