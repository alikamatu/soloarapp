use rust_decimal::Decimal;
use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;

use crate::config::database::{DbPool, DbTransaction};
use crate::modules::auth::AuthenticatedUser;
use crate::shared::{AppResult, PaginationParams};

use super::dto::{AdminAggregatedBidsQuery, BidSheetRowsQuery, MyBidsQuery};
use super::model::{
    ActiveBidItemRow, AdminAggregatedBidRow, AdminAllBidDetailRow, AdminAuctionBidOverviewRow,
    AdminBidSheetSummaryRow, AuctionBidDeductionRow, AuctionBiddingContextRow, BidRevisionRow,
    BidSheetGridItemRow, BidSheetMetaRow, CompetingBidRow, CustomerBidSheetRow,
    CustomerSubmittedFileRow, IndividualCustomerSheetRow, MyBidItemHistoryRow, PendingDraftRow,
    TargetAuctionItemRow,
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

/// Find auction metadata + verify customer visibility if caller is a customer.
pub async fn find_accessible_auction(
    pool: &DbPool,
    auction_id: Uuid,
    auth: &AuthenticatedUser,
) -> AppResult<Option<AuctionBiddingContextRow>> {
    let row = if auth.is_admin() {
        sqlx::query_as::<_, AuctionBiddingContextRow>(
            r#"
            SELECT id, title, reference_code, status, access_scope, opens_at, closes_at
            FROM auctions
            WHERE id = $1
            "#,
        )
        .bind(auction_id)
        .fetch_optional(pool)
        .await?
    } else {
        sqlx::query_as::<_, AuctionBiddingContextRow>(
            r#"
            SELECT a.id, a.title, a.reference_code, a.status, a.access_scope, a.opens_at, a.closes_at
            FROM auctions a
            WHERE a.id = $1
              AND a.status IN ('published', 'closed')
              AND (
                  a.access_scope = 'all_customers'
                  OR EXISTS (
                      SELECT 1
                      FROM auction_customer_access aca
                      WHERE aca.auction_id = a.id
                        AND aca.customer_id = $2
                  )
              )
            "#,
        )
        .bind(auction_id)
        .bind(auth.user_id)
        .fetch_optional(pool)
        .await?
    };

    Ok(row)
}

pub async fn find_accessible_auction_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    auth: &AuthenticatedUser,
) -> AppResult<Option<AuctionBiddingContextRow>> {
    let row = if auth.is_admin() {
        sqlx::query_as::<_, AuctionBiddingContextRow>(
            r#"
            SELECT id, title, reference_code, status, access_scope, opens_at, closes_at
            FROM auctions
            WHERE id = $1
            "#,
        )
        .bind(auction_id)
        .fetch_optional(&mut **tx)
        .await?
    } else {
        sqlx::query_as::<_, AuctionBiddingContextRow>(
            r#"
            SELECT a.id, a.title, a.reference_code, a.status, a.access_scope, a.opens_at, a.closes_at
            FROM auctions a
            WHERE a.id = $1
              AND a.status IN ('published', 'closed')
              AND (
                  a.access_scope = 'all_customers'
                  OR EXISTS (
                      SELECT 1
                      FROM auction_customer_access aca
                      WHERE aca.auction_id = a.id
                        AND aca.customer_id = $2
                  )
              )
            "#,
        )
        .bind(auction_id)
        .bind(auth.user_id)
        .fetch_optional(&mut **tx)
        .await?
    };

    Ok(row)
}

/// Fetch sheet metadata (`imports` + `original_files`) for a single bid sheet.
pub async fn find_bid_sheet_meta(
    pool: &DbPool,
    import_id: Uuid,
) -> AppResult<Option<BidSheetMetaRow>> {
    let row = sqlx::query_as::<_, BidSheetMetaRow>(
        r#"
        SELECT
            imp.id AS import_id,
            b.auction_id,
            imp.auction_batch_id,
            orig.original_filename,
            imp.worksheet_name,
            imp.working_headers,
            imp.column_mapping,
            sd.sale_code
        FROM imports imp
        JOIN auction_batches b ON b.id = imp.auction_batch_id
        JOIN original_files orig ON orig.id = imp.original_file_id
        LEFT JOIN sale_details sd ON sd.import_id = imp.id
        WHERE imp.id = $1
          AND imp.status = 'PUBLISHED'
        "#,
    )
    .bind(import_id)
    .fetch_optional(pool)
    .await?;

    Ok(row)
}

/// List all published bid sheets in an auction along with the authenticated customer's draft & submitted stats.
pub async fn list_customer_bid_sheets(
    pool: &DbPool,
    auction_id: Uuid,
    customer_id: Uuid,
) -> AppResult<Vec<CustomerBidSheetRow>> {
    let rows = sqlx::query_as::<_, CustomerBidSheetRow>(
        r#"
        SELECT
            imp.id AS import_id,
            b.auction_id,
            imp.auction_batch_id,
            b.batch_name,
            b.status AS batch_status,
            orig.original_filename,
            imp.worksheet_name,
            imp.working_headers,
            imp.column_mapping,
            COUNT(ai.id)::BIGINT AS total_listings,
            COUNT(bi.id)::BIGINT AS submitted_count,
            COUNT(d.id)::BIGINT AS draft_count,
            COALESCE(SUM(bi.amount * ai.quantity), 0)::NUMERIC(16, 2) AS submitted_total_value,
            COALESCE(SUM(d.draft_amount * ai.quantity), 0)::NUMERIC(16, 2) AS draft_total_value,
            MAX(bi.submitted_at) AS last_submitted_at,
            MAX(d.updated_at) AS last_draft_at
        FROM imports imp
        JOIN auction_batches b ON b.id = imp.auction_batch_id
        JOIN original_files orig ON orig.id = imp.original_file_id
        JOIN auction_items ai
            ON ai.import_id = imp.id
           AND ai.auction_id = $1
           AND ai.availability_status IN ('published', 'closed')
        LEFT JOIN bid_items bi
            ON bi.auction_item_id = ai.id
           AND bi.customer_id = $2
           AND bi.status IN ('submitted', 'revised', 'locked')
        LEFT JOIN customer_bid_drafts d
            ON d.auction_item_id = ai.id
           AND d.customer_id = $2
        WHERE b.auction_id = $1
          AND imp.status = 'PUBLISHED'
          AND b.status IN ('published', 'closed')
        GROUP BY
            imp.id,
            b.auction_id,
            imp.auction_batch_id,
            b.batch_name,
            b.status,
            orig.original_filename,
            imp.worksheet_name,
            imp.working_headers,
            imp.column_mapping,
            imp.created_at
        ORDER BY orig.original_filename ASC, imp.created_at ASC
        "#,
    )
    .bind(auction_id)
    .bind(customer_id)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

fn push_customer_grid_filters(
    qb: &mut QueryBuilder<'_, Postgres>,
    auction_id: Uuid,
    import_id: Uuid,
    query: &BidSheetRowsQuery,
) {
    qb.push(" WHERE ai.auction_id = ");
    qb.push_bind(auction_id);
    qb.push(" AND ai.import_id = ");
    qb.push_bind(import_id);
    qb.push(" AND ai.availability_status IN ('published', 'closed')");

    if let Some(search) = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{}%", escape_like(search));
        qb.push(" AND (ai.source_item_id ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR COALESCE(ai.description, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR COALESCE(ai.category, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR ai.raw_row_data::TEXT ILIKE ");
        qb.push_bind(pattern);
        qb.push(" ESCAPE '\\')");
    }

    if let Some(category) = query.category.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        qb.push(" AND LOWER(COALESCE(ai.category, '')) = LOWER(");
        qb.push_bind(category.to_string());
        qb.push(")");
    }

    if let Some(grade) = query.grade.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        qb.push(" AND LOWER(COALESCE(ai.grade, '')) = LOWER(");
        qb.push_bind(grade.to_string());
        qb.push(")");
    }

    if let Some(bid_filter) = query.bid_filter.as_deref().map(str::trim) {
        match bid_filter {
            "priced" => {
                qb.push(" AND (d.draft_amount IS NOT NULL OR bi.amount IS NOT NULL)");
            }
            "unpriced" => {
                qb.push(" AND d.draft_amount IS NULL AND bi.amount IS NULL");
            }
            "drafts" => {
                qb.push(" AND d.draft_amount IS NOT NULL");
            }
            "submitted" => {
                qb.push(" AND bi.amount IS NOT NULL");
            }
            _ => {}
        }
    }
}

/// Paginated customer Excel-grid rows for a single Verizon bid sheet (strictly customer-isolated).
pub async fn list_customer_sheet_rows(
    pool: &DbPool,
    auction_id: Uuid,
    import_id: Uuid,
    customer_id: Uuid,
    query: &BidSheetRowsQuery,
    pagination: PaginationParams,
) -> AppResult<(Vec<BidSheetGridItemRow>, u64)> {
    let mut count_qb = QueryBuilder::<Postgres>::new(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM auction_items ai
        LEFT JOIN bid_items bi
            ON bi.auction_item_id = ai.id
           AND bi.customer_id = "#,
    );
    count_qb.push_bind(customer_id);
    count_qb.push(
        r#"
           AND bi.status IN ('submitted', 'revised', 'locked')
        LEFT JOIN customer_bid_drafts d
            ON d.auction_item_id = ai.id
           AND d.customer_id = "#,
    );
    count_qb.push_bind(customer_id);
    push_customer_grid_filters(&mut count_qb, auction_id, import_id, query);

    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut data_qb = QueryBuilder::<Postgres>::new(
        r#"
        SELECT
            ai.id AS auction_item_id,
            ai.auction_id,
            ai.auction_batch_id,
            ai.import_id,
            ai.source_item_id,
            ai.source_row_number,
            ai.model,
            ai.category,
            ai.grade,
            ai.condition,
            ai.description,
            ai.quantity,
            ai.availability_status,
            ai.raw_row_data,
            bi.id AS active_bid_item_id,
            bi.amount AS submitted_amount,
            bi.status AS submitted_status,
            bi.submitted_at,
            bi.submitted_username,
            d.draft_amount,
            d.updated_at AS draft_updated_at
        FROM auction_items ai
        LEFT JOIN bid_items bi
            ON bi.auction_item_id = ai.id
           AND bi.customer_id = "#,
    );
    data_qb.push_bind(customer_id);
    data_qb.push(
        r#"
           AND bi.status IN ('submitted', 'revised', 'locked')
        LEFT JOIN customer_bid_drafts d
            ON d.auction_item_id = ai.id
           AND d.customer_id = "#,
    );
    data_qb.push_bind(customer_id);
    push_customer_grid_filters(&mut data_qb, auction_id, import_id, query);
    data_qb.push(" ORDER BY ai.source_row_number ASC, ai.source_item_id ASC");
    data_qb.push(" LIMIT ");
    data_qb.push_bind(pagination.limit());
    data_qb.push(" OFFSET ");
    data_qb.push_bind(pagination.offset());

    let rows = data_qb
        .build_query_as::<BidSheetGridItemRow>()
        .fetch_all(pool)
        .await?;

    Ok((rows, total.max(0) as u64))
}

/// Fetch target auction items by IDs (verifying they belong to the expected auction / optional import).
pub async fn find_target_items_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    import_id: Option<Uuid>,
    item_ids: &[Uuid],
) -> AppResult<Vec<TargetAuctionItemRow>> {
    if item_ids.is_empty() {
        return Ok(Vec::new());
    }

    let rows = if let Some(imp_id) = import_id {
        sqlx::query_as::<_, TargetAuctionItemRow>(
            r#"
            SELECT
                ai.id,
                ai.auction_id,
                ai.auction_batch_id,
                ai.import_id,
                ai.source_item_id,
                ai.quantity,
                ai.availability_status,
                b.status AS batch_status
            FROM auction_items ai
            JOIN auction_batches b ON b.id = ai.auction_batch_id
            WHERE ai.auction_id = $1
              AND ai.import_id = $2
              AND ai.id = ANY($3)
            "#,
        )
        .bind(auction_id)
        .bind(imp_id)
        .bind(item_ids)
        .fetch_all(&mut **tx)
        .await?
    } else {
        sqlx::query_as::<_, TargetAuctionItemRow>(
            r#"
            SELECT
                ai.id,
                ai.auction_id,
                ai.auction_batch_id,
                ai.import_id,
                ai.source_item_id,
                ai.quantity,
                ai.availability_status,
                b.status AS batch_status
            FROM auction_items ai
            JOIN auction_batches b ON b.id = ai.auction_batch_id
            WHERE ai.auction_id = $1
              AND ai.id = ANY($2)
            "#,
        )
        .bind(auction_id)
        .bind(item_ids)
        .fetch_all(&mut **tx)
        .await?
    };

    Ok(rows)
}

/// Map `Listing Id` (lowercase) -> `auction_item_id` for a single bid sheet (used by offline Excel price upload helper).
pub async fn list_sheet_listing_id_map(
    pool: &DbPool,
    auction_id: Uuid,
    import_id: Uuid,
) -> AppResult<Vec<(String, Uuid, String, String)>> {
    let rows = sqlx::query_as::<_, (String, Uuid, String, String)>(
        r#"
        SELECT ai.source_item_id, ai.id, ai.availability_status, b.status
        FROM auction_items ai
        JOIN auction_batches b ON b.id = ai.auction_batch_id
        WHERE ai.auction_id = $1
          AND ai.import_id = $2
        "#,
    )
    .bind(auction_id)
    .bind(import_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Upsert one customer bid draft entry inside a transaction.
pub async fn upsert_draft_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    import_id: Uuid,
    auction_item_id: Uuid,
    customer_id: Uuid,
    amount: Decimal,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO customer_bid_drafts (
            auction_id,
            import_id,
            auction_item_id,
            customer_id,
            draft_amount
        )
        VALUES ($1, $2, $3, $4, $5)
        ON CONFLICT (customer_id, auction_item_id)
        DO UPDATE SET
            draft_amount = EXCLUDED.draft_amount,
            import_id = EXCLUDED.import_id,
            updated_at = NOW()
        "#,
    )
    .bind(auction_id)
    .bind(import_id)
    .bind(auction_item_id)
    .bind(customer_id)
    .bind(amount)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Delete a customer's draft entry for a listing.
pub async fn delete_draft_in_tx(
    tx: &mut DbTransaction<'_>,
    customer_id: Uuid,
    auction_item_id: Uuid,
) -> AppResult<u64> {
    let res = sqlx::query(
        r#"
        DELETE FROM customer_bid_drafts
        WHERE customer_id = $1
          AND auction_item_id = $2
        "#,
    )
    .bind(customer_id)
    .bind(auction_item_id)
    .execute(&mut **tx)
    .await?;
    Ok(res.rows_affected())
}

/// Count remaining drafts for a customer on a sheet.
pub async fn count_sheet_drafts_in_tx(
    tx: &mut DbTransaction<'_>,
    customer_id: Uuid,
    import_id: Uuid,
) -> AppResult<i64> {
    let count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM customer_bid_drafts
        WHERE customer_id = $1
          AND import_id = $2
        "#,
    )
    .bind(customer_id)
    .bind(import_id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(count)
}

/// Fetch all pending customer drafts for a single sheet or a set of sheets in an auction.
pub async fn list_pending_drafts_in_tx(
    tx: &mut DbTransaction<'_>,
    customer_id: Uuid,
    auction_id: Uuid,
    import_ids: Option<&[Uuid]>,
) -> AppResult<Vec<PendingDraftRow>> {
    let rows = if let Some(ids) = import_ids {
        sqlx::query_as::<_, PendingDraftRow>(
            r#"
            SELECT
                d.id,
                d.auction_id,
                d.import_id,
                d.auction_item_id,
                ai.source_item_id,
                ai.quantity,
                d.draft_amount,
                orig.original_filename,
                ai.availability_status,
                b.status AS batch_status
            FROM customer_bid_drafts d
            JOIN auction_items ai ON ai.id = d.auction_item_id
            JOIN auction_batches b ON b.id = ai.auction_batch_id
            JOIN imports imp ON imp.id = d.import_id
            JOIN original_files orig ON orig.id = imp.original_file_id
            WHERE d.customer_id = $1
              AND d.auction_id = $2
              AND d.import_id = ANY($3)
            ORDER BY orig.original_filename ASC, ai.source_row_number ASC
            "#,
        )
        .bind(customer_id)
        .bind(auction_id)
        .bind(ids)
        .fetch_all(&mut **tx)
        .await?
    } else {
        sqlx::query_as::<_, PendingDraftRow>(
            r#"
            SELECT
                d.id,
                d.auction_id,
                d.import_id,
                d.auction_item_id,
                ai.source_item_id,
                ai.quantity,
                d.draft_amount,
                orig.original_filename,
                ai.availability_status,
                b.status AS batch_status
            FROM customer_bid_drafts d
            JOIN auction_items ai ON ai.id = d.auction_item_id
            JOIN auction_batches b ON b.id = ai.auction_batch_id
            JOIN imports imp ON imp.id = d.import_id
            JOIN original_files orig ON orig.id = imp.original_file_id
            WHERE d.customer_id = $1
              AND d.auction_id = $2
            ORDER BY orig.original_filename ASC, ai.source_row_number ASC
            "#,
        )
        .bind(customer_id)
        .bind(auction_id)
        .fetch_all(&mut **tx)
        .await?
    };

    Ok(rows)
}

/// Check idempotency key for duplicate submission protection.
pub async fn find_bid_by_idempotency_key_in_tx(
    tx: &mut DbTransaction<'_>,
    customer_id: Uuid,
    idempotency_key: &str,
) -> AppResult<Option<Uuid>> {
    let existing: Option<Uuid> = sqlx::query_scalar(
        r#"
        SELECT id
        FROM bids
        WHERE customer_id = $1
          AND idempotency_key = $2
        "#,
    )
    .bind(customer_id)
    .bind(idempotency_key)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(existing)
}

/// Where a bid submission came from (`bids.submission_source` and the returned file, if any).
#[derive(Debug, Clone, Copy)]
pub struct BidSource<'a> {
    pub channel: &'a str,
    pub filename: Option<&'a str>,
    pub file_id: Option<Uuid>,
}

impl BidSource<'_> {
    pub const WEB: BidSource<'static> = BidSource {
        channel: "web",
        filename: None,
        file_id: None,
    };
}

/// Insert a new parent bid submission header.
#[allow(clippy::too_many_arguments)]
pub async fn insert_bid_header_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    customer_id: Uuid,
    import_id: Option<Uuid>,
    submission_type: &str,
    submitted_username: &str,
    idempotency_key: Option<&str>,
    notes: Option<&str>,
    source: BidSource<'_>,
) -> AppResult<(Uuid, chrono::DateTime<chrono::Utc>)> {
    let row: (Uuid, chrono::DateTime<chrono::Utc>) = sqlx::query_as(
        r#"
        INSERT INTO bids (
            auction_id,
            customer_id,
            import_id,
            submission_type,
            submission_source,
            submitted_username,
            idempotency_key,
            notes,
            source_filename,
            source_file_id
        )
        VALUES ($1, $2, $3, $4, $8, $5, $6, $7, $9, $10)
        RETURNING id, submitted_at
        "#,
    )
    .bind(auction_id)
    .bind(customer_id)
    .bind(import_id)
    .bind(submission_type)
    .bind(submitted_username)
    .bind(idempotency_key)
    .bind(notes)
    .bind(source.channel)
    .bind(source.filename)
    .bind(source.file_id)
    .fetch_one(&mut **tx)
    .await?;

    Ok(row)
}

/// Find and lock a customer's existing active bid on an auction item.
pub async fn find_active_bid_item_for_update(
    tx: &mut DbTransaction<'_>,
    customer_id: Uuid,
    auction_item_id: Uuid,
) -> AppResult<Option<ActiveBidItemRow>> {
    let row = sqlx::query_as::<_, ActiveBidItemRow>(
        r#"
        SELECT
            id,
            bid_id,
            auction_id,
            auction_item_id,
            import_id,
            customer_id,
            submitted_username,
            amount,
            status,
            submitted_at
        FROM bid_items
        WHERE customer_id = $1
          AND auction_item_id = $2
          AND status IN ('submitted', 'revised', 'locked')
        FOR UPDATE
        "#,
    )
    .bind(customer_id)
    .bind(auction_item_id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row)
}

/// Insert a brand-new active `bid_items` record.
#[allow(clippy::too_many_arguments)]
pub async fn insert_bid_item_in_tx(
    tx: &mut DbTransaction<'_>,
    bid_id: Uuid,
    auction_id: Uuid,
    auction_item_id: Uuid,
    import_id: Option<Uuid>,
    customer_id: Uuid,
    submitted_username: &str,
    amount: Decimal,
    price_warning_triggered: bool,
    price_warning_acknowledged: bool,
    price_warning_details: Option<serde_json::Value>,
) -> AppResult<Uuid> {
    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO bid_items (
            bid_id,
            auction_id,
            auction_item_id,
            import_id,
            customer_id,
            submitted_username,
            amount,
            currency,
            status,
            price_warning_triggered,
            price_warning_acknowledged,
            price_warning_details
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, 'USD', 'submitted', $8, $9, $10)
        RETURNING id
        "#,
    )
    .bind(bid_id)
    .bind(auction_id)
    .bind(auction_item_id)
    .bind(import_id)
    .bind(customer_id)
    .bind(submitted_username)
    .bind(amount)
    .bind(price_warning_triggered)
    .bind(price_warning_acknowledged)
    .bind(price_warning_details)
    .fetch_one(&mut **tx)
    .await?;
    Ok(id)
}

/// Revise an existing active `bid_items` record and insert an immutable `bid_revisions` entry.
#[allow(clippy::too_many_arguments)]
pub async fn revise_bid_item_in_tx(
    tx: &mut DbTransaction<'_>,
    bid_item_id: Uuid,
    new_bid_id: Uuid,
    previous_amount: Decimal,
    new_amount: Decimal,
    submitted_username: &str,
    changed_by: Uuid,
    reason: Option<&str>,
    price_warning_triggered: bool,
    price_warning_acknowledged: bool,
    price_warning_details: Option<serde_json::Value>,
) -> AppResult<()> {
    let next_rev: i32 = sqlx::query_scalar(
        r#"
        SELECT COALESCE(MAX(revision_number), 0) + 1
        FROM bid_revisions
        WHERE bid_item_id = $1
        "#,
    )
    .bind(bid_item_id)
    .fetch_one(&mut **tx)
    .await?;

    sqlx::query(
        r#"
        INSERT INTO bid_revisions (
            bid_item_id,
            revision_number,
            previous_amount,
            new_amount,
            reason,
            changed_by
        )
        VALUES ($1, $2, $3, $4, $5, $6)
        "#,
    )
    .bind(bid_item_id)
    .bind(next_rev)
    .bind(previous_amount)
    .bind(new_amount)
    .bind(reason)
    .bind(changed_by)
    .execute(&mut **tx)
    .await?;

    sqlx::query(
        r#"
        UPDATE bid_items
        SET bid_id = $2,
            amount = $3,
            status = 'revised',
            submitted_username = $4,
            submitted_at = NOW(),
            price_warning_triggered = $5,
            price_warning_acknowledged = $6,
            price_warning_details = $7
        WHERE id = $1
        "#,
    )
    .bind(bid_item_id)
    .bind(new_bid_id)
    .bind(new_amount)
    .bind(submitted_username)
    .bind(price_warning_triggered)
    .bind(price_warning_acknowledged)
    .bind(price_warning_details)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

/// Clear submitted drafts for specific auction items of a customer.
pub async fn delete_drafts_for_items_in_tx(
    tx: &mut DbTransaction<'_>,
    customer_id: Uuid,
    item_ids: &[Uuid],
) -> AppResult<()> {
    if item_ids.is_empty() {
        return Ok(());
    }
    sqlx::query(
        r#"
        DELETE FROM customer_bid_drafts
        WHERE customer_id = $1
          AND auction_item_id = ANY($2)
        "#,
    )
    .bind(customer_id)
    .bind(item_ids)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Withdraw an active bid item owned by a customer before auction close.
pub async fn find_bid_item_by_id_for_update(
    tx: &mut DbTransaction<'_>,
    bid_item_id: Uuid,
) -> AppResult<Option<ActiveBidItemRow>> {
    let row = sqlx::query_as::<_, ActiveBidItemRow>(
        r#"
        SELECT
            id,
            bid_id,
            auction_id,
            auction_item_id,
            import_id,
            customer_id,
            submitted_username,
            amount,
            status,
            submitted_at
        FROM bid_items
        WHERE id = $1
        FOR UPDATE
        "#,
    )
    .bind(bid_item_id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row)
}

pub async fn withdraw_bid_item_in_tx(
    tx: &mut DbTransaction<'_>,
    bid_item_id: Uuid,
) -> AppResult<()> {
    sqlx::query(
        r#"
        UPDATE bid_items
        SET status = 'withdrawn'
        WHERE id = $1
        "#,
    )
    .bind(bid_item_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// List a customer's submitted bid files (across all auctions or one specific auction).
pub async fn list_customer_submitted_files(
    pool: &DbPool,
    customer_id: Option<Uuid>,
    auction_id: Option<Uuid>,
) -> AppResult<Vec<CustomerSubmittedFileRow>> {
    let mut qb = QueryBuilder::<Postgres>::new(
        r#"
        SELECT
            imp.id AS import_id,
            a.id AS auction_id,
            a.title AS auction_title,
            a.status AS auction_status,
            imp.auction_batch_id,
            orig.original_filename,
            imp.worksheet_name,
            bi.customer_id,
            COALESCE(NULLIF(bp.short_name, ''), NULLIF(MAX(bi.submitted_username), ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS username,
            COALESCE(bp.is_offline, FALSE) AS is_offline,
            (ARRAY_AGG(b.source_filename ORDER BY b.submitted_at DESC) FILTER (WHERE b.source_filename IS NOT NULL))[1] AS source_filename,
            sd.sale_code,
            u.full_name AS customer_full_name,
            u.company_name AS customer_company_name,
            COUNT(bi.id)::BIGINT AS bid_count,
            COALESCE(SUM(ai.quantity), 0)::BIGINT AS total_units,
            COALESCE(SUM(bi.amount * ai.quantity), 0)::NUMERIC(16, 2) AS total_offer_value,
            MAX(bi.submitted_at) AS last_submitted_at,
            COALESCE(BOOL_OR(bi.status = 'locked'), FALSE) AS has_locked_bids
        FROM bid_items bi
        JOIN bids b ON b.id = bi.bid_id
        JOIN auction_items ai ON ai.id = bi.auction_item_id
        JOIN imports imp ON imp.id = COALESCE(bi.import_id, ai.import_id)
        JOIN original_files orig ON orig.id = imp.original_file_id
        JOIN auctions a ON a.id = bi.auction_id
        JOIN users u ON u.id = bi.customer_id
        LEFT JOIN bidder_profiles bp ON bp.customer_id = bi.customer_id
        LEFT JOIN sale_details sd ON sd.import_id = imp.id
        WHERE bi.status IN ('submitted', 'revised', 'locked')
        "#,
    );

    if let Some(cid) = customer_id {
        qb.push(" AND bi.customer_id = ");
        qb.push_bind(cid);
    }
    if let Some(aid) = auction_id {
        qb.push(" AND bi.auction_id = ");
        qb.push_bind(aid);
    }

    qb.push(
        r#"
        GROUP BY
            imp.id,
            a.id,
            a.title,
            a.status,
            imp.auction_batch_id,
            orig.original_filename,
            imp.worksheet_name,
            bi.customer_id,
            u.username,
            u.email,
            u.full_name,
            u.company_name,
            bp.short_name,
            bp.is_offline,
            sd.sale_code
        ORDER BY MAX(bi.submitted_at) DESC, orig.original_filename ASC
        "#,
    );

    let rows = qb
        .build_query_as::<CustomerSubmittedFileRow>()
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

/// Paginated bid history for the authenticated customer (`/bids/my-bids`).
pub async fn list_my_bid_items(
    pool: &DbPool,
    customer_id: Uuid,
    query: &MyBidsQuery,
    pagination: PaginationParams,
) -> AppResult<(Vec<MyBidItemHistoryRow>, u64)> {
    let mut count_qb = QueryBuilder::<Postgres>::new(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM bid_items bi
        JOIN auction_items ai ON ai.id = bi.auction_item_id
        JOIN auctions a ON a.id = bi.auction_id
        LEFT JOIN imports imp ON imp.id = COALESCE(bi.import_id, ai.import_id)
        LEFT JOIN original_files orig ON orig.id = imp.original_file_id
        WHERE bi.customer_id = "#,
    );
    count_qb.push_bind(customer_id);
    push_my_bids_filters(&mut count_qb, query);

    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut data_qb = QueryBuilder::<Postgres>::new(
        r#"
        SELECT
            bi.id AS bid_item_id,
            bi.bid_id,
            bi.auction_id,
            a.title AS auction_title,
            a.status AS auction_status,
            COALESCE(bi.import_id, ai.import_id) AS import_id,
            orig.original_filename,
            bi.auction_item_id,
            ai.source_item_id,
            ai.category,
            ai.grade,
            ai.description,
            ai.quantity,
            bi.amount,
            bi.status,
            COALESCE(NULLIF(bi.submitted_username, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS submitted_username,
            bi.submitted_at,
            (
                SELECT COUNT(*)::BIGINT
                FROM bid_revisions br
                WHERE br.bid_item_id = bi.id
            ) AS revision_count
        FROM bid_items bi
        JOIN auction_items ai ON ai.id = bi.auction_item_id
        JOIN auctions a ON a.id = bi.auction_id
        JOIN users u ON u.id = bi.customer_id
        LEFT JOIN imports imp ON imp.id = COALESCE(bi.import_id, ai.import_id)
        LEFT JOIN original_files orig ON orig.id = imp.original_file_id
        WHERE bi.customer_id = "#,
    );
    data_qb.push_bind(customer_id);
    push_my_bids_filters(&mut data_qb, query);
    data_qb.push(" ORDER BY bi.submitted_at DESC, ai.source_row_number ASC");
    data_qb.push(" LIMIT ");
    data_qb.push_bind(pagination.limit());
    data_qb.push(" OFFSET ");
    data_qb.push_bind(pagination.offset());

    let rows = data_qb
        .build_query_as::<MyBidItemHistoryRow>()
        .fetch_all(pool)
        .await?;

    Ok((rows, total.max(0) as u64))
}

fn push_my_bids_filters(qb: &mut QueryBuilder<'_, Postgres>, query: &MyBidsQuery) {
    if let Some(aid) = query.auction_id {
        qb.push(" AND bi.auction_id = ");
        qb.push_bind(aid);
    }
    if let Some(imp_id) = query.import_id {
        qb.push(" AND COALESCE(bi.import_id, ai.import_id) = ");
        qb.push_bind(imp_id);
    }
    if let Some(status) = query.status.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        qb.push(" AND bi.status = ");
        qb.push_bind(status.to_ascii_lowercase());
    }
    if let Some(search) = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{}%", escape_like(search));
        qb.push(" AND (ai.source_item_id ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR COALESCE(ai.description, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR COALESCE(orig.original_filename, '') ILIKE ");
        qb.push_bind(pattern);
        qb.push(" ESCAPE '\\')");
    }
}

/// Fetch immutable revision trail for one `bid_item_id`.
pub async fn list_bid_revisions(
    pool: &DbPool,
    bid_item_id: Uuid,
) -> AppResult<Vec<BidRevisionRow>> {
    let rows = sqlx::query_as::<_, BidRevisionRow>(
        r#"
        SELECT
            br.id,
            br.bid_item_id,
            br.revision_number,
            br.previous_amount,
            br.new_amount,
            br.reason,
            u.username AS changed_by_username,
            br.created_at
        FROM bid_revisions br
        LEFT JOIN users u ON u.id = br.changed_by
        WHERE br.bid_item_id = $1
        ORDER BY br.revision_number DESC
        "#,
    )
    .bind(bid_item_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Fetch all rows of a single Verizon sheet merged with ONE customer's active bids
/// (used for downloading `<original_stem>_<username>.xlsx/.csv` and admin customer preview).
pub async fn list_individual_customer_sheet_rows(
    pool: &DbPool,
    import_id: Uuid,
    customer_id: Uuid,
    include_unbid_rows: bool,
) -> AppResult<Vec<IndividualCustomerSheetRow>> {
    let sql = if include_unbid_rows {
        r#"
        SELECT
            ai.id AS auction_item_id,
            ai.source_item_id,
            ai.source_row_number,
            ai.quantity,
            ai.raw_row_data,
            bi.amount,
            CASE
                WHEN bi.id IS NOT NULL THEN COALESCE(NULLIF(bi.submitted_username, ''), u.username)
                ELSE NULL
            END AS submitted_username,
            bi.status,
            bi.submitted_at
        FROM auction_items ai
        LEFT JOIN bid_items bi
            ON bi.auction_item_id = ai.id
           AND bi.customer_id = $2
           AND bi.status IN ('submitted', 'revised', 'locked')
        LEFT JOIN users u ON u.id = bi.customer_id
        WHERE ai.import_id = $1
        ORDER BY ai.source_row_number ASC, ai.source_item_id ASC
        "#
    } else {
        r#"
        SELECT
            ai.id AS auction_item_id,
            ai.source_item_id,
            ai.source_row_number,
            ai.quantity,
            ai.raw_row_data,
            bi.amount,
            COALESCE(NULLIF(bi.submitted_username, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS submitted_username,
            bi.status,
            bi.submitted_at
        FROM auction_items ai
        JOIN bid_items bi
            ON bi.auction_item_id = ai.id
           AND bi.customer_id = $2
           AND bi.status IN ('submitted', 'revised', 'locked')
        JOIN users u ON u.id = bi.customer_id
        WHERE ai.import_id = $1
        ORDER BY ai.source_row_number ASC, ai.source_item_id ASC
        "#
    };

    let rows = sqlx::query_as::<_, IndividualCustomerSheetRow>(sql)
        .bind(import_id)
        .bind(customer_id)
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

/// Fetch the name a customer's files carry: short name, then username, then email local-part.
pub async fn find_username_by_id(pool: &DbPool, user_id: Uuid) -> AppResult<Option<String>> {
    let username: Option<String> = sqlx::query_scalar(
        r#"
        SELECT COALESCE(NULLIF(bp.short_name, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1))
        FROM users u
        LEFT JOIN bidder_profiles bp ON bp.customer_id = u.id
        WHERE u.id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(username)
}

/// Admin auction-wide KPI summary across all Verizon sheets.
pub async fn fetch_admin_auction_bid_overview(
    pool: &DbPool,
    auction_id: Uuid,
) -> AppResult<AdminAuctionBidOverviewRow> {
    let row = sqlx::query_as::<_, AdminAuctionBidOverviewRow>(
        r#"
        WITH item_winners AS (
            SELECT
                auction_item_id,
                MAX(CASE WHEN rn = 1 THEN amount END) AS winning_price,
                COUNT(*)::BIGINT AS bid_count,
                COUNT(*) FILTER (WHERE rank_amount = max_rank_amount)::BIGINT AS tied_count
            FROM ranked_active_bids
            WHERE auction_id = $1
            GROUP BY auction_item_id
        )
        SELECT
            (
                SELECT COUNT(DISTINCT imp.id)::BIGINT
                FROM imports imp
                JOIN auction_batches b ON b.id = imp.auction_batch_id
                WHERE b.auction_id = $1 AND imp.status = 'PUBLISHED'
            ) AS total_sheets,
            COUNT(ai.id)::BIGINT AS total_listings,
            COUNT(iw.auction_item_id)::BIGINT AS listings_with_bids,
            (
                SELECT COUNT(DISTINCT bi.customer_id)::BIGINT
                FROM bid_items bi
                WHERE bi.auction_id = $1
                  AND bi.status IN ('submitted', 'revised', 'locked')
            ) AS participating_customers,
            COALESCE(SUM(iw.bid_count), 0)::BIGINT AS total_active_bids,
            COUNT(*) FILTER (WHERE COALESCE(iw.tied_count, 0) > 1)::BIGINT AS tied_listings,
            COALESCE(SUM(iw.winning_price * ai.quantity), 0)::NUMERIC(16, 2) AS highest_bid_total_value
        FROM auction_items ai
        LEFT JOIN item_winners iw ON iw.auction_item_id = ai.id
        WHERE ai.auction_id = $1
        "#,
    )
    .bind(auction_id)
    .fetch_one(pool)
    .await?;
    Ok(row)
}

/// Admin per-sheet bid summary across all published imports in an auction.
pub async fn list_admin_bid_sheet_summaries(
    pool: &DbPool,
    auction_id: Uuid,
) -> AppResult<Vec<AdminBidSheetSummaryRow>> {
    let rows = sqlx::query_as::<_, AdminBidSheetSummaryRow>(
        r#"
        WITH item_winners AS (
            SELECT
                auction_item_id,
                MAX(CASE WHEN rn = 1 THEN amount END) AS winning_price,
                COUNT(*)::BIGINT AS bid_count,
                COUNT(*) FILTER (WHERE rank_amount = max_rank_amount)::BIGINT AS tied_count
            FROM ranked_active_bids
            WHERE auction_id = $1
            GROUP BY auction_item_id
        )
        SELECT
            imp.id AS import_id,
            imp.auction_batch_id,
            b.batch_name,
            orig.original_filename,
            imp.worksheet_name,
            imp.working_headers,
            imp.column_mapping,
            COUNT(ai.id)::BIGINT AS total_listings,
            COUNT(iw.auction_item_id)::BIGINT AS listings_with_bids,
            (
                SELECT COUNT(DISTINCT bi2.customer_id)::BIGINT
                FROM bid_items bi2
                JOIN auction_items ai2 ON ai2.id = bi2.auction_item_id
                WHERE ai2.import_id = imp.id
                  AND bi2.status IN ('submitted', 'revised', 'locked')
            ) AS participating_customers,
            COALESCE(SUM(iw.bid_count), 0)::BIGINT AS total_active_bids,
            COUNT(*) FILTER (WHERE COALESCE(iw.tied_count, 0) > 1)::BIGINT AS tied_listings,
            COALESCE(SUM(iw.winning_price * ai.quantity), 0)::NUMERIC(16, 2) AS highest_bid_total_value
        FROM imports imp
        JOIN auction_batches b ON b.id = imp.auction_batch_id
        JOIN original_files orig ON orig.id = imp.original_file_id
        LEFT JOIN auction_items ai ON ai.import_id = imp.id
        LEFT JOIN item_winners iw ON iw.auction_item_id = ai.id
        WHERE b.auction_id = $1
          AND imp.status = 'PUBLISHED'
        GROUP BY
            imp.id,
            imp.auction_batch_id,
            b.batch_name,
            orig.original_filename,
            imp.worksheet_name,
            imp.working_headers,
            imp.column_mapping,
            imp.created_at
        ORDER BY orig.original_filename ASC, imp.created_at ASC
        "#,
    )
    .bind(auction_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

fn push_admin_aggregated_filters(
    qb: &mut QueryBuilder<'_, Postgres>,
    auction_id: Uuid,
    query: &AdminAggregatedBidsQuery,
) {
    qb.push(" WHERE ai.auction_id = ");
    qb.push_bind(auction_id);

    if let Some(imp_id) = query.import_id {
        qb.push(" AND ai.import_id = ");
        qb.push_bind(imp_id);
    }

    if let Some(search) = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{}%", escape_like(search));
        qb.push(" AND (ai.source_item_id ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR COALESCE(ai.description, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR COALESCE(ia.winning_username, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR ai.raw_row_data::TEXT ILIKE ");
        qb.push_bind(pattern);
        qb.push(" ESCAPE '\\')");
    }

    if let Some(category) = query.category.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        qb.push(" AND LOWER(COALESCE(ai.category, '')) = LOWER(");
        qb.push_bind(category.to_string());
        qb.push(")");
    }

    if let Some(grade) = query.grade.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        qb.push(" AND LOWER(COALESCE(ai.grade, '')) = LOWER(");
        qb.push_bind(grade.to_string());
        qb.push(")");
    }

    if let Some(filter) = query.filter.as_deref().map(str::trim) {
        match filter {
            "with_bids" => {
                qb.push(" AND ia.winning_unit_price IS NOT NULL");
            }
            "unbid" => {
                qb.push(" AND ia.winning_unit_price IS NULL");
            }
            "ties_only" => {
                qb.push(" AND COALESCE(ia.tied_bid_count, 0) > 1");
            }
            _ => {}
        }
    }
}

const AGGREGATED_CTE_PREFIX: &str = r#"
WITH ranked_bids AS (
    SELECT
        r.bid_item_id,
        r.auction_item_id,
        r.customer_id,
        COALESCE(NULLIF(bp.short_name, ''), NULLIF(bi.submitted_username, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS username,
        r.amount,
        r.rank_amount,
        r.max_rank_amount,
        r.submitted_at,
        r.rn,
        r.bid_count
    FROM ranked_active_bids r
    JOIN bid_items bi ON bi.id = r.bid_item_id
    JOIN users u ON u.id = r.customer_id
    LEFT JOIN bidder_profiles bp ON bp.customer_id = r.customer_id
    WHERE r.auction_id = "#;

const AGGREGATED_CTE_SUFFIX: &str = r#"
),
item_agg AS (
    SELECT
        auction_item_id,
        MAX(CASE WHEN rn = 1 THEN bid_item_id::TEXT END)::UUID AS winning_bid_item_id,
        MAX(CASE WHEN rn = 1 THEN customer_id::TEXT END)::UUID AS winning_customer_id,
        MAX(CASE WHEN rn = 1 THEN username END) AS winning_username,
        MAX(CASE WHEN rn = 1 THEN amount END) AS winning_unit_price,
        MAX(CASE WHEN rn = 1 THEN submitted_at END) AS winning_submitted_at,
        MAX(bid_count)::BIGINT AS bid_count,
        COUNT(*) FILTER (WHERE rank_amount = max_rank_amount)::BIGINT AS tied_bid_count,
        MAX(CASE WHEN rn = 2 THEN amount END) AS runner_up_price
    FROM ranked_bids
    GROUP BY auction_item_id
)
"#;

/// Paginated admin Aggregated Highest-Bid grid rows.
pub async fn list_admin_aggregated_bids(
    pool: &DbPool,
    auction_id: Uuid,
    query: &AdminAggregatedBidsQuery,
    pagination: PaginationParams,
) -> AppResult<(Vec<AdminAggregatedBidRow>, u64)> {
    let mut count_qb = QueryBuilder::<Postgres>::new(AGGREGATED_CTE_PREFIX);
    count_qb.push_bind(auction_id);
    count_qb.push(AGGREGATED_CTE_SUFFIX);
    count_qb.push(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM auction_items ai
        LEFT JOIN item_agg ia ON ia.auction_item_id = ai.id
        "#,
    );
    push_admin_aggregated_filters(&mut count_qb, auction_id, query);
    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut data_qb = QueryBuilder::<Postgres>::new(AGGREGATED_CTE_PREFIX);
    data_qb.push_bind(auction_id);
    data_qb.push(AGGREGATED_CTE_SUFFIX);
    data_qb.push(
        r#"
        SELECT
            ai.id AS auction_item_id,
            ai.auction_id,
            ai.auction_batch_id,
            ai.import_id,
            COALESCE(orig.original_filename, 'auction_sheet.xlsx') AS original_filename,
            imp.worksheet_name,
            COALESCE(imp.working_headers, '[]'::jsonb) AS working_headers,
            COALESCE(imp.column_mapping, '{}'::jsonb) AS column_mapping,
            ai.source_item_id,
            ai.source_row_number,
            ai.category,
            ai.grade,
            ai.description,
            ai.quantity,
            ai.raw_row_data,
            ia.winning_bid_item_id,
            ia.winning_customer_id,
            ia.winning_username,
            ia.winning_unit_price,
            ia.winning_submitted_at,
            COALESCE(ia.bid_count, 0)::BIGINT AS bid_count,
            COALESCE(ia.tied_bid_count, 0)::BIGINT AS tied_bid_count,
            ia.runner_up_price,
            (tov.id IS NOT NULL) AS has_tie_override,
            tov.reason AS tie_override_reason,
            COALESCE(wbi.price_warning_triggered, FALSE) AS price_warning_triggered,
            COALESCE(wbi.price_warning_acknowledged, FALSE) AS price_warning_acknowledged,
            wbi.price_warning_details
        FROM auction_items ai
        LEFT JOIN imports imp ON imp.id = ai.import_id
        LEFT JOIN original_files orig ON orig.id = imp.original_file_id
        LEFT JOIN item_agg ia ON ia.auction_item_id = ai.id
        LEFT JOIN bid_items wbi ON wbi.id = ia.winning_bid_item_id
        LEFT JOIN auction_item_tie_overrides tov ON tov.auction_item_id = ai.id
        "#,
    );
    push_admin_aggregated_filters(&mut data_qb, auction_id, query);
    data_qb.push(
        " ORDER BY COALESCE(orig.original_filename, '') ASC, ai.source_row_number ASC, ai.source_item_id ASC",
    );
    data_qb.push(" LIMIT ");
    data_qb.push_bind(pagination.limit());
    data_qb.push(" OFFSET ");
    data_qb.push_bind(pagination.offset());

    let rows = data_qb
        .build_query_as::<AdminAggregatedBidRow>()
        .fetch_all(pool)
        .await?;

    Ok((rows, total.max(0) as u64))
}

/// Unpaginated aggregated highest-bid rows used by the Export & Snapshot engine.
pub async fn fetch_all_aggregated_bids_for_export(
    pool: &DbPool,
    auction_id: Uuid,
    import_id: Option<Uuid>,
    include_unbid_rows: bool,
) -> AppResult<Vec<AdminAggregatedBidRow>> {
    let mut qb = QueryBuilder::<Postgres>::new(AGGREGATED_CTE_PREFIX);
    qb.push_bind(auction_id);
    qb.push(AGGREGATED_CTE_SUFFIX);
    qb.push(
        r#"
        SELECT
            ai.id AS auction_item_id,
            ai.auction_id,
            ai.auction_batch_id,
            ai.import_id,
            COALESCE(orig.original_filename, 'auction_sheet.xlsx') AS original_filename,
            imp.worksheet_name,
            COALESCE(imp.working_headers, '[]'::jsonb) AS working_headers,
            COALESCE(imp.column_mapping, '{}'::jsonb) AS column_mapping,
            ai.source_item_id,
            ai.source_row_number,
            ai.category,
            ai.grade,
            ai.description,
            ai.quantity,
            ai.raw_row_data,
            ia.winning_bid_item_id,
            ia.winning_customer_id,
            ia.winning_username,
            ia.winning_unit_price,
            ia.winning_submitted_at,
            COALESCE(ia.bid_count, 0)::BIGINT AS bid_count,
            COALESCE(ia.tied_bid_count, 0)::BIGINT AS tied_bid_count,
            ia.runner_up_price,
            (tov.id IS NOT NULL) AS has_tie_override,
            tov.reason AS tie_override_reason,
            COALESCE(wbi.price_warning_triggered, FALSE) AS price_warning_triggered,
            COALESCE(wbi.price_warning_acknowledged, FALSE) AS price_warning_acknowledged,
            wbi.price_warning_details
        FROM auction_items ai
        LEFT JOIN imports imp ON imp.id = ai.import_id
        LEFT JOIN original_files orig ON orig.id = imp.original_file_id
        LEFT JOIN item_agg ia ON ia.auction_item_id = ai.id
        LEFT JOIN bid_items wbi ON wbi.id = ia.winning_bid_item_id
        LEFT JOIN auction_item_tie_overrides tov ON tov.auction_item_id = ai.id
        WHERE ai.auction_id = "#,
    );
    qb.push_bind(auction_id);

    if let Some(imp_id) = import_id {
        qb.push(" AND ai.import_id = ");
        qb.push_bind(imp_id);
    }
    if !include_unbid_rows {
        qb.push(" AND ia.winning_unit_price IS NOT NULL");
    }

    qb.push(
        " ORDER BY COALESCE(orig.original_filename, '') ASC, ai.source_row_number ASC, ai.source_item_id ASC",
    );

    let rows = qb
        .build_query_as::<AdminAggregatedBidRow>()
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

/// All individual active bid rows for admin audit exports (`all_bids_detail`).
pub async fn fetch_all_bid_details_for_export(
    pool: &DbPool,
    auction_id: Uuid,
    import_id: Option<Uuid>,
) -> AppResult<Vec<AdminAllBidDetailRow>> {
    let mut qb = QueryBuilder::<Postgres>::new(
        r#"
        SELECT
            bi.id AS bid_item_id,
            bi.auction_item_id,
            COALESCE(bi.import_id, ai.import_id) AS import_id,
            COALESCE(orig.original_filename, 'auction_sheet.xlsx') AS original_filename,
            imp.worksheet_name,
            COALESCE(imp.working_headers, '[]'::jsonb) AS working_headers,
            COALESCE(imp.column_mapping, '{}'::jsonb) AS column_mapping,
            ai.source_item_id,
            ai.source_row_number,
            ai.quantity,
            ai.raw_row_data,
            bi.customer_id,
            COALESCE(NULLIF(bp.short_name, ''), NULLIF(bi.submitted_username, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS username,
            bi.amount,
            bi.status,
            bi.submitted_at,
            (r.rn = 1) AS is_highest
        FROM bid_items bi
        JOIN ranked_active_bids r ON r.bid_item_id = bi.id AND r.auction_id = bi.auction_id
        JOIN auction_items ai ON ai.id = bi.auction_item_id
        JOIN users u ON u.id = bi.customer_id
        LEFT JOIN bidder_profiles bp ON bp.customer_id = bi.customer_id
        LEFT JOIN imports imp ON imp.id = COALESCE(bi.import_id, ai.import_id)
        LEFT JOIN original_files orig ON orig.id = imp.original_file_id
        WHERE bi.auction_id = "#,
    );
    qb.push_bind(auction_id);
    qb.push(" AND bi.status IN ('submitted', 'revised', 'locked')");

    if let Some(imp_id) = import_id {
        qb.push(" AND COALESCE(bi.import_id, ai.import_id) = ");
        qb.push_bind(imp_id);
    }

    qb.push(
        " ORDER BY COALESCE(orig.original_filename, '') ASC, ai.source_row_number ASC, bi.amount DESC, bi.submitted_at ASC",
    );

    let rows = qb
        .build_query_as::<AdminAllBidDetailRow>()
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

/// Fetch all competing active bids on a single `auction_item_id` for admin review & tie-breaking.
pub async fn list_competing_bids(
    pool: &DbPool,
    auction_item_id: Uuid,
) -> AppResult<Vec<CompetingBidRow>> {
    let rows = sqlx::query_as::<_, CompetingBidRow>(
        r#"
        SELECT
            bi.id AS bid_item_id,
            bi.bid_id,
            bi.customer_id,
            COALESCE(NULLIF(bp.short_name, ''), NULLIF(bi.submitted_username, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS username,
            u.full_name,
            u.company_name,
            bi.amount,
            bi.status,
            bi.submitted_at,
            (
                SELECT COUNT(*)::BIGINT
                FROM bid_revisions br
                WHERE br.bid_item_id = bi.id
            ) AS revision_count,
            (r.rn = 1) AS is_current_winner,
            COALESCE(tov.selected_bid_item_id = bi.id, FALSE) AS is_tie_override,
            r.rank_amount,
            r.max_rank_amount,
            bi.price_warning_triggered,
            bi.price_warning_acknowledged,
            bi.price_warning_details
        FROM ranked_active_bids r
        JOIN bid_items bi ON bi.id = r.bid_item_id
        JOIN users u ON u.id = bi.customer_id
        LEFT JOIN bidder_profiles bp ON bp.customer_id = bi.customer_id
        LEFT JOIN auction_item_tie_overrides tov ON tov.auction_item_id = bi.auction_item_id
        WHERE r.auction_item_id = $1
        ORDER BY r.rn ASC
        "#,
    )
    .bind(auction_item_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Upsert an admin's explicit tie-breaker override on a tied listing.
pub async fn upsert_tie_override_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    auction_item_id: Uuid,
    selected_bid_item_id: Uuid,
    selected_customer_id: Uuid,
    selected_username: &str,
    reason: Option<&str>,
    is_forced: bool,
    overridden_by: Uuid,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO auction_item_tie_overrides (
            auction_id,
            auction_item_id,
            selected_bid_item_id,
            selected_customer_id,
            selected_username,
            reason,
            overridden_by,
            is_forced
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        ON CONFLICT (auction_item_id)
        DO UPDATE SET
            selected_bid_item_id = EXCLUDED.selected_bid_item_id,
            selected_customer_id = EXCLUDED.selected_customer_id,
            selected_username = EXCLUDED.selected_username,
            reason = EXCLUDED.reason,
            overridden_by = EXCLUDED.overridden_by,
            is_forced = EXCLUDED.is_forced,
            updated_at = NOW()
        "#,
    )
    .bind(auction_id)
    .bind(auction_item_id)
    .bind(selected_bid_item_id)
    .bind(selected_customer_id)
    .bind(selected_username)
    .bind(reason)
    .bind(overridden_by)
    .bind(is_forced)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Return a listing to automatic winner selection.
pub async fn delete_tie_override_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_item_id: Uuid,
) -> AppResult<()> {
    sqlx::query("DELETE FROM auction_item_tie_overrides WHERE auction_item_id = $1")
        .bind(auction_item_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Hand-edited Verizon prices for an auction, keyed by listing.
pub async fn list_submission_prices(
    pool: &DbPool,
    auction_id: Uuid,
) -> AppResult<Vec<(Uuid, Decimal)>> {
    Ok(sqlx::query_as(
        "SELECT auction_item_id, unit_price FROM auction_item_submission_prices WHERE auction_id = $1",
    )
    .bind(auction_id)
    .fetch_all(pool)
    .await?)
}

/// Set (`Some`) or clear (`None`) the hand-edited Verizon price for one listing.
pub async fn set_submission_price_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    auction_item_id: Uuid,
    unit_price: Option<Decimal>,
    updated_by: Uuid,
) -> AppResult<()> {
    match unit_price {
        Some(price) => {
            sqlx::query(
                r#"
                INSERT INTO auction_item_submission_prices (auction_item_id, auction_id, unit_price, updated_by)
                VALUES ($1, $2, $3, $4)
                ON CONFLICT (auction_item_id)
                DO UPDATE SET unit_price = EXCLUDED.unit_price,
                              updated_by = EXCLUDED.updated_by,
                              updated_at = NOW()
                "#,
            )
            .bind(auction_item_id)
            .bind(auction_id)
            .bind(price)
            .bind(updated_by)
            .execute(&mut **tx)
            .await?;
        }
        None => {
            sqlx::query("DELETE FROM auction_item_submission_prices WHERE auction_item_id = $1")
                .bind(auction_item_id)
                .execute(&mut **tx)
                .await?;
        }
    }
    Ok(())
}

/// Current winner rule and how many listings would go to a different bidder under the other rule.
pub async fn fetch_winner_rule(pool: &DbPool, auction_id: Uuid) -> AppResult<(String, i64)> {
    Ok(sqlx::query_as(
        r#"
        SELECT
            a.winner_rule,
            (
                SELECT COUNT(*)::BIGINT
                FROM (
                    SELECT
                        auction_item_id,
                        (ARRAY_AGG(bid_item_id ORDER BY amount DESC, submitted_at, bid_item_id))[1] AS by_bid,
                        (ARRAY_AGG(bid_item_id ORDER BY net_amount DESC, submitted_at, bid_item_id))[1] AS by_net
                    FROM ranked_active_bids
                    WHERE auction_id = $1
                    GROUP BY auction_item_id
                    HAVING NOT BOOL_OR(is_forced)
                ) lots
                WHERE by_bid <> by_net
            )
        FROM auctions a
        WHERE a.id = $1
        "#,
    )
    .bind(auction_id)
    .fetch_one(pool)
    .await?)
}

pub async fn all_customers_exist_in_tx(
    tx: &mut DbTransaction<'_>,
    customer_ids: &[Uuid],
) -> AppResult<bool> {
    let found: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM users u
        JOIN roles r ON r.id = u.role_id
        WHERE u.id = ANY($1) AND r.name = 'customer'
        "#,
    )
    .bind(customer_ids)
    .fetch_one(&mut **tx)
    .await?;
    Ok(found == customer_ids.len() as i64)
}

pub async fn set_winner_rule_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    winner_rule: &str,
) -> AppResult<()> {
    sqlx::query("UPDATE auctions SET winner_rule = $2 WHERE id = $1")
        .bind(auction_id)
        .bind(winner_rule)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Everyone with an active bid in the auction, so commission can be set per bidder.
pub async fn list_auction_bidders(
    pool: &DbPool,
    auction_id: Uuid,
) -> AppResult<Vec<(Uuid, String, bool)>> {
    Ok(sqlx::query_as(
        r#"
        SELECT
            u.id,
            COALESCE(NULLIF(bp.short_name, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS label,
            COALESCE(bp.is_offline, FALSE)
        FROM users u
        LEFT JOIN bidder_profiles bp ON bp.customer_id = u.id
        WHERE EXISTS (
            SELECT 1 FROM bid_items bi
            WHERE bi.auction_id = $1
              AND bi.customer_id = u.id
              AND bi.status IN ('submitted', 'revised', 'locked')
        )
        OR EXISTS (
            SELECT 1 FROM auction_bid_deductions d
            WHERE d.auction_id = $1 AND d.customer_id = u.id
        )
        ORDER BY LOWER(COALESCE(NULLIF(bp.short_name, ''), NULLIF(u.username, ''), u.email))
        "#,
    )
    .bind(auction_id)
    .fetch_all(pool)
    .await?)
}

/// Fetch all invisible unit price deduction rules (global + per-file) configured for an auction.
pub async fn list_auction_deductions(
    pool: &DbPool,
    auction_id: Uuid,
) -> AppResult<Vec<AuctionBidDeductionRow>> {
    let rows = sqlx::query_as::<_, AuctionBidDeductionRow>(
        r#"
        SELECT
            id,
            auction_id,
            import_id,
            customer_id,
            deduction_amount,
            notes,
            updated_by,
            updated_at
        FROM auction_bid_deductions
        WHERE auction_id = $1
        ORDER BY import_id NULLS FIRST, updated_at DESC
        "#,
    )
    .bind(auction_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Verify which published `import_id`s belong to an auction inside a transaction.
pub async fn list_published_import_ids_for_auction_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
) -> AppResult<Vec<Uuid>> {
    let ids: Vec<Uuid> = sqlx::query_scalar(
        r#"
        SELECT imp.id
        FROM imports imp
        JOIN auction_batches b ON b.id = imp.auction_batch_id
        WHERE b.auction_id = $1
          AND imp.status = 'PUBLISHED'
        "#,
    )
    .bind(auction_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(ids)
}

/// Atomically replace an auction's global & per-file invisible deduction rules.
pub async fn replace_auction_deductions_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    global_deduction: Option<Decimal>,
    file_deductions: &[(Uuid, Decimal)],
    customer_deductions: Option<&[(Uuid, Decimal)]>,
    notes: Option<&str>,
    updated_by: Uuid,
) -> AppResult<()> {
    // Per-bidder rules survive when the caller does not mention them.
    sqlx::query(
        r#"
        DELETE FROM auction_bid_deductions
        WHERE auction_id = $1
          AND (customer_id IS NULL OR $2)
        "#,
    )
    .bind(auction_id)
    .bind(customer_deductions.is_some())
    .execute(&mut **tx)
    .await?;

    for &(customer_id, amount) in customer_deductions.unwrap_or_default() {
        sqlx::query(
            r#"
            INSERT INTO auction_bid_deductions (
                auction_id,
                customer_id,
                deduction_amount,
                notes,
                updated_by
            )
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(auction_id)
        .bind(customer_id)
        .bind(amount)
        .bind(notes)
        .bind(updated_by)
        .execute(&mut **tx)
        .await?;
    }

    if let Some(amount) = global_deduction {
        sqlx::query(
            r#"
            INSERT INTO auction_bid_deductions (
                auction_id,
                import_id,
                deduction_amount,
                notes,
                updated_by
            )
            VALUES ($1, NULL, $2, $3, $4)
            "#,
        )
        .bind(auction_id)
        .bind(amount)
        .bind(notes)
        .bind(updated_by)
        .execute(&mut **tx)
        .await?;
    }

    for &(import_id, amount) in file_deductions {
        sqlx::query(
            r#"
            INSERT INTO auction_bid_deductions (
                auction_id,
                import_id,
                deduction_amount,
                notes,
                updated_by
            )
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(auction_id)
        .bind(import_id)
        .bind(amount)
        .bind(notes)
        .bind(updated_by)
        .execute(&mut **tx)
        .await?;
    }

    Ok(())
}

/// Remove all global & per-file deductions for an auction.
pub async fn clear_auction_deductions_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
) -> AppResult<u64> {
    let res = sqlx::query(
        r#"
        DELETE FROM auction_bid_deductions
        WHERE auction_id = $1
        "#,
    )
    .bind(auction_id)
    .execute(&mut **tx)
    .await?;
    Ok(res.rows_affected())
}
