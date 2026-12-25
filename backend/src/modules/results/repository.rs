use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;

use crate::config::database::{DbPool, DbTransaction};
use crate::shared::{AppResult, PaginationParams};

use super::dto::ListResultsQuery;
use super::model::{
    AuctionResultRecordRow, CustomerWinnerSummaryRow, EditableResultRow, InvoiceLineRow,
};

fn escape_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            other => out.push(other),
        }
    }
    out
}

/// Persist Verizon's returned Won-Bids source file in `original_files` (`file_purpose = 'results_import'`).
#[allow(clippy::too_many_arguments)]
pub async fn insert_results_original_file_in_tx(
    tx: &mut DbTransaction<'_>,
    original_filename: &str,
    content_type: &str,
    byte_size: i64,
    sha256_checksum: &str,
    storage_key: &str,
    uploaded_by: Uuid,
) -> AppResult<Uuid> {
    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO original_files (
            auction_batch_id,
            file_purpose,
            original_filename,
            content_type,
            byte_size,
            sha256_checksum,
            storage_key,
            uploaded_by
        )
        VALUES (NULL, 'results_import', $1, $2, $3, $4, $5, $6)
        RETURNING id
        "#,
    )
    .bind(original_filename)
    .bind(content_type)
    .bind(byte_size)
    .bind(sha256_checksum)
    .bind(storage_key)
    .bind(uploaded_by)
    .fetch_one(&mut **tx)
    .await?;
    Ok(id)
}

/// Fetch `(auction_item_id, auction_batch_id, import_id)` for every listing in an auction.
pub async fn fetch_item_batch_map(
    pool: &DbPool,
    auction_id: Uuid,
) -> AppResult<Vec<(Uuid, Uuid, Option<Uuid>)>> {
    let rows = sqlx::query_as::<_, (Uuid, Uuid, Option<Uuid>)>(
        r#"
        SELECT id, auction_batch_id, import_id
        FROM auction_items
        WHERE auction_id = $1
        "#,
    )
    .bind(auction_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Listings that already have a current result.
pub async fn items_with_results_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
) -> AppResult<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT auction_item_id FROM auction_results WHERE auction_id = $1 AND is_current = TRUE",
    )
    .bind(auction_id)
    .fetch_all(&mut **tx)
    .await?)
}

/// Current result by id, locked for editing.
pub async fn find_result_for_update(
    tx: &mut DbTransaction<'_>,
    result_id: Uuid,
) -> AppResult<Option<EditableResultRow>> {
    Ok(sqlx::query_as(
        r#"
        SELECT
            ar.auction_id,
            ar.auction_batch_id,
            ar.auction_item_id,
            ar.winning_customer_id,
            ar.winning_bid_item_id,
            ar.winning_bid_amount,
            ar.verizon_award_price,
            ar.applied_deduction,
            ar.final_price,
            ar.awarded_quantity,
            ar.source_file_id
        FROM auction_results ar
        WHERE ar.id = $1 AND ar.is_current = TRUE
        FOR UPDATE
        "#,
    )
    .bind(result_id)
    .fetch_optional(&mut **tx)
    .await?)
}

/// Won lots with everything an Award Invoice prints, ordered by sale, bidder, and sheet position.
pub async fn list_invoice_lines(
    pool: &DbPool,
    auction_id: Option<Uuid>,
    import_id: Option<Uuid>,
    customer_id: Option<Uuid>,
) -> AppResult<Vec<InvoiceLineRow>> {
    Ok(sqlx::query_as(
        r#"
        SELECT
            imp.id AS import_id,
            orig.original_filename,
            sd.sale_code,
            sd.lot_number,
            sd.award_date,
            (ar.result_date AT TIME ZONE a.timezone)::DATE AS result_date,
            u.id AS customer_id,
            COALESCE(NULLIF(bp.short_name, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS bidder,
            COALESCE(NULLIF(bp.bill_to_name, ''), NULLIF(u.company_name, ''), NULLIF(bp.short_name, ''), u.full_name) AS bill_to_name,
            ai.source_item_id,
            ai.category,
            ai.grade,
            ai.description,
            COALESCE(ar.awarded_quantity, ai.quantity) AS quantity,
            COALESCE(ar.final_price, ar.winning_bid_amount, 0) AS unit_price,
            ai.raw_row_data
        FROM auction_results ar
        JOIN auctions a ON a.id = ar.auction_id
        JOIN auction_items ai ON ai.id = ar.auction_item_id
        JOIN imports imp ON imp.id = ai.import_id
        JOIN original_files orig ON orig.id = imp.original_file_id
        JOIN users u ON u.id = ar.winning_customer_id
        LEFT JOIN bidder_profiles bp ON bp.customer_id = u.id
        LEFT JOIN sale_details sd ON sd.import_id = imp.id
        WHERE ar.is_current = TRUE
          AND ar.outcome_status = 'won'
          AND ($1::UUID IS NULL OR ar.auction_id = $1)
          AND ($2::UUID IS NULL OR imp.id = $2)
          AND ($3::UUID IS NULL OR u.id = $3)
        ORDER BY (ar.result_date AT TIME ZONE a.timezone)::DATE DESC, orig.original_filename, imp.id, LOWER(u.username), u.id, ai.source_row_number
        "#,
    )
    .bind(auction_id)
    .bind(import_id)
    .bind(customer_id)
    .fetch_all(pool)
    .await?)
}

/// Record an append-only current `auction_results` row for a matched won listing.
#[allow(clippy::too_many_arguments)]
pub async fn record_result_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    auction_batch_id: Uuid,
    auction_item_id: Uuid,
    winning_customer_id: Option<Uuid>,
    winning_bid_item_id: Option<Uuid>,
    winning_bid_amount: Option<Decimal>,
    verizon_award_price: Option<Decimal>,
    applied_deduction: Decimal,
    final_price: Option<Decimal>,
    awarded_quantity: Option<i32>,
    outcome_status: &str,
    result_date: DateTime<Utc>,
    source_file_id: Option<Uuid>,
    recorded_by: Uuid,
) -> AppResult<Uuid> {
    let previous_id: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id
        FROM auction_results
        WHERE auction_item_id = $1
          AND is_current = TRUE
        FOR UPDATE
        "#,
    )
    .bind(auction_item_id)
    .fetch_optional(&mut **tx)
    .await?;

    if let Some(prev_id) = previous_id {
        sqlx::query(
            r#"
            UPDATE auction_results
            SET is_current = FALSE
            WHERE id = $1
            "#,
        )
        .bind(prev_id)
        .execute(&mut **tx)
        .await?;
    }

    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO auction_results (
            auction_id,
            auction_batch_id,
            auction_item_id,
            winning_customer_id,
            winning_bid_item_id,
            winning_bid_amount,
            verizon_award_price,
            applied_deduction,
            final_price,
            currency,
            outcome_status,
            result_date,
            source_file_id,
            recorded_by,
            supersedes_result_id,
            awarded_quantity,
            is_current
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'USD', $10, $11, $12, $13, $14, $15, TRUE)
        RETURNING id
        "#,
    )
    .bind(auction_id)
    .bind(auction_batch_id)
    .bind(auction_item_id)
    .bind(winning_customer_id)
    .bind(winning_bid_item_id)
    .bind(winning_bid_amount)
    .bind(verizon_award_price)
    .bind(applied_deduction)
    .bind(final_price)
    .bind(outcome_status)
    .bind(result_date)
    .bind(source_file_id)
    .bind(recorded_by)
    .bind(previous_id)
    .bind(awarded_quantity)
    .fetch_one(&mut **tx)
    .await?;

    Ok(id)
}

/// Paginated current auction results (customers automatically restricted to their own wins).
pub async fn list_results(
    pool: &DbPool,
    query: &ListResultsQuery,
    scoped_customer_id: Option<Uuid>,
    pagination: PaginationParams,
) -> AppResult<(Vec<AuctionResultRecordRow>, u64)> {
    let mut count_qb = QueryBuilder::<Postgres>::new(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM auction_results ar
        JOIN auction_items ai ON ai.id = ar.auction_item_id
        LEFT JOIN users u ON u.id = ar.winning_customer_id
        LEFT JOIN bidder_profiles bp ON bp.customer_id = u.id
        WHERE ar.is_current = TRUE
        "#,
    );
    push_results_filters(&mut count_qb, query, scoped_customer_id);
    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut data_qb = QueryBuilder::<Postgres>::new(
        r#"
        SELECT
            ar.id,
            ar.auction_id,
            a.title AS auction_title,
            ar.auction_batch_id,
            ar.auction_item_id,
            ai.source_item_id,
            orig.original_filename,
            ai.category,
            ai.grade,
            ai.description,
            COALESCE(ar.awarded_quantity, ai.quantity) AS quantity,
            ai.raw_row_data,
            ar.winning_customer_id,
            COALESCE(NULLIF(bp.short_name, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS winning_username,
            u.full_name AS winning_full_name,
            u.company_name AS winning_company_name,
            ar.winning_bid_item_id,
            ar.winning_bid_amount,
            ar.verizon_award_price,
            ar.applied_deduction,
            ar.final_price,
            ar.outcome_status,
            ar.result_date,
            ar.created_at
        FROM auction_results ar
        JOIN auctions a ON a.id = ar.auction_id
        JOIN auction_items ai ON ai.id = ar.auction_item_id
        LEFT JOIN imports imp ON imp.id = ai.import_id
        LEFT JOIN original_files orig ON orig.id = imp.original_file_id
        LEFT JOIN users u ON u.id = ar.winning_customer_id
        LEFT JOIN bidder_profiles bp ON bp.customer_id = u.id
        WHERE ar.is_current = TRUE
        "#,
    );
    push_results_filters(&mut data_qb, query, scoped_customer_id);
    data_qb.push(" ORDER BY ar.result_date DESC, COALESCE(u.username, '') ASC, ai.source_row_number ASC");
    data_qb.push(" LIMIT ");
    data_qb.push_bind(pagination.limit());
    data_qb.push(" OFFSET ");
    data_qb.push_bind(pagination.offset());

    let rows = data_qb
        .build_query_as::<AuctionResultRecordRow>()
        .fetch_all(pool)
        .await?;

    Ok((rows, total.max(0) as u64))
}

fn push_results_filters(
    qb: &mut QueryBuilder<'_, Postgres>,
    query: &ListResultsQuery,
    scoped_customer_id: Option<Uuid>,
) {
    if let Some(aid) = query.auction_id {
        qb.push(" AND ar.auction_id = ");
        qb.push_bind(aid);
    }
    if let Some(cid) = scoped_customer_id.or(query.customer_id) {
        qb.push(" AND ar.winning_customer_id = ");
        qb.push_bind(cid);
    }
    if scoped_customer_id.is_some() {
        // Bidders only ever see what they won, never that Verizon turned a bid down.
        qb.push(" AND ar.outcome_status = 'won'");
    }
    if let Some(status) = query.outcome_status {
        qb.push(" AND ar.outcome_status = ");
        qb.push_bind(status.as_str());
    }
    if let Some(search) = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{}%", escape_like(search));
        qb.push(" AND (ai.source_item_id ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR COALESCE(ai.description, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR COALESCE(bp.short_name, u.username, '') ILIKE ");
        qb.push_bind(pattern);
        qb.push(" ESCAPE '\\')");
    }
}

/// Grouped per-customer won summary for an auction.
pub async fn list_auction_customer_winners(
    pool: &DbPool,
    auction_id: Uuid,
) -> AppResult<Vec<CustomerWinnerSummaryRow>> {
    let rows = sqlx::query_as::<_, CustomerWinnerSummaryRow>(
        r#"
        SELECT
            ar.winning_customer_id,
            COALESCE(NULLIF(bp.short_name, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS winning_username,
            u.full_name,
            CASE WHEN bp.is_offline THEN '' ELSE u.email END AS email,
            u.company_name,
            COUNT(ar.id)::BIGINT AS won_listings,
            COALESCE(SUM(COALESCE(ar.awarded_quantity, ai.quantity)), 0)::BIGINT AS total_units,
            COALESCE(
                SUM(COALESCE(ar.final_price, ar.winning_bid_amount, 0) * COALESCE(ar.awarded_quantity, ai.quantity)),
                0
            )::NUMERIC(16, 2) AS total_won_value,
            COALESCE(
                SUM(COALESCE(ar.verizon_award_price, ar.final_price, ar.winning_bid_amount, 0) * COALESCE(ar.awarded_quantity, ai.quantity)),
                0
            )::NUMERIC(16, 2) AS verizon_cost_total,
            COALESCE(
                SUM(ar.applied_deduction * COALESCE(ar.awarded_quantity, ai.quantity)),
                0
            )::NUMERIC(16, 2) AS margin_total
        FROM auction_results ar
        JOIN auction_items ai ON ai.id = ar.auction_item_id
        JOIN users u ON u.id = ar.winning_customer_id
        LEFT JOIN bidder_profiles bp ON bp.customer_id = u.id
        WHERE ar.auction_id = $1
          AND ar.is_current = TRUE
          AND ar.outcome_status = 'won'
          AND ar.winning_customer_id IS NOT NULL
        GROUP BY ar.winning_customer_id, bp.short_name, bp.is_offline, u.username, u.full_name, u.email, u.company_name
        ORDER BY total_won_value DESC, u.username ASC
        "#,
    )
    .bind(auction_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Fetch all won results for an auction (optionally filtered to one customer) for file export.
pub async fn fetch_won_results_for_download(
    pool: &DbPool,
    auction_id: Uuid,
    customer_id: Option<Uuid>,
) -> AppResult<Vec<AuctionResultRecordRow>> {
    let mut qb = QueryBuilder::<Postgres>::new(
        r#"
        SELECT
            ar.id,
            ar.auction_id,
            a.title AS auction_title,
            ar.auction_batch_id,
            ar.auction_item_id,
            ai.source_item_id,
            orig.original_filename,
            ai.category,
            ai.grade,
            ai.description,
            COALESCE(ar.awarded_quantity, ai.quantity) AS quantity,
            ai.raw_row_data,
            ar.winning_customer_id,
            COALESCE(NULLIF(bp.short_name, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS winning_username,
            u.full_name AS winning_full_name,
            u.company_name AS winning_company_name,
            ar.winning_bid_item_id,
            ar.winning_bid_amount,
            ar.verizon_award_price,
            ar.applied_deduction,
            ar.final_price,
            ar.outcome_status,
            ar.result_date,
            ar.created_at
        FROM auction_results ar
        JOIN auctions a ON a.id = ar.auction_id
        JOIN auction_items ai ON ai.id = ar.auction_item_id
        LEFT JOIN imports imp ON imp.id = ai.import_id
        LEFT JOIN original_files orig ON orig.id = imp.original_file_id
        LEFT JOIN users u ON u.id = ar.winning_customer_id
        LEFT JOIN bidder_profiles bp ON bp.customer_id = u.id
        WHERE ar.auction_id = "#,
    );
    qb.push_bind(auction_id);
    qb.push(" AND ar.is_current = TRUE AND ar.outcome_status = 'won'");
    if let Some(cid) = customer_id {
        qb.push(" AND ar.winning_customer_id = ");
        qb.push_bind(cid);
    }
    qb.push(" ORDER BY COALESCE(u.username, '') ASC, COALESCE(orig.original_filename, '') ASC, ai.source_row_number ASC");

    let rows = qb
        .build_query_as::<AuctionResultRecordRow>()
        .fetch_all(pool)
        .await?;
    Ok(rows)
}
