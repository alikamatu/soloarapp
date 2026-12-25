use std::collections::{BTreeMap, HashSet};
use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, Postgres, QueryBuilder};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::api::AppState;
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::modules::auth::{AuthenticatedUser, ClientContext};
use crate::modules::bidding::service::{format_money, original_filename_stem};
use crate::modules::exports::generator::{
    generate_csv_bytes, generate_xlsx_workbook, ExportSheetPayload,
};
use crate::modules::exports::model::ExportFileFormat;
use crate::modules::imports::dto::DownloadFilePayload;
use crate::modules::imports::parser::json_value_to_cell_map;
use crate::shared::{AppError, AppResult, PaginationMeta, PaginationParams};

/// Customer-facing private bid outcome state (never reveals competing bids or internal spreads).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CustomerBidOutcome {
    Won,
    NotAwarded,
    Pending,
    Active,
    Withdrawn,
}

impl CustomerBidOutcome {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Won => "won",
            Self::NotAwarded => "not_awarded",
            Self::Pending => "pending",
            Self::Active => "active",
            Self::Withdrawn => "withdrawn",
        }
    }

    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Won => "Won",
            Self::NotAwarded => "Not Awarded",
            Self::Pending => "Pending Results",
            Self::Active => "Active Bid",
            Self::Withdrawn => "Withdrawn",
        }
    }
}

/// Query parameters for `GET /api/v1/results/my-history`.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct CustomerHistoryQuery {
    pub auction_id: Option<Uuid>,
    /// `all`, `won`, `not_awarded`, `pending`, `active`, `withdrawn`.
    pub outcome: Option<String>,
    pub search: Option<String>,
    pub page: Option<u64>,
    pub per_page: Option<u64>,
}

/// Query parameters for `GET /api/v1/results/my-history/download`.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct DownloadCustomerHistoryQuery {
    pub auction_id: Option<Uuid>,
    pub outcome: Option<String>,
    /// `xlsx` (default) or `csv`.
    pub format: Option<String>,
}

/// Aggregate personal participation KPIs for the authenticated customer.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CustomerHistorySummaryDto {
    pub auctions_participated: i64,
    pub total_bids: i64,
    pub won_count: i64,
    pub not_awarded_count: i64,
    pub pending_count: i64,
    pub active_count: i64,
    pub withdrawn_count: i64,
    pub win_rate_percent: String,
    pub total_won_value: String,
    pub total_active_bid_value: String,
}

/// Per-auction participation & win summary row for `/customer/history`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CustomerAuctionHistoryDto {
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_status: String,
    pub closes_at: Option<DateTime<Utc>>,
    pub sheets_bid: i64,
    pub total_bids: i64,
    pub won_count: i64,
    pub not_awarded_count: i64,
    pub pending_count: i64,
    pub total_bid_value: String,
    pub total_won_value: String,
    pub last_submitted_at: DateTime<Utc>,
    pub last_result_date: Option<DateTime<Utc>>,
}

/// Single itemized bid & outcome record for `/customer/history`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CustomerHistoryItemDto {
    pub bid_item_id: Uuid,
    pub auction_id: Uuid,
    pub auction_title: String,
    pub auction_status: String,
    pub import_id: Option<Uuid>,
    pub original_filename: Option<String>,
    pub auction_item_id: Uuid,
    pub source_item_id: String,
    pub category: Option<String>,
    pub grade: Option<String>,
    pub description: Option<String>,
    pub sku: Option<String>,
    pub quantity: i32,
    pub your_unit_offer: String,
    pub your_extended_offer: String,
    /// Awarded unit price (populated strictly when `outcome == "won"`; restored customer price only).
    pub awarded_unit_price: Option<String>,
    pub awarded_extended_total: Option<String>,
    pub outcome: CustomerBidOutcome,
    pub revision_count: i64,
    pub submitted_at: DateTime<Utc>,
    pub result_date: Option<DateTime<Utc>>,
}

/// Complete customer history response (`GET /api/v1/results/my-history`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CustomerHistoryResponse {
    pub summary: CustomerHistorySummaryDto,
    pub auction_summaries: Vec<CustomerAuctionHistoryDto>,
    pub items: Vec<CustomerHistoryItemDto>,
    pub pagination: PaginationMeta,
}

#[derive(Debug, FromRow)]
struct CustomerHistoryItemRow {
    bid_item_id: Uuid,
    auction_id: Uuid,
    auction_title: String,
    auction_status: String,
    import_id: Option<Uuid>,
    original_filename: Option<String>,
    auction_item_id: Uuid,
    source_item_id: String,
    category: Option<String>,
    grade: Option<String>,
    description: Option<String>,
    raw_row_data: serde_json::Value,
    quantity: i32,
    your_unit_offer: Decimal,
    bid_status: String,
    awarded_unit_price: Option<Decimal>,
    derived_outcome: String,
    revision_count: i64,
    submitted_at: DateTime<Utc>,
    result_date: Option<DateTime<Utc>>,
}

#[derive(Debug, FromRow)]
struct CustomerSummaryDbRow {
    auctions_participated: i64,
    total_bids: i64,
    won_count: i64,
    not_awarded_count: i64,
    pending_count: i64,
    active_count: i64,
    withdrawn_count: i64,
    total_won_value: Decimal,
    total_active_bid_value: Decimal,
}

#[derive(Debug, FromRow)]
struct CustomerAuctionSummaryDbRow {
    auction_id: Uuid,
    auction_title: String,
    auction_status: String,
    closes_at: Option<DateTime<Utc>>,
    sheets_bid: i64,
    total_bids: i64,
    won_count: i64,
    not_awarded_count: i64,
    pending_count: i64,
    total_bid_value: Decimal,
    total_won_value: Decimal,
    last_submitted_at: DateTime<Utc>,
    last_result_date: Option<DateTime<Utc>>,
}

/// Shared CTE deriving each customer's private outcome per bid item cleanly and accurately.
const CUSTOMER_HISTORY_CTE: &str = r#"
WITH sale_has_results AS (
    SELECT
        sold.import_id,
        TRUE AS has_posted_results,
        MAX(res.result_date) AS latest_result_date
    FROM auction_results res
    JOIN auction_items sold ON sold.id = res.auction_item_id
    WHERE res.is_current = TRUE
    GROUP BY sold.import_id
),
customer_bids AS (
    SELECT
        bi.id AS bid_item_id,
        bi.auction_id,
        a.title AS auction_title,
        a.status AS auction_status,
        a.closes_at,
        COALESCE(bi.import_id, ai.import_id) AS import_id,
        orig.original_filename,
        bi.auction_item_id,
        ai.source_item_id,
        ai.category,
        ai.grade,
        ai.description,
        ai.raw_row_data,
        CASE
            WHEN ar.outcome_status = 'won' AND ar.winning_customer_id = bi.customer_id
                THEN COALESCE(ar.awarded_quantity, ai.quantity)
            ELSE ai.quantity
        END AS quantity,
        bi.amount AS your_unit_offer,
        bi.status AS bid_status,
        CASE
            WHEN ar.id IS NOT NULL AND ar.outcome_status = 'won' AND ar.winning_customer_id = bi.customer_id
                THEN COALESCE(ar.final_price, ar.winning_bid_amount, bi.amount)
            ELSE NULL
        END AS awarded_unit_price,
        CASE
            WHEN bi.status = 'withdrawn' THEN 'withdrawn'
            WHEN ar.id IS NOT NULL AND ar.outcome_status = 'won' AND ar.winning_customer_id = bi.customer_id THEN 'won'
            WHEN ar.outcome_status = 'pending' THEN 'pending'
            WHEN ar.id IS NOT NULL AND ar.outcome_status IN ('won', 'lost', 'unsold', 'cancelled') THEN 'not_awarded'
            WHEN COALESCE(ahr.has_posted_results, FALSE) AND a.status IN ('closed', 'archived') THEN 'not_awarded'
            WHEN a.status IN ('closed', 'archived') THEN 'pending'
            ELSE 'active'
        END AS derived_outcome,
        (
            SELECT COUNT(*)::BIGINT
            FROM bid_revisions br
            WHERE br.bid_item_id = bi.id
        ) AS revision_count,
        bi.submitted_at,
        COALESCE(ar.result_date, ahr.latest_result_date) AS result_date
    FROM bid_items bi
    JOIN auction_items ai ON ai.id = bi.auction_item_id
    JOIN auctions a ON a.id = bi.auction_id
    LEFT JOIN imports imp ON imp.id = COALESCE(bi.import_id, ai.import_id)
    LEFT JOIN original_files orig ON orig.id = imp.original_file_id
    LEFT JOIN auction_results ar
        ON ar.auction_item_id = bi.auction_item_id
       AND ar.is_current = TRUE
    LEFT JOIN sale_has_results ahr ON ahr.import_id = ai.import_id
    WHERE bi.customer_id = "#;

fn parse_outcome_enum(raw: &str) -> CustomerBidOutcome {
    match raw {
        "won" => CustomerBidOutcome::Won,
        "not_awarded" => CustomerBidOutcome::NotAwarded,
        "pending" => CustomerBidOutcome::Pending,
        "withdrawn" => CustomerBidOutcome::Withdrawn,
        _ => CustomerBidOutcome::Active,
    }
}

fn push_history_filters(
    qb: &mut QueryBuilder<'_, Postgres>,
    auction_id: Option<Uuid>,
    outcome: Option<&str>,
    search: Option<&str>,
) {
    qb.push(" WHERE TRUE");

    if let Some(aid) = auction_id {
        qb.push(" AND auction_id = ");
        qb.push_bind(aid);
    }

    if let Some(out) = outcome
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
    {
        qb.push(" AND derived_outcome = ");
        qb.push_bind(out.to_ascii_lowercase());
    }

    if let Some(term) = search.map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{term}%");
        qb.push(" AND (");
        qb.push("source_item_id ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR auction_title ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(original_filename, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(category, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(grade, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR COALESCE(description, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" OR raw_row_data::text ILIKE ");
        qb.push_bind(pattern);
        qb.push(")");
    }
}

fn row_to_history_item(row: CustomerHistoryItemRow) -> CustomerHistoryItemDto {
    let outcome = parse_outcome_enum(&row.derived_outcome);
    let qty = Decimal::from(row.quantity);
    let your_ext = (row.your_unit_offer * qty).round_dp(2);
    let awarded_unit = if outcome == CustomerBidOutcome::Won {
        row.awarded_unit_price
    } else {
        None
    };
    let awarded_ext = awarded_unit.map(|p| (p * qty).round_dp(2));
    let sku = crate::modules::pricing::model::extract_sku_from_raw_row(&row.raw_row_data);
    let _ = row.bid_status;

    CustomerHistoryItemDto {
        bid_item_id: row.bid_item_id,
        auction_id: row.auction_id,
        auction_title: row.auction_title,
        auction_status: row.auction_status,
        import_id: row.import_id,
        original_filename: row.original_filename,
        auction_item_id: row.auction_item_id,
        source_item_id: row.source_item_id,
        category: row.category,
        grade: row.grade,
        description: row.description,
        sku,
        quantity: row.quantity,
        your_unit_offer: format_money(row.your_unit_offer),
        your_extended_offer: format_money(your_ext),
        awarded_unit_price: awarded_unit.map(format_money),
        awarded_extended_total: awarded_ext.map(format_money),
        outcome,
        revision_count: row.revision_count,
        submitted_at: row.submitted_at,
        result_date: row.result_date,
    }
}

/// Complete customer participation & bid outcome history (`GET /api/v1/results/my-history`).
pub async fn get_customer_history(
    state: &AppState,
    customer: &AuthenticatedUser,
    query: CustomerHistoryQuery,
) -> AppResult<CustomerHistoryResponse> {
    // 1. Personal overall KPI summary
    let mut summary_qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(CUSTOMER_HISTORY_CTE);
    summary_qb.push_bind(customer.user_id);
    summary_qb.push(
        r#"
        )
        SELECT
            COUNT(DISTINCT auction_id)::BIGINT AS auctions_participated,
            COUNT(*)::BIGINT AS total_bids,
            COUNT(*) FILTER (WHERE derived_outcome = 'won')::BIGINT AS won_count,
            COUNT(*) FILTER (WHERE derived_outcome = 'not_awarded')::BIGINT AS not_awarded_count,
            COUNT(*) FILTER (WHERE derived_outcome = 'pending')::BIGINT AS pending_count,
            COUNT(*) FILTER (WHERE derived_outcome = 'active')::BIGINT AS active_count,
            COUNT(*) FILTER (WHERE derived_outcome = 'withdrawn')::BIGINT AS withdrawn_count,
            COALESCE(SUM(CASE WHEN derived_outcome = 'won' THEN awarded_unit_price * quantity ELSE 0 END), 0)::NUMERIC(16, 2) AS total_won_value,
            COALESCE(SUM(CASE WHEN derived_outcome IN ('active', 'pending') THEN your_unit_offer * quantity ELSE 0 END), 0)::NUMERIC(16, 2) AS total_active_bid_value
        FROM customer_bids
        "#,
    );
    let summary_row: CustomerSummaryDbRow =
        summary_qb.build_query_as().fetch_one(&state.db).await?;

    // 2. Per-auction participation cards
    let mut auctions_qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(CUSTOMER_HISTORY_CTE);
    auctions_qb.push_bind(customer.user_id);
    auctions_qb.push(
        r#"
        )
        SELECT
            auction_id,
            auction_title,
            auction_status,
            closes_at,
            COUNT(DISTINCT import_id)::BIGINT AS sheets_bid,
            COUNT(*) FILTER (WHERE derived_outcome <> 'withdrawn')::BIGINT AS total_bids,
            COUNT(*) FILTER (WHERE derived_outcome = 'won')::BIGINT AS won_count,
            COUNT(*) FILTER (WHERE derived_outcome = 'not_awarded')::BIGINT AS not_awarded_count,
            COUNT(*) FILTER (WHERE derived_outcome = 'pending')::BIGINT AS pending_count,
            COALESCE(SUM(CASE WHEN derived_outcome <> 'withdrawn' THEN your_unit_offer * quantity ELSE 0 END), 0)::NUMERIC(16, 2) AS total_bid_value,
            COALESCE(SUM(CASE WHEN derived_outcome = 'won' THEN awarded_unit_price * quantity ELSE 0 END), 0)::NUMERIC(16, 2) AS total_won_value,
            MAX(submitted_at) AS last_submitted_at,
            MAX(result_date) AS last_result_date
        FROM customer_bids
        GROUP BY auction_id, auction_title, auction_status, closes_at
        ORDER BY MAX(submitted_at) DESC
        "#,
    );
    let auction_rows: Vec<CustomerAuctionSummaryDbRow> =
        auctions_qb.build_query_as().fetch_all(&state.db).await?;

    // 3. Paginated filtered items
    let pagination = PaginationParams {
        page: query.page,
        per_page: query.per_page.or(Some(50)),
    };

    let mut count_qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(CUSTOMER_HISTORY_CTE);
    count_qb.push_bind(customer.user_id);
    count_qb.push(") SELECT COUNT(*)::BIGINT FROM customer_bids");
    push_history_filters(
        &mut count_qb,
        query.auction_id,
        query.outcome.as_deref(),
        query.search.as_deref(),
    );
    let total: i64 = count_qb.build_query_scalar().fetch_one(&state.db).await?;

    let mut list_qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(CUSTOMER_HISTORY_CTE);
    list_qb.push_bind(customer.user_id);
    list_qb.push(
        r#"
        )
        SELECT
            bid_item_id,
            auction_id,
            auction_title,
            auction_status,
            import_id,
            original_filename,
            auction_item_id,
            source_item_id,
            category,
            grade,
            description,
            raw_row_data,
            quantity,
            your_unit_offer,
            bid_status,
            awarded_unit_price,
            derived_outcome,
            revision_count,
            submitted_at,
            result_date
        FROM customer_bids
        "#,
    );
    push_history_filters(
        &mut list_qb,
        query.auction_id,
        query.outcome.as_deref(),
        query.search.as_deref(),
    );
    list_qb.push(" ORDER BY submitted_at DESC, source_item_id ASC LIMIT ");
    list_qb.push_bind(pagination.limit());
    list_qb.push(" OFFSET ");
    list_qb.push_bind(pagination.offset());

    let item_rows: Vec<CustomerHistoryItemRow> =
        list_qb.build_query_as().fetch_all(&state.db).await?;

    let resolved_total = summary_row.won_count + summary_row.not_awarded_count;
    let win_rate_percent = if resolved_total > 0 {
        format!(
            "{:.1}",
            (summary_row.won_count as f64 / resolved_total as f64) * 100.0
        )
    } else {
        "0.0".to_string()
    };

    Ok(CustomerHistoryResponse {
        summary: CustomerHistorySummaryDto {
            auctions_participated: summary_row.auctions_participated,
            total_bids: summary_row.total_bids,
            won_count: summary_row.won_count,
            not_awarded_count: summary_row.not_awarded_count,
            pending_count: summary_row.pending_count,
            active_count: summary_row.active_count,
            withdrawn_count: summary_row.withdrawn_count,
            win_rate_percent,
            total_won_value: format_money(summary_row.total_won_value),
            total_active_bid_value: format_money(summary_row.total_active_bid_value),
        },
        auction_summaries: auction_rows
            .into_iter()
            .map(|r| CustomerAuctionHistoryDto {
                auction_id: r.auction_id,
                auction_title: r.auction_title,
                auction_status: r.auction_status,
                closes_at: r.closes_at,
                sheets_bid: r.sheets_bid,
                total_bids: r.total_bids,
                won_count: r.won_count,
                not_awarded_count: r.not_awarded_count,
                pending_count: r.pending_count,
                total_bid_value: format_money(r.total_bid_value),
                total_won_value: format_money(r.total_won_value),
                last_submitted_at: r.last_submitted_at,
                last_result_date: r.last_result_date,
            })
            .collect(),
        items: item_rows.into_iter().map(row_to_history_item).collect(),
        pagination: PaginationMeta::new(
            pagination.page(),
            pagination.per_page(),
            u64::try_from(total.max(0)).unwrap_or(0),
        ),
    })
}

/// Download a clean customer-only Excel or CSV history/won-lots report (strictly no internal margin data).
pub async fn download_customer_history(
    state: &AppState,
    ctx: &ClientContext,
    customer: &AuthenticatedUser,
    query: DownloadCustomerHistoryQuery,
) -> AppResult<DownloadFilePayload> {
    let format = query
        .format
        .as_deref()
        .and_then(|s| ExportFileFormat::from_str(s).ok())
        .unwrap_or(ExportFileFormat::Xlsx);

    let mut list_qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(CUSTOMER_HISTORY_CTE);
    list_qb.push_bind(customer.user_id);
    list_qb.push(
        r#"
        )
        SELECT
            bid_item_id,
            auction_id,
            auction_title,
            auction_status,
            import_id,
            original_filename,
            auction_item_id,
            source_item_id,
            category,
            grade,
            description,
            raw_row_data,
            quantity,
            your_unit_offer,
            bid_status,
            awarded_unit_price,
            derived_outcome,
            revision_count,
            submitted_at,
            result_date
        FROM customer_bids
        "#,
    );
    push_history_filters(&mut list_qb, query.auction_id, query.outcome.as_deref(), None);
    list_qb.push(" ORDER BY submitted_at DESC, source_item_id ASC LIMIT 25000");

    let rows: Vec<CustomerHistoryItemRow> =
        list_qb.build_query_as().fetch_all(&state.db).await?;

    let headers = vec![
        "Auction".to_string(),
        "Source File".to_string(),
        "Listing Id".to_string(),
        "OEM".to_string(),
        "SKU".to_string(),
        "Description".to_string(),
        "Disposition".to_string(),
        "Quantity".to_string(),
        "Your Unit Offer".to_string(),
        "Your Extended Offer".to_string(),
        "Outcome".to_string(),
        "Awarded Unit Price".to_string(),
        "Awarded Extended Total".to_string(),
        "Submitted At (UTC)".to_string(),
        "Result Date (UTC)".to_string(),
    ];

    let mut out_rows = Vec::with_capacity(rows.len());
    for row in rows {
        let raw = json_value_to_cell_map(&row.raw_row_data);
        let outcome = parse_outcome_enum(&row.derived_outcome);
        let qty = Decimal::from(row.quantity);
        let your_ext = (row.your_unit_offer * qty).round_dp(2);
        let awarded = if outcome == CustomerBidOutcome::Won {
            row.awarded_unit_price
        } else {
            None
        };
        let awarded_ext = awarded.map(|p| (p * qty).round_dp(2));

        let mut cells = BTreeMap::new();
        cells.insert("Auction".to_string(), row.auction_title);
        cells.insert(
            "Source File".to_string(),
            row.original_filename
                .as_deref()
                .map(original_filename_stem)
                .unwrap_or_default(),
        );
        cells.insert("Listing Id".to_string(), row.source_item_id);
        cells.insert(
            "OEM".to_string(),
            raw.get("OEM").cloned().or(row.category).unwrap_or_default(),
        );
        cells.insert(
            "SKU".to_string(),
            crate::modules::pricing::model::extract_sku_from_raw_row(&row.raw_row_data)
                .unwrap_or_default(),
        );
        cells.insert(
            "Description".to_string(),
            raw.get("Description")
                .cloned()
                .or(row.description)
                .unwrap_or_default(),
        );
        cells.insert(
            "Disposition".to_string(),
            raw.get("Disposition")
                .cloned()
                .or(row.grade)
                .unwrap_or_default(),
        );
        cells.insert("Quantity".to_string(), row.quantity.to_string());
        cells.insert(
            "Your Unit Offer".to_string(),
            format_money(row.your_unit_offer),
        );
        cells.insert("Your Extended Offer".to_string(), format_money(your_ext));
        cells.insert("Outcome".to_string(), outcome.display_label().to_string());
        cells.insert(
            "Awarded Unit Price".to_string(),
            awarded.map(format_money).unwrap_or_default(),
        );
        cells.insert(
            "Awarded Extended Total".to_string(),
            awarded_ext.map(format_money).unwrap_or_default(),
        );
        cells.insert(
            "Submitted At (UTC)".to_string(),
            row.submitted_at.to_rfc3339(),
        );
        cells.insert(
            "Result Date (UTC)".to_string(),
            row.result_date
                .map(|d| d.to_rfc3339())
                .unwrap_or_default(),
        );
        out_rows.push(cells);
    }

    let row_count = out_rows.len();
    let suffix = match query.outcome.as_deref() {
        Some("won") => "won_lots",
        _ => "auction_history",
    };
    let date_tag = Utc::now().format("%Y%m%d").to_string();
    let filename = format!("my_{suffix}_{date_tag}.{}", format.as_str());

    let sheet = ExportSheetPayload {
        sheet_name: "Auction History".to_string(),
        headers: headers.clone(),
        rows: out_rows.clone(),
        money_columns: HashSet::from([
            "Your Unit Offer".to_string(),
            "Your Extended Offer".to_string(),
            "Awarded Unit Price".to_string(),
            "Awarded Extended Total".to_string(),
        ]),
        integer_columns: HashSet::from(["Quantity".to_string()]),
    };

    let bytes = tokio::task::spawn_blocking(move || match format {
        ExportFileFormat::Xlsx => generate_xlsx_workbook(&[sheet]),
        ExportFileFormat::Csv => generate_csv_bytes(&headers, &out_rows),
    })
    .await
    .map_err(|err| AppError::internal(format!("customer history export task panicked: {err}")))??;

    let _ = audit_service::record(
        &state.db,
        AuditEvent::new(actions::RESULTS_CUSTOMER_HISTORY_EXPORTED, "auction_results")
            .actor(Some(customer.user_id))
            .entity_id(query.auction_id)
            .request_context(
                ctx.ip_address.clone(),
                ctx.user_agent.clone(),
                Some(ctx.request_id.clone()),
            )
            .metadata(json!({
                "filename": filename,
                "format": format.as_str(),
                "outcome_filter": query.outcome,
                "row_count": row_count,
            })),
    )
    .await;

    Ok(DownloadFilePayload {
        filename,
        content_type: format.content_type().to_string(),
        bytes,
    })
}
