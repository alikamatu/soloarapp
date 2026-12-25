use chrono::NaiveDate;
use sqlx::FromRow;
use uuid::Uuid;

use crate::config::database::{DbPool, DbTransaction};
use crate::shared::AppResult;

use super::dto::BidderResponse;

const BIDDER_SELECT: &str = r#"
    SELECT
        u.id AS customer_id,
        COALESCE(NULLIF(bp.short_name, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS label,
        bp.short_name,
        COALESCE(NULLIF(bp.bill_to_name, ''), NULLIF(u.company_name, ''), NULLIF(bp.short_name, ''), u.full_name) AS bill_to_name,
        u.username,
        CASE WHEN COALESCE(bp.is_offline, FALSE) THEN NULL ELSE u.email END AS email,
        COALESCE(bp.is_offline, FALSE) AS is_offline
    FROM users u
    JOIN roles r ON r.id = u.role_id AND r.name = 'customer'
    LEFT JOIN bidder_profiles bp ON bp.customer_id = u.id
"#;

pub async fn list_bidders(pool: &DbPool) -> AppResult<Vec<BidderResponse>> {
    Ok(
        sqlx::query_as(&format!("{BIDDER_SELECT} ORDER BY LOWER(COALESCE(bp.short_name, u.username, u.email))"))
            .fetch_all(pool)
            .await?,
    )
}

pub async fn find_bidder(pool: &DbPool, customer_id: Uuid) -> AppResult<Option<BidderResponse>> {
    Ok(sqlx::query_as(&format!("{BIDDER_SELECT} WHERE u.id = $1"))
        .bind(customer_id)
        .fetch_optional(pool)
        .await?)
}

pub async fn find_bidder_in_tx(
    tx: &mut DbTransaction<'_>,
    customer_id: Uuid,
) -> AppResult<Option<BidderResponse>> {
    Ok(sqlx::query_as(&format!("{BIDDER_SELECT} WHERE u.id = $1"))
        .bind(customer_id)
        .fetch_optional(&mut **tx)
        .await?)
}

/// Every lowercase name a bidder can be recognised by in a filename.
pub async fn list_bidder_names(pool: &DbPool) -> AppResult<Vec<(Uuid, String)>> {
    Ok(sqlx::query_as(
        r#"
        SELECT u.id, LOWER(names.name)
        FROM users u
        JOIN roles r ON r.id = u.role_id AND r.name = 'customer'
        LEFT JOIN bidder_profiles bp ON bp.customer_id = u.id
        CROSS JOIN LATERAL UNNEST(
            ARRAY[bp.short_name, u.username, u.company_name, bp.bill_to_name] || COALESCE(bp.file_aliases, '{}')
        ) AS names (name)
        WHERE COALESCE(names.name, '') <> ''
        "#,
    )
    .fetch_all(pool)
    .await?)
}

pub async fn short_name_taken_in_tx(
    tx: &mut DbTransaction<'_>,
    short_name: &str,
    except: Option<Uuid>,
) -> AppResult<bool> {
    Ok(sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM bidder_profiles
            WHERE LOWER(short_name) = LOWER($1)
              AND ($2::UUID IS NULL OR customer_id <> $2)
        )
        "#,
    )
    .bind(short_name)
    .bind(except)
    .fetch_one(&mut **tx)
    .await?)
}

/// Create or change a profile. `None` leaves a field as it is.
pub async fn upsert_profile_in_tx(
    tx: &mut DbTransaction<'_>,
    customer_id: Uuid,
    short_name: Option<&str>,
    bill_to_name: Option<&str>,
    is_offline: Option<bool>,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO bidder_profiles (customer_id, short_name, bill_to_name, is_offline)
        VALUES ($1, $2, $3, COALESCE($4, FALSE))
        ON CONFLICT (customer_id)
        DO UPDATE SET
            short_name = COALESCE($2, bidder_profiles.short_name),
            bill_to_name = COALESCE($3, bidder_profiles.bill_to_name),
            is_offline = COALESCE($4, bidder_profiles.is_offline)
        "#,
    )
    .bind(customer_id)
    .bind(short_name)
    .bind(bill_to_name)
    .bind(is_offline)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Give an offline bidder a real login email.
pub async fn attach_login_email_in_tx(
    tx: &mut DbTransaction<'_>,
    customer_id: Uuid,
    email: &str,
) -> AppResult<()> {
    sqlx::query("UPDATE users SET email = $2, email_verified_at = NOW() WHERE id = $1")
        .bind(customer_id)
        .bind(email)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Remember a filename prefix for this bidder, taking it away from anyone it was remembered for before.
pub async fn remember_alias_in_tx(
    tx: &mut DbTransaction<'_>,
    customer_id: Uuid,
    alias: &str,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE bidder_profiles SET file_aliases = ARRAY_REMOVE(file_aliases, $2) WHERE customer_id <> $1 AND $2 = ANY(file_aliases)",
    )
    .bind(customer_id)
    .bind(alias)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        r#"
        INSERT INTO bidder_profiles (customer_id, file_aliases)
        VALUES ($1, ARRAY[$2])
        ON CONFLICT (customer_id)
        DO UPDATE SET file_aliases = ARRAY_APPEND(ARRAY_REMOVE(bidder_profiles.file_aliases, $2), $2)
        "#,
    )
    .bind(customer_id)
    .bind(alias)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Published lot that a returned sheet can match.
#[derive(Debug, Clone, FromRow)]
pub struct SaleLotRow {
    pub auction_item_id: Uuid,
    pub import_id: Uuid,
    pub source_item_id: String,
    pub quantity: i32,
    pub original_filename: String,
    pub sale_code: Option<String>,
    pub column_mapping: serde_json::Value,
}

pub async fn list_sale_lots(pool: &DbPool, auction_id: Uuid) -> AppResult<Vec<SaleLotRow>> {
    Ok(sqlx::query_as(
        r#"
        SELECT
            ai.id AS auction_item_id,
            imp.id AS import_id,
            ai.source_item_id,
            ai.quantity,
            orig.original_filename,
            sd.sale_code,
            imp.column_mapping
        FROM auction_items ai
        JOIN imports imp ON imp.id = ai.import_id AND imp.status = 'PUBLISHED'
        JOIN original_files orig ON orig.id = imp.original_file_id
        LEFT JOIN sale_details sd ON sd.import_id = imp.id
        WHERE ai.auction_id = $1
        "#,
    )
    .bind(auction_id)
    .fetch_all(pool)
    .await?)
}

pub async fn count_active_bids(
    pool: &DbPool,
    import_id: Uuid,
    customer_id: Uuid,
) -> AppResult<i64> {
    Ok(sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM bid_items bi
        JOIN auction_items ai ON ai.id = bi.auction_item_id
        WHERE ai.import_id = $1
          AND bi.customer_id = $2
          AND bi.status IN ('submitted', 'revised', 'locked')
        "#,
    )
    .bind(import_id)
    .bind(customer_id)
    .fetch_one(pool)
    .await?)
}

/// Lock and return a bidder's active bids on one sale: `(bid_item_id, auction_item_id, amount)`.
pub async fn lock_active_bids_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    customer_id: Uuid,
) -> AppResult<Vec<(Uuid, Uuid, rust_decimal::Decimal)>> {
    Ok(sqlx::query_as(
        r#"
        SELECT bi.id, bi.auction_item_id, bi.amount
        FROM bid_items bi
        JOIN auction_items ai ON ai.id = bi.auction_item_id
        WHERE ai.import_id = $1
          AND bi.customer_id = $2
          AND bi.status IN ('submitted', 'revised', 'locked')
        FOR UPDATE OF bi
        "#,
    )
    .bind(import_id)
    .bind(customer_id)
    .fetch_all(&mut **tx)
    .await?)
}

/// Point an unchanged bid at the newest sheet it appeared on, keeping its original time for ties.
pub async fn repoint_bid_in_tx(
    tx: &mut DbTransaction<'_>,
    bid_item_id: Uuid,
    bid_id: Uuid,
) -> AppResult<()> {
    sqlx::query("UPDATE bid_items SET bid_id = $2 WHERE id = $1")
        .bind(bid_item_id)
        .bind(bid_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Bids saved after an auction closed must stay read-only for the bidder like every other closed bid.
pub async fn lock_bids_if_closed_in_tx(
    tx: &mut DbTransaction<'_>,
    auction_id: Uuid,
    customer_id: Uuid,
) -> AppResult<()> {
    sqlx::query(
        r#"
        UPDATE bid_items bi
        SET status = 'locked'
        FROM auctions a
        WHERE a.id = bi.auction_id
          AND a.status = 'closed'
          AND bi.auction_id = $1
          AND bi.customer_id = $2
          AND bi.status IN ('submitted', 'revised')
        "#,
    )
    .bind(auction_id)
    .bind(customer_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Latest returned-sheet name for a bidder on one sale.
pub async fn latest_source_filename_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    customer_id: Uuid,
) -> AppResult<Option<String>> {
    Ok(sqlx::query_scalar(
        r#"
        SELECT source_filename
        FROM bids
        WHERE import_id = $1 AND customer_id = $2 AND source_filename IS NOT NULL
        ORDER BY submitted_at DESC
        LIMIT 1
        "#,
    )
    .bind(import_id)
    .bind(customer_id)
    .fetch_optional(&mut **tx)
    .await?)
}

/// Who holds each active bid on a sale and which sheet it came from (`None` = placed on the platform).
#[derive(Debug, Clone, FromRow)]
pub struct BidSourceRow {
    pub bid_item_id: Uuid,
    pub bidder: String,
    pub source_filename: Option<String>,
}

pub async fn list_bid_sources(pool: &DbPool, import_id: Uuid) -> AppResult<Vec<BidSourceRow>> {
    Ok(sqlx::query_as(
        r#"
        SELECT
            bi.id AS bid_item_id,
            COALESCE(NULLIF(bp.short_name, ''), NULLIF(bi.submitted_username, ''), NULLIF(u.username, ''), split_part(u.email, '@', 1)) AS bidder,
            b.source_filename
        FROM bid_items bi
        JOIN bids b ON b.id = bi.bid_id
        JOIN auction_items ai ON ai.id = bi.auction_item_id
        JOIN users u ON u.id = bi.customer_id
        LEFT JOIN bidder_profiles bp ON bp.customer_id = bi.customer_id
        WHERE ai.import_id = $1
          AND bi.status IN ('submitted', 'revised', 'locked')
        "#,
    )
    .bind(import_id)
    .fetch_all(pool)
    .await?)
}

#[derive(Debug, Clone, FromRow)]
pub struct SaleDetailsRow {
    pub import_id: Uuid,
    pub original_filename: String,
    pub sale_code: Option<String>,
    pub lot_number: Option<String>,
    pub award_date: Option<NaiveDate>,
}

pub async fn list_sale_details(pool: &DbPool, auction_id: Uuid) -> AppResult<Vec<SaleDetailsRow>> {
    Ok(sqlx::query_as(
        r#"
        SELECT imp.id AS import_id, orig.original_filename, sd.sale_code, sd.lot_number, sd.award_date
        FROM imports imp
        JOIN auction_batches b ON b.id = imp.auction_batch_id
        JOIN original_files orig ON orig.id = imp.original_file_id
        LEFT JOIN sale_details sd ON sd.import_id = imp.id
        WHERE b.auction_id = $1 AND imp.status = 'PUBLISHED'
        ORDER BY orig.original_filename
        "#,
    )
    .bind(auction_id)
    .fetch_all(pool)
    .await?)
}

/// Sale code an admin set for an import, if any. Works before the import is published.
pub async fn find_sale_code(pool: &DbPool, import_id: Uuid) -> AppResult<Option<String>> {
    let row: Option<Option<String>> =
        sqlx::query_scalar("SELECT sale_code FROM sale_details WHERE import_id = $1")
            .bind(import_id)
            .fetch_optional(pool)
            .await?;
    Ok(row.flatten())
}

pub async fn save_sale_details_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    sale_code: Option<&str>,
    lot_number: Option<&str>,
    award_date: Option<NaiveDate>,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO sale_details (import_id, sale_code, lot_number, award_date)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (import_id)
        DO UPDATE SET sale_code = $2, lot_number = $3, award_date = $4
        "#,
    )
    .bind(import_id)
    .bind(sale_code)
    .bind(lot_number)
    .bind(award_date)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Record which award file closed a sale, without changing details an admin already set.
pub async fn record_award_file_in_tx(
    tx: &mut DbTransaction<'_>,
    import_id: Uuid,
    lot_number: Option<&str>,
    award_file_id: Uuid,
) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO sale_details (import_id, lot_number, award_file_id)
        VALUES ($1, $2, $3)
        ON CONFLICT (import_id)
        DO UPDATE SET
            lot_number = COALESCE($2, sale_details.lot_number),
            award_file_id = $3
        "#,
    )
    .bind(import_id)
    .bind(lot_number)
    .bind(award_file_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
