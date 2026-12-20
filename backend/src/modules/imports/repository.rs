use std::collections::HashSet;

use serde_json::Value;
use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;

use crate::config::database::{DbPool, DbTransaction};
use crate::shared::{AppResult, PaginationParams};

use super::dto::{ImportRowFilter, ListImportErrorsQuery, ListImportRowsQuery, ListImportsQuery};
use super::model::{
    ColumnMappingTemplateRow, ImportGridRow, ImportRowErrorRecord, ImportRowRecord,
};
use super::parser::{NormalizedItemDraft, ParsedSourceRow, RowErrorDraft, cell_map_to_json_value};

const IMPORT_SELECT_COLUMNS: &str = r#"
    imp.id,
    b.auction_id,
    a.title AS auction_title,
    a.status AS auction_status,
    imp.auction_batch_id,
    b.batch_name,
    b.status AS batch_status,
    imp.original_file_id,
    orig.original_filename,
    orig.content_type,
    orig.byte_size,
    orig.sha256_checksum,
    orig.storage_key,
    imp.status,
    imp.worksheet_name,
    imp.available_worksheets,
    imp.original_headers,
    imp.working_headers,
    imp.column_mapping,
    imp.duplicate_file_warning,
    imp.total_rows,
    imp.valid_rows,
    imp.error_rows,
    imp.validation_summary,
    imp.error_message,
    imp.started_at,
    imp.completed_at,
    (SELECT u.email FROM users u WHERE u.id = imp.confirmed_by) AS confirmed_by_email,
    imp.confirmed_at,
    (SELECT u.email FROM users u WHERE u.id = imp.created_by) AS created_by_email,
    imp.created_at,
    imp.updated_at
"#;

const IMPORT_FROM_JOIN: &str = r#"
    FROM imports imp
    INNER JOIN original_files orig ON orig.id = imp.original_file_id
    INNER JOIN auction_batches b ON b.id = imp.auction_batch_id
    INNER JOIN auctions a ON a.id = b.auction_id
"#;

fn escape_like_pattern(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' | '%' | '_' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            other => escaped.push(other),
        }
    }
    escaped
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BatchContextRow {
    pub batch_id: Uuid,
    pub auction_id: Uuid,
    pub auction_status: String,
    pub batch_status: String,
}

pub async fn find_batch_context_in_tx(
    tx: &mut DbTransaction<'_>,
    batch_id: Uuid,
) -> AppResult<Option<BatchContextRow>> {
    let row = sqlx::query_as::<_, BatchContextRow>(
        r#"
        SELECT
            b.id AS batch_id,
            b.auction_id,
            a.status AS auction_status,
            b.status AS batch_status
        FROM auction_batches b
        INNER JOIN auctions a ON a.id = b.auction_id
        WHERE b.id = $1
        FOR UPDATE OF b, a
        "#,
    )
    .bind(batch_id)
    .fetch_optional(&mut **tx)
    .await?;

    Ok(row)
}

pub async fn checksum_exists_for_auction_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    sha256_checksum: &str,
) -> AppResult<bool> {
    let exists: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM original_files orig
            INNER JOIN auction_batches b ON b.id = orig.auction_batch_id
            WHERE b.auction_id = $1
              AND orig.file_purpose = 'auction_import'
              AND orig.sha256_checksum = $2
        )
        "#,
    )
    .bind(auction_id)
    .bind(sha256_checksum)
    .fetch_one(&mut **tx)
    .await?;

    Ok(exists)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_original_file(
    tx: &mut DbTransaction<'_>,
    auction_batch_id: Uuid,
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
        VALUES ($1, 'auction_import', $2, $3, $4, $5, $6, $7)
        RETURNING id
        "#,
    )
    .bind(auction_batch_id)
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

#[allow(clippy::too_many_arguments)]
pub async fn insert_import(
    tx: &mut DbTransaction<'_>,
    auction_batch_id: Uuid,
    original_file_id: Uuid,
    worksheet_name: &str,
    available_worksheets: &Value,
    original_headers: &Value,
    working_headers: &Value,
    column_mapping: &Value,
    duplicate_file_warning: bool,
    created_by: Uuid,
) -> AppResult<Uuid> {
    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO imports (
            auction_batch_id,
            original_file_id,
            status,
            worksheet_name,
            available_worksheets,
            original_headers,
            working_headers,
            column_mapping,
            duplicate_file_warning,
            started_at,
            created_by
        )
        VALUES ($1, $2, 'PROCESSING', $3, $4, $5, $6, $7, $8, NOW(), $9)
        RETURNING id
        "#,
    )
    .bind(auction_batch_id)
    .bind(original_file_id)
    .bind(worksheet_name)
    .bind(available_worksheets)
    .bind(original_headers)
    .bind(working_headers)
    .bind(column_mapping)
    .bind(duplicate_file_warning)
    .bind(created_by)
    .fetch_one(&mut **tx)
    .await?;

    Ok(id)
}

pub async fn replace_import_rows_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    rows: &[ParsedSourceRow],
) -> AppResult<()> {
    sqlx::query("DELETE FROM import_rows WHERE import_id = $1")
        .bind(import_id)
        .execute(&mut **tx)
        .await?;

    // Batch insert in chunks of 250 rows to keep PostgreSQL bind parameters well below limits
    for chunk in rows.chunks(250) {
        let mut qb = QueryBuilder::<Postgres>::new(
            "INSERT INTO import_rows (import_id, row_number, original_data, working_data, is_deleted, is_added, is_valid) ",
        );
        qb.push_values(chunk, |mut b, row| {
            let json_cells = cell_map_to_json_value(&row.cells);
            b.push_bind(import_id)
                .push_bind(row.row_number)
                .push_bind(json_cells.clone())
                .push_bind(json_cells)
                .push_bind(false)
                .push_bind(false)
                .push_bind(true);
        });
        qb.build().execute(&mut **tx).await?;
    }

    Ok(())
}

fn push_import_filters(qb: &mut QueryBuilder<'_, Postgres>, query: &ListImportsQuery) {
    if let Some(auction_id) = query.auction_id {
        qb.push(" AND b.auction_id = ");
        qb.push_bind(auction_id);
    }
    if let Some(batch_id) = query.auction_batch_id {
        qb.push(" AND imp.auction_batch_id = ");
        qb.push_bind(batch_id);
    }
    if let Some(status) = query.status {
        qb.push(" AND imp.status = ");
        qb.push_bind(status.as_str().to_string());
    }
    if let Some(raw_search) = query.search.as_deref() {
        let trimmed = raw_search.trim();
        if !trimmed.is_empty() {
            let pattern = format!("%{}%", escape_like_pattern(trimmed));
            qb.push(" AND (orig.original_filename ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(r" ESCAPE '\' OR a.title ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(r" ESCAPE '\' OR b.batch_name ILIKE ");
            qb.push_bind(pattern);
            qb.push(r" ESCAPE '\')");
        }
    }
}

pub async fn list_imports(
    pool: &DbPool,
    query: &ListImportsQuery,
    pagination: &PaginationParams,
) -> AppResult<(Vec<ImportRowRecord>, u64)> {
    let mut count_qb = QueryBuilder::<Postgres>::new("SELECT COUNT(*)::BIGINT ");
    count_qb.push(IMPORT_FROM_JOIN);
    count_qb.push(" WHERE 1 = 1");
    push_import_filters(&mut count_qb, query);
    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut data_qb = QueryBuilder::<Postgres>::new("SELECT ");
    data_qb.push(IMPORT_SELECT_COLUMNS);
    data_qb.push(IMPORT_FROM_JOIN);
    data_qb.push(" WHERE 1 = 1");
    push_import_filters(&mut data_qb, query);
    data_qb.push(" ORDER BY imp.created_at DESC LIMIT ");
    data_qb.push_bind(pagination.limit());
    data_qb.push(" OFFSET ");
    data_qb.push_bind(pagination.offset());

    let rows: Vec<ImportRowRecord> = data_qb.build_query_as().fetch_all(pool).await?;
    Ok((rows, u64::try_from(total.max(0)).unwrap_or(0)))
}

pub async fn find_import_by_id(
    pool: &DbPool,
    import_id: Uuid,
) -> AppResult<Option<ImportRowRecord>> {
    let sql = format!("SELECT {IMPORT_SELECT_COLUMNS} {IMPORT_FROM_JOIN} WHERE imp.id = $1 LIMIT 1");
    let row = sqlx::query_as::<_, ImportRowRecord>(&sql)
        .bind(import_id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

pub async fn find_import_by_id_for_update(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
) -> AppResult<Option<ImportRowRecord>> {
    let sql = format!(
        "SELECT {IMPORT_SELECT_COLUMNS} {IMPORT_FROM_JOIN} WHERE imp.id = $1 FOR UPDATE OF imp"
    );
    let row = sqlx::query_as::<_, ImportRowRecord>(&sql)
        .bind(import_id)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(row)
}

pub async fn delete_import_in_tx(tx: &mut DbTransaction<'_>, import_id: Uuid) -> AppResult<u64> {
    let res = sqlx::query("DELETE FROM imports WHERE id = $1")
        .bind(import_id)
        .execute(&mut **tx)
        .await?;
    Ok(res.rows_affected())
}

pub async fn list_all_import_rows_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
) -> AppResult<Vec<ImportGridRow>> {
    let rows = sqlx::query_as::<_, ImportGridRow>(
        r#"
        SELECT id, import_id, row_number, original_data, working_data, is_deleted, is_added, is_valid, created_at, updated_at
        FROM import_rows
        WHERE import_id = $1
        ORDER BY row_number ASC
        "#,
    )
    .bind(import_id)
    .fetch_all(&mut **tx)
    .await?;

    Ok(rows)
}

pub async fn list_all_import_rows(
    pool: &DbPool,
    import_id: Uuid,
) -> AppResult<Vec<ImportGridRow>> {
    let rows = sqlx::query_as::<_, ImportGridRow>(
        r#"
        SELECT id, import_id, row_number, original_data, working_data, is_deleted, is_added, is_valid, created_at, updated_at
        FROM import_rows
        WHERE import_id = $1
        ORDER BY row_number ASC
        "#,
    )
    .bind(import_id)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

fn push_grid_row_filters(qb: &mut QueryBuilder<'_, Postgres>, query: &ListImportRowsQuery) {
    match query.filter.unwrap_or_default() {
        ImportRowFilter::All => {
            qb.push(" AND is_deleted = FALSE");
        }
        ImportRowFilter::Valid => {
            qb.push(" AND is_deleted = FALSE AND is_valid = TRUE");
        }
        ImportRowFilter::Errors => {
            qb.push(" AND is_deleted = FALSE AND is_valid = FALSE");
        }
        ImportRowFilter::Edited => {
            qb.push(" AND is_deleted = FALSE AND (is_added = TRUE OR working_data <> original_data)");
        }
        ImportRowFilter::Deleted => {
            qb.push(" AND is_deleted = TRUE");
        }
    }

    if let Some(raw_search) = query.search.as_deref() {
        let trimmed = raw_search.trim();
        if !trimmed.is_empty() {
            let pattern = format!("%{}%", escape_like_pattern(trimmed));
            qb.push(" AND working_data::TEXT ILIKE ");
            qb.push_bind(pattern);
            qb.push(r" ESCAPE '\'");
        }
    }
}

pub async fn list_import_rows_paginated(
    pool: &DbPool,
    import_id: Uuid,
    query: &ListImportRowsQuery,
    pagination: &PaginationParams,
) -> AppResult<(Vec<ImportGridRow>, u64)> {
    let mut count_qb =
        QueryBuilder::<Postgres>::new("SELECT COUNT(*)::BIGINT FROM import_rows WHERE import_id = ");
    count_qb.push_bind(import_id);
    push_grid_row_filters(&mut count_qb, query);
    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut data_qb = QueryBuilder::<Postgres>::new(
        "SELECT id, import_id, row_number, original_data, working_data, is_deleted, is_added, is_valid, created_at, updated_at FROM import_rows WHERE import_id = ",
    );
    data_qb.push_bind(import_id);
    push_grid_row_filters(&mut data_qb, query);
    data_qb.push(" ORDER BY row_number ASC LIMIT ");
    data_qb.push_bind(pagination.limit());
    data_qb.push(" OFFSET ");
    data_qb.push_bind(pagination.offset());

    let rows: Vec<ImportGridRow> = data_qb.build_query_as().fetch_all(pool).await?;
    Ok((rows, u64::try_from(total.max(0)).unwrap_or(0)))
}

pub async fn list_errors_for_row_numbers(
    pool: &DbPool,
    import_id: Uuid,
    row_numbers: &[i32],
) -> AppResult<Vec<ImportRowErrorRecord>> {
    if row_numbers.is_empty() {
        return Ok(Vec::new());
    }

    let rows = sqlx::query_as::<_, ImportRowErrorRecord>(
        r#"
        SELECT id, import_id, row_number, source_item_id, column_name, error_code, error_message, raw_value, created_at
        FROM import_row_errors
        WHERE import_id = $1
          AND row_number = ANY($2)
        ORDER BY row_number ASC, id ASC
        "#,
    )
    .bind(import_id)
    .bind(row_numbers)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

pub async fn find_import_row_for_update(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    row_id: Uuid,
) -> AppResult<Option<ImportGridRow>> {
    let row = sqlx::query_as::<_, ImportGridRow>(
        r#"
        SELECT id, import_id, row_number, original_data, working_data, is_deleted, is_added, is_valid, created_at, updated_at
        FROM import_rows
        WHERE import_id = $1 AND id = $2
        FOR UPDATE
        "#,
    )
    .bind(import_id)
    .bind(row_id)
    .fetch_optional(&mut **tx)
    .await?;

    Ok(row)
}

pub async fn insert_single_import_row_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    working_data: &Value,
) -> AppResult<ImportGridRow> {
    let next_row_number: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(row_number), 0) + 1 FROM import_rows WHERE import_id = $1",
    )
    .bind(import_id)
    .fetch_one(&mut **tx)
    .await?;

    let row = sqlx::query_as::<_, ImportGridRow>(
        r#"
        INSERT INTO import_rows (import_id, row_number, original_data, working_data, is_deleted, is_added, is_valid)
        VALUES ($1, $2, '{}'::jsonb, $3, FALSE, TRUE, TRUE)
        RETURNING id, import_id, row_number, original_data, working_data, is_deleted, is_added, is_valid, created_at, updated_at
        "#,
    )
    .bind(import_id)
    .bind(next_row_number)
    .bind(working_data)
    .fetch_one(&mut **tx)
    .await?;

    Ok(row)
}

pub async fn update_import_row_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    row_id: Uuid,
    working_data: &Value,
    is_deleted: bool,
) -> AppResult<()> {
    sqlx::query(
        r#"
        UPDATE import_rows
        SET working_data = $3,
            is_deleted = $4
        WHERE import_id = $1 AND id = $2
        "#,
    )
    .bind(import_id)
    .bind(row_id)
    .bind(working_data)
    .bind(is_deleted)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn add_column_value_to_rows_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    column_name: &str,
    default_value: &str,
) -> AppResult<()> {
    let patch = serde_json::json!({ column_name: default_value });
    sqlx::query(
        r#"
        UPDATE import_rows
        SET working_data = working_data || $2::jsonb
        WHERE import_id = $1
        "#,
    )
    .bind(import_id)
    .bind(patch)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn rename_column_in_rows_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    old_name: &str,
    new_name: &str,
) -> AppResult<()> {
    sqlx::query(
        r#"
        UPDATE import_rows
        SET working_data = (working_data - $2::TEXT) || jsonb_build_object($3::TEXT, COALESCE(working_data ->> $2::TEXT, ''))
        WHERE import_id = $1
        "#,
    )
    .bind(import_id)
    .bind(old_name)
    .bind(new_name)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn delete_column_from_rows_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    column_name: &str,
) -> AppResult<()> {
    sqlx::query(
        r#"
        UPDATE import_rows
        SET working_data = working_data - $2::TEXT
        WHERE import_id = $1
        "#,
    )
    .bind(import_id)
    .bind(column_name)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn reset_import_rows_to_original_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
) -> AppResult<()> {
    sqlx::query("DELETE FROM import_rows WHERE import_id = $1 AND is_added = TRUE")
        .bind(import_id)
        .execute(&mut **tx)
        .await?;

    sqlx::query(
        r#"
        UPDATE import_rows
        SET working_data = original_data,
            is_deleted = FALSE
        WHERE import_id = $1
        "#,
    )
    .bind(import_id)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn update_import_headers_and_mapping_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    working_headers: &Value,
    column_mapping: &Value,
) -> AppResult<()> {
    sqlx::query(
        r#"
        UPDATE imports
        SET working_headers = $2,
            column_mapping = $3
        WHERE id = $1
        "#,
    )
    .bind(import_id)
    .bind(working_headers)
    .bind(column_mapping)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn update_import_worksheet_metadata_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    worksheet_name: &str,
    original_headers: &Value,
    working_headers: &Value,
    column_mapping: &Value,
) -> AppResult<()> {
    sqlx::query(
        r#"
        UPDATE imports
        SET worksheet_name = $2,
            original_headers = $3,
            working_headers = $4,
            column_mapping = $5
        WHERE id = $1
        "#,
    )
    .bind(import_id)
    .bind(worksheet_name)
    .bind(original_headers)
    .bind(working_headers)
    .bind(column_mapping)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn fetch_existing_batch_item_ids_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_batch_id: Uuid,
) -> AppResult<HashSet<String>> {
    let ids: Vec<String> = sqlx::query_scalar(
        "SELECT LOWER(source_item_id) FROM auction_items WHERE auction_batch_id = $1",
    )
    .bind(auction_batch_id)
    .fetch_all(&mut **tx)
    .await?;

    Ok(ids.into_iter().collect())
}

pub async fn replace_import_errors_and_validity_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    errors: &[RowErrorDraft],
    row_validity: &[(Uuid, bool)],
    total_rows: i32,
    valid_rows: i32,
    error_rows: i32,
    validation_summary: &Value,
) -> AppResult<()> {
    sqlx::query("DELETE FROM import_row_errors WHERE import_id = $1")
        .bind(import_id)
        .execute(&mut **tx)
        .await?;

    for chunk in errors.chunks(250) {
        let mut qb = QueryBuilder::<Postgres>::new(
            "INSERT INTO import_row_errors (import_id, row_number, source_item_id, column_name, error_code, error_message, raw_value) ",
        );
        qb.push_values(chunk, |mut b, err| {
            b.push_bind(import_id)
                .push_bind(err.row_number)
                .push_bind(&err.source_item_id)
                .push_bind(&err.column_name)
                .push_bind(&err.error_code)
                .push_bind(&err.error_message)
                .push_bind(&err.raw_value);
        });
        qb.build().execute(&mut **tx).await?;
    }

    let invalid_ids: Vec<Uuid> = row_validity
        .iter()
        .filter_map(|(id, valid)| (!valid).then_some(*id))
        .collect();

    sqlx::query("UPDATE import_rows SET is_valid = TRUE WHERE import_id = $1")
        .bind(import_id)
        .execute(&mut **tx)
        .await?;

    if !invalid_ids.is_empty() {
        sqlx::query(
            "UPDATE import_rows SET is_valid = FALSE WHERE import_id = $1 AND id = ANY($2)",
        )
        .bind(import_id)
        .bind(&invalid_ids)
        .execute(&mut **tx)
        .await?;
    }

    sqlx::query(
        r#"
        UPDATE imports
        SET status = 'READY_FOR_REVIEW',
            total_rows = $2,
            valid_rows = $3,
            error_rows = $4,
            validation_summary = $5,
            error_message = NULL,
            completed_at = COALESCE(completed_at, NOW())
        WHERE id = $1
        "#,
    )
    .bind(import_id)
    .bind(total_rows)
    .bind(valid_rows)
    .bind(error_rows)
    .bind(validation_summary)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn insert_confirmed_items_and_attributes_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    auction_batch_id: Uuid,
    import_id: Uuid,
    items: &[NormalizedItemDraft],
    availability_status: &str,
) -> AppResult<u64> {
    let max_existing_row: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(source_row_number), 0) FROM auction_items WHERE auction_batch_id = $1",
    )
    .bind(auction_batch_id)
    .fetch_one(&mut **tx)
    .await?;

    let mut inserted_count = 0_u64;

    for item in items {
        let source_row_number = max_existing_row + item.row_number;
        let item_id: Uuid = sqlx::query_scalar(
            r#"
            INSERT INTO auction_items (
                auction_id,
                auction_batch_id,
                import_id,
                source_item_id,
                source_row_number,
                model,
                category,
                grade,
                condition,
                description,
                quantity,
                reference_price,
                availability_status,
                raw_row_data
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            RETURNING id
            "#,
        )
        .bind(auction_id)
        .bind(auction_batch_id)
        .bind(import_id)
        .bind(&item.source_item_id)
        .bind(source_row_number)
        .bind(&item.model)
        .bind(&item.category)
        .bind(&item.grade)
        .bind(&item.condition)
        .bind(&item.description)
        .bind(item.quantity)
        .bind(item.reference_price)
        .bind(availability_status)
        .bind(&item.raw_row_data)
        .fetch_one(&mut **tx)
        .await?;

        if !item.attributes.is_empty() {
            let mut attr_qb = QueryBuilder::<Postgres>::new(
                "INSERT INTO item_attributes (auction_item_id, attribute_key, attribute_value) ",
            );
            attr_qb.push_values(&item.attributes, |mut b, (k, v)| {
                b.push_bind(item_id).push_bind(k).push_bind(v);
            });
            attr_qb.push(" ON CONFLICT (auction_item_id, attribute_key) DO UPDATE SET attribute_value = EXCLUDED.attribute_value");
            attr_qb.build().execute(&mut **tx).await?;
        }

        inserted_count += 1;
    }

    Ok(inserted_count)
}

pub async fn mark_import_published_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    confirmed_by: Uuid,
) -> AppResult<()> {
    sqlx::query(
        r#"
        UPDATE imports
        SET status = 'PUBLISHED',
            confirmed_by = $2,
            confirmed_at = NOW(),
            completed_at = NOW()
        WHERE id = $1
        "#,
    )
    .bind(import_id)
    .bind(confirmed_by)
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn promote_batch_status_after_import_in_tx(
    tx: &mut DbTransaction<'_>,
    batch_id: Uuid,
    publish_batch: bool,
) -> AppResult<bool> {
    if publish_batch {
        let res = sqlx::query(
            r#"
            UPDATE auction_batches
            SET status = 'published',
                published_at = COALESCE(published_at, NOW())
            WHERE id = $1
              AND status IN ('draft', 'ready_for_review')
            "#,
        )
        .bind(batch_id)
        .execute(&mut **tx)
        .await?;
        return Ok(res.rows_affected() > 0);
    }

    sqlx::query(
        r#"
        UPDATE auction_batches
        SET status = 'ready_for_review'
        WHERE id = $1
          AND status = 'draft'
        "#,
    )
    .bind(batch_id)
    .execute(&mut **tx)
    .await?;

    Ok(false)
}

pub async fn list_import_errors_paginated(
    pool: &DbPool,
    import_id: Uuid,
    query: &ListImportErrorsQuery,
    pagination: &PaginationParams,
) -> AppResult<(Vec<ImportRowErrorRecord>, u64)> {
    let mut count_qb = QueryBuilder::<Postgres>::new(
        "SELECT COUNT(*)::BIGINT FROM import_row_errors WHERE import_id = ",
    );
    count_qb.push_bind(import_id);
    if let Some(ref code) = query.error_code {
        if !code.trim().is_empty() {
            count_qb.push(" AND error_code = ");
            count_qb.push_bind(code.trim().to_ascii_uppercase());
        }
    }
    if let Some(row_num) = query.row_number {
        count_qb.push(" AND row_number = ");
        count_qb.push_bind(row_num);
    }
    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut data_qb = QueryBuilder::<Postgres>::new(
        "SELECT id, import_id, row_number, source_item_id, column_name, error_code, error_message, raw_value, created_at FROM import_row_errors WHERE import_id = ",
    );
    data_qb.push_bind(import_id);
    if let Some(ref code) = query.error_code {
        if !code.trim().is_empty() {
            data_qb.push(" AND error_code = ");
            data_qb.push_bind(code.trim().to_ascii_uppercase());
        }
    }
    if let Some(row_num) = query.row_number {
        data_qb.push(" AND row_number = ");
        data_qb.push_bind(row_num);
    }
    data_qb.push(" ORDER BY row_number ASC, id ASC LIMIT ");
    data_qb.push_bind(pagination.limit());
    data_qb.push(" OFFSET ");
    data_qb.push_bind(pagination.offset());

    let rows: Vec<ImportRowErrorRecord> = data_qb.build_query_as().fetch_all(pool).await?;
    Ok((rows, u64::try_from(total.max(0)).unwrap_or(0)))
}

pub async fn list_all_import_errors(
    pool: &DbPool,
    import_id: Uuid,
) -> AppResult<Vec<ImportRowErrorRecord>> {
    let rows = sqlx::query_as::<_, ImportRowErrorRecord>(
        r#"
        SELECT id, import_id, row_number, source_item_id, column_name, error_code, error_message, raw_value, created_at
        FROM import_row_errors
        WHERE import_id = $1
        ORDER BY row_number ASC, id ASC
        "#,
    )
    .bind(import_id)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

pub async fn list_mapping_templates(pool: &DbPool) -> AppResult<Vec<ColumnMappingTemplateRow>> {
    let rows = sqlx::query_as::<_, ColumnMappingTemplateRow>(
        r#"
        SELECT
            m.id,
            m.name,
            m.description,
            m.worksheet_name,
            m.mapping,
            m.is_default,
            (SELECT u.email FROM users u WHERE u.id = m.created_by) AS created_by_email,
            m.created_at,
            m.updated_at
        FROM import_column_mappings m
        ORDER BY m.is_default DESC, LOWER(m.name) ASC
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

pub async fn insert_mapping_template(
    tx: &mut DbTransaction<'_>,
    name: &str,
    description: Option<&str>,
    worksheet_name: Option<&str>,
    mapping: &Value,
    is_default: bool,
    created_by: Uuid,
) -> AppResult<Uuid> {
    if is_default {
        sqlx::query("UPDATE import_column_mappings SET is_default = FALSE WHERE is_default = TRUE")
            .execute(&mut **tx)
            .await?;
    }

    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO import_column_mappings (name, description, worksheet_name, mapping, is_default, created_by)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id
        "#,
    )
    .bind(name)
    .bind(description)
    .bind(worksheet_name)
    .bind(mapping)
    .bind(is_default)
    .bind(created_by)
    .fetch_one(&mut **tx)
    .await?;

    Ok(id)
}

pub async fn mapping_template_name_exists_in_tx(
    tx: &mut DbTransaction<'_>,
    name: &str,
) -> AppResult<bool> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM import_column_mappings WHERE LOWER(name) = LOWER($1))",
    )
    .bind(name)
    .fetch_one(&mut **tx)
    .await?;
    Ok(exists)
}

pub async fn delete_mapping_template(pool: &DbPool, template_id: Uuid) -> AppResult<u64> {
    let res = sqlx::query("DELETE FROM import_column_mappings WHERE id = $1")
        .bind(template_id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected())
}
