use rust_decimal::Decimal;
use sqlx::{Postgres, QueryBuilder};
use uuid::Uuid;

use crate::config::database::{DbPool, DbTransaction};
use crate::modules::auth::AuthenticatedUser;
use crate::shared::{AppResult, PaginationParams};

use super::dto::{InventorySortBy, ListInventoryItemsQuery, SortDir};
use super::model::{BatchFacetRow, InventoryItemRow, ItemAttributeRow, ItemAvailabilityStatus};

const ITEM_SELECT_COLUMNS: &str = r#"
    i.id,
    i.auction_id,
    a.title AS auction_title,
    a.status AS auction_status,
    a.access_scope AS auction_access_scope,
    i.auction_batch_id,
    b.batch_name,
    b.status AS batch_status,
    i.import_id,
    i.source_item_id,
    i.source_row_number,
    i.model,
    i.category,
    i.grade,
    i.condition,
    i.description,
    i.quantity,
    i.reference_price,
    i.availability_status,
    i.raw_row_data,
    i.created_at,
    i.updated_at
"#;

const ITEM_FROM_JOIN: &str = r#"
    FROM auction_items i
    INNER JOIN auction_batches b ON b.id = i.auction_batch_id
    INNER JOIN auctions a ON a.id = i.auction_id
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

fn push_item_filters(
    qb: &mut QueryBuilder<'_, Postgres>,
    auth: &AuthenticatedUser,
    query: &ListInventoryItemsQuery,
) {
    if auth.is_customer() {
        qb.push(" AND i.availability_status IN ('published', 'closed')");
        qb.push(" AND b.status IN ('published', 'closed')");
        if let Some(status) = query.availability_status {
            if matches!(
                status,
                ItemAvailabilityStatus::Published | ItemAvailabilityStatus::Closed
            ) {
                qb.push(" AND i.availability_status = ");
                qb.push_bind(status.as_str().to_string());
            } else {
                qb.push(" AND 1 = 0");
            }
        }
    } else if let Some(status) = query.availability_status {
        qb.push(" AND i.availability_status = ");
        qb.push_bind(status.as_str().to_string());
    }

    if let Some(batch_id) = query.auction_batch_id {
        qb.push(" AND i.auction_batch_id = ");
        qb.push_bind(batch_id);
    }

    if let Some(ref grade) = query.grade {
        let trimmed = grade.trim();
        if !trimmed.is_empty() {
            qb.push(" AND LOWER(COALESCE(i.grade, '')) = LOWER(");
            qb.push_bind(trimmed.to_string());
            qb.push(")");
        }
    }

    if let Some(ref category) = query.category {
        let trimmed = category.trim();
        if !trimmed.is_empty() {
            qb.push(" AND LOWER(COALESCE(i.category, '')) = LOWER(");
            qb.push_bind(trimmed.to_string());
            qb.push(")");
        }
    }

    if let Some(ref condition) = query.condition {
        let trimmed = condition.trim();
        if !trimmed.is_empty() {
            qb.push(" AND LOWER(COALESCE(i.condition, '')) = LOWER(");
            qb.push_bind(trimmed.to_string());
            qb.push(")");
        }
    }

    if let Some(raw_search) = query.search.as_deref() {
        let trimmed = raw_search.trim();
        if !trimmed.is_empty() {
            let pattern = format!("%{}%", escape_like_pattern(trimmed));
            qb.push(" AND (i.source_item_id ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(r" ESCAPE '\' OR COALESCE(i.model, '') ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(r" ESCAPE '\' OR COALESCE(i.description, '') ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(r" ESCAPE '\' OR COALESCE(i.category, '') ILIKE ");
            qb.push_bind(pattern.clone());
            qb.push(r" ESCAPE '\' OR COALESCE(i.grade, '') ILIKE ");
            qb.push_bind(pattern);
            qb.push(r" ESCAPE '\')");
        }
    }
}

pub async fn list_auction_items(
    pool: &DbPool,
    auction_id: Uuid,
    auth: &AuthenticatedUser,
    query: &ListInventoryItemsQuery,
    pagination: &PaginationParams,
) -> AppResult<(Vec<InventoryItemRow>, u64)> {
    let mut count_qb = QueryBuilder::<Postgres>::new("SELECT COUNT(*)::BIGINT ");
    count_qb.push(ITEM_FROM_JOIN);
    count_qb.push(" WHERE i.auction_id = ");
    count_qb.push_bind(auction_id);
    push_item_filters(&mut count_qb, auth, query);
    let total: i64 = count_qb.build_query_scalar().fetch_one(pool).await?;

    let mut data_qb = QueryBuilder::<Postgres>::new("SELECT ");
    data_qb.push(ITEM_SELECT_COLUMNS);
    data_qb.push(ITEM_FROM_JOIN);
    data_qb.push(" WHERE i.auction_id = ");
    data_qb.push_bind(auction_id);
    push_item_filters(&mut data_qb, auth, query);

    let sort_col = match query.sort_by.unwrap_or_default() {
        InventorySortBy::SourceRowNumber => "i.source_row_number",
        InventorySortBy::SourceItemId => "LOWER(i.source_item_id)",
        InventorySortBy::Model => "LOWER(COALESCE(i.model, ''))",
        InventorySortBy::Grade => "LOWER(COALESCE(i.grade, ''))",
        InventorySortBy::Quantity => "i.quantity",
        InventorySortBy::ReferencePrice => "i.reference_price",
        InventorySortBy::CreatedAt => "i.created_at",
    };
    let sort_dir = match query.sort_dir.unwrap_or_default() {
        SortDir::Asc => "ASC NULLS LAST",
        SortDir::Desc => "DESC NULLS LAST",
    };

    data_qb.push(" ORDER BY ");
    data_qb.push(sort_col);
    data_qb.push(" ");
    data_qb.push(sort_dir);
    data_qb.push(", i.id ASC LIMIT ");
    data_qb.push_bind(pagination.limit());
    data_qb.push(" OFFSET ");
    data_qb.push_bind(pagination.offset());

    let rows: Vec<InventoryItemRow> = data_qb.build_query_as().fetch_all(pool).await?;
    Ok((rows, u64::try_from(total.max(0)).unwrap_or(0)))
}

pub async fn fetch_distinct_column_values(
    pool: &DbPool,
    auction_id: Uuid,
    column: &'static str,
    customer_only_visible: bool,
) -> AppResult<Vec<String>> {
    let sql = if customer_only_visible {
        format!(
            r#"
            SELECT DISTINCT i.{column}
            FROM auction_items i
            INNER JOIN auction_batches b ON b.id = i.auction_batch_id
            WHERE i.auction_id = $1
              AND i.{column} IS NOT NULL
              AND TRIM(i.{column}) <> ''
              AND i.availability_status IN ('published', 'closed')
              AND b.status IN ('published', 'closed')
            ORDER BY i.{column} ASC
            "#
        )
    } else {
        format!(
            r#"
            SELECT DISTINCT i.{column}
            FROM auction_items i
            WHERE i.auction_id = $1
              AND i.{column} IS NOT NULL
              AND TRIM(i.{column}) <> ''
            ORDER BY i.{column} ASC
            "#
        )
    };

    let values: Vec<String> = sqlx::query_scalar(&sql)
        .bind(auction_id)
        .fetch_all(pool)
        .await?;
    Ok(values)
}

pub async fn fetch_batch_facets(
    pool: &DbPool,
    auction_id: Uuid,
    customer_only_visible: bool,
) -> AppResult<Vec<BatchFacetRow>> {
    let sql = if customer_only_visible {
        r#"
        SELECT
            b.id,
            b.batch_name,
            b.status,
            COUNT(i.id)::BIGINT AS item_count
        FROM auction_batches b
        LEFT JOIN auction_items i
          ON i.auction_batch_id = b.id
         AND i.availability_status IN ('published', 'closed')
        WHERE b.auction_id = $1
          AND b.status IN ('published', 'closed')
        GROUP BY b.id, b.batch_name, b.status, b.batch_date, b.created_at
        ORDER BY b.batch_date DESC NULLS LAST, b.created_at DESC
        "#
    } else {
        r#"
        SELECT
            b.id,
            b.batch_name,
            b.status,
            COUNT(i.id)::BIGINT AS item_count
        FROM auction_batches b
        LEFT JOIN auction_items i ON i.auction_batch_id = b.id
        WHERE b.auction_id = $1
        GROUP BY b.id, b.batch_name, b.status, b.batch_date, b.created_at
        ORDER BY b.batch_date DESC NULLS LAST, b.created_at DESC
        "#
    };

    let rows = sqlx::query_as::<_, BatchFacetRow>(sql)
        .bind(auction_id)
        .fetch_all(pool)
        .await?;
    Ok(rows)
}

pub async fn find_item_by_id(pool: &DbPool, item_id: Uuid) -> AppResult<Option<InventoryItemRow>> {
    let sql = format!("SELECT {ITEM_SELECT_COLUMNS} {ITEM_FROM_JOIN} WHERE i.id = $1 LIMIT 1");
    let row = sqlx::query_as::<_, InventoryItemRow>(&sql)
        .bind(item_id)
        .fetch_optional(pool)
        .await?;
    Ok(row)
}

pub async fn find_item_by_id_for_update(
    tx: &mut DbTransaction<'_>,
    item_id: Uuid,
) -> AppResult<Option<InventoryItemRow>> {
    let sql =
        format!("SELECT {ITEM_SELECT_COLUMNS} {ITEM_FROM_JOIN} WHERE i.id = $1 FOR UPDATE OF i");
    let row = sqlx::query_as::<_, InventoryItemRow>(&sql)
        .bind(item_id)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(row)
}

pub async fn list_item_attributes(
    pool: &DbPool,
    item_id: Uuid,
) -> AppResult<Vec<ItemAttributeRow>> {
    let rows = sqlx::query_as::<_, ItemAttributeRow>(
        r#"
        SELECT auction_item_id, attribute_key, attribute_value
        FROM item_attributes
        WHERE auction_item_id = $1
        ORDER BY LOWER(attribute_key) ASC
        "#,
    )
    .bind(item_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[allow(clippy::too_many_arguments)]
pub async fn update_item_in_tx(
    tx: &mut DbTransaction<'_>,
    item_id: Uuid,
    model: Option<&str>,
    category: Option<&str>,
    grade: Option<&str>,
    condition: Option<&str>,
    description: Option<&str>,
    quantity: i32,
    reference_price: Option<Decimal>,
    availability_status: ItemAvailabilityStatus,
) -> AppResult<()> {
    sqlx::query(
        r#"
        UPDATE auction_items
        SET model = $2,
            category = $3,
            grade = $4,
            condition = $5,
            description = $6,
            quantity = $7,
            reference_price = $8,
            availability_status = $9
        WHERE id = $1
        "#,
    )
    .bind(item_id)
    .bind(model)
    .bind(category)
    .bind(grade)
    .bind(condition)
    .bind(description)
    .bind(quantity)
    .bind(reference_price)
    .bind(availability_status.as_str())
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub async fn replace_item_attributes_in_tx(
    tx: &mut DbTransaction<'_>,
    item_id: Uuid,
    attributes: &[(String, String)],
) -> AppResult<()> {
    sqlx::query("DELETE FROM item_attributes WHERE auction_item_id = $1")
        .bind(item_id)
        .execute(&mut **tx)
        .await?;

    if !attributes.is_empty() {
        let mut qb = QueryBuilder::<Postgres>::new(
            "INSERT INTO item_attributes (auction_item_id, attribute_key, attribute_value) ",
        );
        qb.push_values(attributes, |mut b, (k, v)| {
            b.push_bind(item_id).push_bind(k).push_bind(v);
        });
        qb.build().execute(&mut **tx).await?;
    }

    Ok(())
}
