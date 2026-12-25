use serde_json::Value;
use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;

use crate::config::database::{DbPool, DbTransaction};
use crate::shared::{AppResult, PaginationParams};

use super::dto::{ListExportsQuery, ListSnapshotsQuery};
use super::model::{
    ExportPreferenceRow, ExportRecordRow, HighestBidSnapshotDraft, HighestBidSnapshotRow,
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

/// Fetch an admin's saved default download/export preferences.
pub async fn find_export_preferences(
    pool: &DbPool,
    user_id: Uuid,
) -> AppResult<Option<ExportPreferenceRow>> {
    let row = sqlx::query_as::<_, ExportPreferenceRow>(
        r#"
        SELECT
            id,
            user_id,
            default_format,
            excluded_columns,
            default_filename_pattern,
            include_unbid_rows,
            preserve_worksheet_name,
            multi_sheet_default,
            updated_at
        FROM export_preferences
        WHERE user_id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

/// Upsert an admin's saved default download/export preferences.
#[allow(clippy::too_many_arguments)]
pub async fn upsert_export_preferences_in_tx(
    tx: &mut DbTransaction<'_>,
    user_id: Uuid,
    default_format: &str,
    excluded_columns: &Value,
    default_filename_pattern: &str,
    include_unbid_rows: bool,
    preserve_worksheet_name: bool,
    multi_sheet_default: bool,
) -> AppResult<ExportPreferenceRow> {
    let row = sqlx::query_as::<_, ExportPreferenceRow>(
        r#"
        INSERT INTO export_preferences (
            user_id,
            default_format,
            excluded_columns,
            default_filename_pattern,
            include_unbid_rows,
            preserve_worksheet_name,
            multi_sheet_default
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (user_id)
        DO UPDATE SET
            default_format = EXCLUDED.default_format,
            excluded_columns = EXCLUDED.excluded_columns,
            default_filename_pattern = EXCLUDED.default_filename_pattern,
            include_unbid_rows = EXCLUDED.include_unbid_rows,
            preserve_worksheet_name = EXCLUDED.preserve_worksheet_name,
            multi_sheet_default = EXCLUDED.multi_sheet_default,
            updated_at = NOW()
        RETURNING
            id,
            user_id,
            default_format,
            excluded_columns,
            default_filename_pattern,
            include_unbid_rows,
            preserve_worksheet_name,
            multi_sheet_default,
            updated_at
        "#,
    )
    .bind(user_id)
    .bind(default_format)
    .bind(excluded_columns)
    .bind(default_filename_pattern)
    .bind(include_unbid_rows)
    .bind(preserve_worksheet_name)
    .bind(multi_sheet_default)
    .fetch_one(&mut **tx)
    .await?;
    Ok(row)
}

/// Insert a completed export record inside a transaction.
#[allow(clippy::too_many_arguments)]
pub async fn insert_export_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    auction_batch_id: Option<Uuid>,
    import_id: Option<Uuid>,
    customer_id: Option<Uuid>,
    export_type: &str,
    format: &str,
    filename: &str,
    original_filename_stem: Option<&str>,
    storage_key: &str,
    sha256_checksum: &str,
    byte_size: i64,
    row_count: i32,
    aggregation_rule: &str,
    excluded_columns: &Value,
    included_columns: &Value,
    include_unbid_rows: bool,
    multi_sheet: bool,
    data_snapshot: &Value,
    created_by: Uuid,
) -> AppResult<Uuid> {
    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO exports (
            auction_id,
            auction_batch_id,
            import_id,
            customer_id,
            export_type,
            format,
            status,
            filename,
            original_filename_stem,
            storage_key,
            sha256_checksum,
            byte_size,
            row_count,
            aggregation_rule,
            excluded_columns,
            included_columns,
            include_unbid_rows,
            multi_sheet,
            data_snapshot,
            created_by,
            started_at,
            completed_at
        )
        VALUES (
            $1, $2, $3, $4, $5, $6, 'COMPLETED', $7, $8, $9, $10, $11, $12, $13,
            $14, $15, $16, $17, $18, $19, NOW(), NOW()
        )
        RETURNING id
        "#,
    )
    .bind(auction_id)
    .bind(auction_batch_id)
    .bind(import_id)
    .bind(customer_id)
    .bind(export_type)
    .bind(format)
    .bind(filename)
    .bind(original_filename_stem)
    .bind(storage_key)
    .bind(sha256_checksum)
    .bind(byte_size)
    .bind(row_count)
    .bind(aggregation_rule)
    .bind(excluded_columns)
    .bind(included_columns)
    .bind(include_unbid_rows)
    .bind(multi_sheet)
    .bind(data_snapshot)
    .bind(created_by)
    .fetch_one(&mut **tx)
    .await?;

    Ok(id)
}

/// Bulk-insert immutable `highest_bid_snapshots` rows tied to an aggregated export.
pub async fn insert_highest_bid_snapshots_in_tx(
    tx: &mut DbTransaction<'_>,
    export_id: Uuid,
    snapshots: &[HighestBidSnapshotDraft],
) -> AppResult<()> {
    if snapshots.is_empty() {
        return Ok(());
    }

    // Batch in chunks of 250 rows to stay well under PostgreSQL's 65,535 bind parameter limit
    for chunk in snapshots.chunks(250) {
        let mut qb = QueryBuilder::<Postgres>::new(
            r#"
            INSERT INTO highest_bid_snapshots (
                export_id,
                auction_id,
                import_id,
                auction_item_id,
                source_item_id,
                original_filename,
                worksheet_name,
                quantity,
                winning_bid_item_id,
                winning_customer_id,
                winning_username,
                winning_unit_price,
                extended_total,
                deduction_amount,
                deduction_scope,
                adjusted_unit_price,
                adjusted_extended_total,
                bid_count,
                runner_up_price,
                has_tie,
                row_snapshot
            )
            "#,
        );

        qb.push_values(chunk, |mut b, snap| {
            b.push_bind(export_id)
                .push_bind(snap.auction_id)
                .push_bind(snap.import_id)
                .push_bind(snap.auction_item_id)
                .push_bind(&snap.source_item_id)
                .push_bind(&snap.original_filename)
                .push_bind(&snap.worksheet_name)
                .push_bind(snap.quantity)
                .push_bind(snap.winning_bid_item_id)
                .push_bind(snap.winning_customer_id)
                .push_bind(&snap.winning_username)
                .push_bind(snap.winning_unit_price)
                .push_bind(snap.extended_total)
                .push_bind(snap.deduction_amount)
                .push_bind(&snap.deduction_scope)
                .push_bind(snap.adjusted_unit_price)
                .push_bind(snap.adjusted_extended_total)
                .push_bind(snap.bid_count)
                .push_bind(snap.runner_up_price)
                .push_bind(snap.has_tie)
                .push_bind(&snap.row_snapshot);
        });

        qb.build().execute(&mut **tx).await?;
    }

    Ok(())
}

const EXPORT_SELECT_COLUMNS: &str = r#"
    e.id,
    e.auction_id,
    a.title AS auction_title,
    a.reference_code AS auction_reference_code,
    e.auction_batch_id,
    e.import_id,
    orig.original_filename AS source_original_filename,
    e.customer_id,
    COALESCE(NULLIF(cbp.short_name, ''), NULLIF(cu.username, ''), split_part(cu.email, '@', 1)) AS customer_username,
    e.export_type,
    e.format,
    e.status,
    e.filename,
    e.original_filename_stem,
    e.storage_key,
    e.sha256_checksum,
    e.byte_size,
    e.row_count,
    e.aggregation_rule,
    e.excluded_columns,
    e.included_columns,
    e.include_unbid_rows,
    e.multi_sheet,
    e.data_snapshot,
    e.error_message,
    creator.email AS created_by_email,
    e.completed_at,
    e.created_at,
    (
        SELECT COUNT(*)::BIGINT
        FROM highest_bid_snapshots s
        WHERE s.export_id = e.id
    ) AS snapshot_count
"#;

/// Fetch a single export record by ID.
pub async fn find_export_by_id(pool: &DbPool, export_id: Uuid) -> AppResult<Option<ExportRecordRow>> {
    let sql = format!(
        r#"
        SELECT {EXPORT_SELECT_COLUMNS}
        FROM exports e
        JOIN auctions a ON a.id = e.auction_id
        LEFT JOIN imports imp ON imp.id = e.import_id
        LEFT JOIN original_files orig ON orig.id = imp.original_file_id
        LEFT JOIN users cu ON cu.id = e.customer_id
        LEFT JOIN bidder_profiles cbp ON cbp.customer_id = e.customer_id
        LEFT JOIN users creator ON creator.id = e.created_by
        WHERE e.id = $1
        "#
    );

    let row = sqlx::query_as::<_, ExportRecordRow>(&sql)
        .bind(export_id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

/// Paginated list of export history records.
pub async fn list_exports(
    pool: &DbPool,
    query: &ListExportsQuery,
    pagination: PaginationParams,
) -> AppResult<(Vec<ExportRecordRow>, u64)> {
    let mut count_qb = QueryBuilder::<Postgres>::new("SELECT COUNT(*)::BIGINT FROM exports e WHERE 1=1");
    if let Some(aid) = query.auction_id {
        count_qb.push(" AND e.auction_id = ");
        count_qb.push_bind(aid);
    }
    if let Some(et) = query.export_type {
        count_qb.push(" AND e.export_type = ");
        count_qb.push_bind(et.as_str());
    }
    if let Some(fmt) = query.format {
        count_qb.push(" AND e.format = ");
        count_qb.push_bind(fmt.as_str());
    }
    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut data_qb = QueryBuilder::<Postgres>::new(format!(
        r#"
        SELECT {EXPORT_SELECT_COLUMNS}
        FROM exports e
        JOIN auctions a ON a.id = e.auction_id
        LEFT JOIN imports imp ON imp.id = e.import_id
        LEFT JOIN original_files orig ON orig.id = imp.original_file_id
        LEFT JOIN users cu ON cu.id = e.customer_id
        LEFT JOIN bidder_profiles cbp ON cbp.customer_id = e.customer_id
        LEFT JOIN users creator ON creator.id = e.created_by
        WHERE 1=1
        "#
    ));
    if let Some(aid) = query.auction_id {
        data_qb.push(" AND e.auction_id = ");
        data_qb.push_bind(aid);
    }
    if let Some(et) = query.export_type {
        data_qb.push(" AND e.export_type = ");
        data_qb.push_bind(et.as_str());
    }
    if let Some(fmt) = query.format {
        data_qb.push(" AND e.format = ");
        data_qb.push_bind(fmt.as_str());
    }
    data_qb.push(" ORDER BY e.created_at DESC");
    data_qb.push(" LIMIT ");
    data_qb.push_bind(pagination.limit());
    data_qb.push(" OFFSET ");
    data_qb.push_bind(pagination.offset());

    let rows = data_qb
        .build_query_as::<ExportRecordRow>()
        .fetch_all(pool)
        .await?;
    Ok((rows, total.max(0) as u64))
}

/// Paginated list of immutable `highest_bid_snapshots` rows for an export.
pub async fn list_export_snapshots(
    pool: &DbPool,
    export_id: Uuid,
    query: &ListSnapshotsQuery,
    pagination: PaginationParams,
) -> AppResult<(Vec<HighestBidSnapshotRow>, u64)> {
    let mut count_qb = QueryBuilder::<Postgres>::new(
        "SELECT COUNT(*)::BIGINT FROM highest_bid_snapshots s WHERE s.export_id = ",
    );
    count_qb.push_bind(export_id);
    push_snapshot_filters(&mut count_qb, query);
    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut data_qb = QueryBuilder::<Postgres>::new(
        r#"
        SELECT
            id,
            export_id,
            auction_id,
            import_id,
            auction_item_id,
            source_item_id,
            original_filename,
            worksheet_name,
            quantity,
            winning_bid_item_id,
            winning_customer_id,
            winning_username,
            winning_unit_price,
            extended_total,
            deduction_amount,
            deduction_scope,
            adjusted_unit_price,
            adjusted_extended_total,
            bid_count,
            runner_up_price,
            has_tie,
            row_snapshot,
            created_at
        FROM highest_bid_snapshots s
        WHERE s.export_id = "#,
    );
    data_qb.push_bind(export_id);
    push_snapshot_filters(&mut data_qb, query);
    data_qb.push(" ORDER BY s.original_filename ASC, s.source_item_id ASC");
    data_qb.push(" LIMIT ");
    data_qb.push_bind(pagination.limit());
    data_qb.push(" OFFSET ");
    data_qb.push_bind(pagination.offset());

    let rows = data_qb
        .build_query_as::<HighestBidSnapshotRow>()
        .fetch_all(pool)
        .await?;
    Ok((rows, total.max(0) as u64))
}

/// Fetch all snapshot rows for one export (used for snapshot file download & Won-Bids matching).
pub async fn fetch_all_snapshots_for_export(
    pool: &DbPool,
    export_id: Uuid,
    winners_only: bool,
) -> AppResult<Vec<HighestBidSnapshotRow>> {
    let mut qb = QueryBuilder::<Postgres>::new(
        r#"
        SELECT
            id,
            export_id,
            auction_id,
            import_id,
            auction_item_id,
            source_item_id,
            original_filename,
            worksheet_name,
            quantity,
            winning_bid_item_id,
            winning_customer_id,
            winning_username,
            winning_unit_price,
            extended_total,
            deduction_amount,
            deduction_scope,
            adjusted_unit_price,
            adjusted_extended_total,
            bid_count,
            runner_up_price,
            has_tie,
            row_snapshot,
            created_at
        FROM highest_bid_snapshots
        WHERE export_id = "#,
    );
    qb.push_bind(export_id);
    if winners_only {
        qb.push(" AND winning_customer_id IS NOT NULL");
    }
    qb.push(" ORDER BY original_filename ASC, source_item_id ASC");

    let rows = qb
        .build_query_as::<HighestBidSnapshotRow>()
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

/// Fetch the most recent `highest_bid_snapshots` record per `Listing Id` across an auction,
/// preferring files made for submission over internal reports
/// (used when Verizon returns Won Bids without specifying a single export ID).
pub async fn fetch_latest_snapshots_for_auction(
    pool: &DbPool,
    auction_id: Uuid,
) -> AppResult<Vec<HighestBidSnapshotRow>> {
    let rows = sqlx::query_as::<_, HighestBidSnapshotRow>(
        r#"
        SELECT DISTINCT ON (s.auction_item_id)
            s.id,
            s.export_id,
            s.auction_id,
            s.import_id,
            s.auction_item_id,
            s.source_item_id,
            s.original_filename,
            s.worksheet_name,
            s.quantity,
            s.winning_bid_item_id,
            s.winning_customer_id,
            s.winning_username,
            s.winning_unit_price,
            s.extended_total,
            s.deduction_amount,
            s.deduction_scope,
            s.adjusted_unit_price,
            s.adjusted_extended_total,
            s.bid_count,
            s.runner_up_price,
            s.has_tie,
            s.row_snapshot,
            s.created_at
        FROM highest_bid_snapshots s
        JOIN exports e ON e.id = s.export_id
        WHERE s.auction_id = $1
        ORDER BY
            s.auction_item_id,
            (e.export_type IN ('wess_submission', 'verizon_sheet')) DESC,
            s.created_at DESC
        "#,
    )
    .bind(auction_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

fn push_snapshot_filters(qb: &mut QueryBuilder<'_, Postgres>, query: &ListSnapshotsQuery) {
    if query.winners_only.unwrap_or(false) {
        qb.push(" AND s.winning_customer_id IS NOT NULL");
    }
    if let Some(search) = query.search.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{}%", escape_like(search));
        qb.push(" AND (s.source_item_id ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR COALESCE(s.winning_username, '') ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR s.original_filename ILIKE ");
        qb.push_bind(pattern.clone());
        qb.push(" ESCAPE '\\' OR s.row_snapshot::TEXT ILIKE ");
        qb.push_bind(pattern);
        qb.push(" ESCAPE '\\')");
    }
}
