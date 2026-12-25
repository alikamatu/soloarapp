use std::collections::{HashMap, HashSet};

use rust_decimal::Decimal;
use serde_json::json;
use uuid::Uuid;

use crate::api::AppState;
use crate::config::database::{self, DbTransaction};
use crate::modules::audit::{actions, service as audit_service, AuditEvent};
use crate::modules::auth::password::{generate_opaque_token, hash_password};
use crate::modules::auth::service::{normalize_and_validate_email, sanitize_text};
use crate::modules::auth::{AuthenticatedUser, ClientContext, UserRole, UserStatus};
use crate::modules::bidding::model::AuctionBiddingContextRow;
use crate::modules::bidding::repository::{self as bidding_repo, BidSource};
use crate::modules::bidding::service::{
    format_money, original_filename_stem, parse_positive_offer_price,
};
use crate::modules::imports::model::ColumnMapping;
use crate::modules::imports::parser::{
    detect_and_validate_format, parse_returned_bid_sheet, sanitize_upload_filename,
    ReturnedBidSheet,
};
use crate::modules::pricing::{repository as pricing_repo, service as pricing_service};
use crate::modules::results::repository::insert_results_original_file_in_tx;
use crate::modules::users::repository as users_repo;
use crate::shared::{AppError, AppResult, FieldError, FileStorage};

use super::dto::{
    BidderResponse, CreateBidderRequest, EditBidderBidsRequest, EditBidderBidsResponse,
    OfflineBidIssue, OfflineBidPreview, OfflineBidUploadResponse, SaleDetailsResponse,
    UpdateBidderRequest, UpdateSaleDetailsRequest,
};
use super::naming;
use super::repository::{self, SaleLotRow};

const MAX_ISSUES: usize = 100;

fn invalid(field: &str, code: &str, message: impl Into<String>) -> AppError {
    let message = message.into();
    AppError::validation_fields(message.clone(), vec![FieldError::with_code(field, code, message)])
}

fn event(
    action: &'static str,
    entity: &'static str,
    entity_id: Uuid,
    admin: &AuthenticatedUser,
    ctx: &ClientContext,
    metadata: serde_json::Value,
) -> AuditEvent {
    AuditEvent::new(action, entity)
        .actor(Some(admin.user_id))
        .entity_id(Some(entity_id))
        .request_context(
            ctx.ip_address.clone(),
            ctx.user_agent.clone(),
            Some(ctx.request_id.clone()),
        )
        .metadata(metadata)
}

/// Trim a name field; `Some("")` means "nothing typed", which is treated as not provided.
fn clean_name(raw: Option<&str>, max: usize) -> Option<String> {
    raw.map(|s| sanitize_text(s, max)).filter(|s| !s.is_empty())
}

// ---------------------------------------------------------------------------------------------
// Bidder profiles
// ---------------------------------------------------------------------------------------------

pub async fn list_bidders(state: &AppState) -> AppResult<Vec<BidderResponse>> {
    repository::list_bidders(&state.db).await
}

/// Add a bidder who works by spreadsheet only. The account exists so their bids sit beside platform
/// bids, but it has a random password and an undeliverable address, so nobody can sign in to it.
async fn insert_offline_bidder_in_tx(
    tx: &mut DbTransaction<'_>,
    password_hash: &str,
    short_name: &str,
    bill_to_name: Option<&str>,
) -> AppResult<Uuid> {
    if repository::short_name_taken_in_tx(tx, short_name, None).await? {
        return Err(invalid(
            "short_name",
            "SHORT_NAME_TAKEN",
            format!("A bidder called '{short_name}' already exists. Choose them from the list"),
        ));
    }
    let tag = Uuid::new_v4().simple().to_string();
    let role_id = users_repo::find_role_id_in_tx(tx, UserRole::Customer).await?;
    let customer_id = users_repo::insert_user(
        tx,
        role_id,
        Some(&format!("offline_{}", &tag[..12])),
        &format!("{tag}@offline.invalid"),
        password_hash,
        bill_to_name.unwrap_or(short_name),
        bill_to_name,
        UserStatus::Active,
        None,
        true,
    )
    .await?;
    repository::upsert_profile_in_tx(tx, customer_id, Some(short_name), bill_to_name, Some(true))
        .await?;
    Ok(customer_id)
}

pub async fn create_offline_bidder(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    payload: CreateBidderRequest,
) -> AppResult<BidderResponse> {
    let short_name = clean_name(Some(&payload.short_name), 60)
        .ok_or_else(|| invalid("short_name", "REQUIRED", "Enter the bidder's short name"))?;
    let bill_to = clean_name(payload.bill_to_name.as_deref(), 160);
    let password_hash = hash_password(generate_opaque_token()).await?;

    let mut tx = database::begin_tx(&state.db).await?;
    let id =
        insert_offline_bidder_in_tx(&mut tx, &password_hash, &short_name, bill_to.as_deref()).await?;
    audit_service::record_in_tx(
        &mut tx,
        event(
            actions::BIDDER_CREATED,
            "user",
            id,
            admin,
            ctx,
            json!({ "short_name": short_name, "bill_to_name": bill_to }),
        ),
    )
    .await?;
    tx.commit().await?;
    get_bidder(state, id).await
}

async fn get_bidder(state: &AppState, customer_id: Uuid) -> AppResult<BidderResponse> {
    repository::find_bidder(&state.db, customer_id)
        .await?
        .ok_or_else(|| AppError::not_found("Bidder was not found"))
}

pub async fn update_bidder(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    customer_id: Uuid,
    payload: UpdateBidderRequest,
) -> AppResult<BidderResponse> {
    let current = get_bidder(state, customer_id).await?;
    let short_name = clean_name(payload.short_name.as_deref(), 60);
    let bill_to = clean_name(payload.bill_to_name.as_deref(), 160);
    let email = match payload.login_email.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(_) if !current.is_offline => {
            return Err(invalid(
                "login_email",
                "ALREADY_ON_PLATFORM",
                "This bidder already has a platform login",
            ))
        }
        Some(raw) => Some(normalize_and_validate_email("login_email", raw).map_err(|err| {
            AppError::validation_fields("Enter a valid email address", vec![err])
        })?),
    };

    let mut tx = database::begin_tx(&state.db).await?;
    if let Some(name) = short_name.as_deref() {
        if repository::short_name_taken_in_tx(&mut tx, name, Some(customer_id)).await? {
            return Err(invalid(
                "short_name",
                "SHORT_NAME_TAKEN",
                format!("Another bidder is already called '{name}'"),
            ));
        }
    }
    if let Some(email) = email.as_deref() {
        if users_repo::email_exists_for_other_user(&mut tx, email, customer_id).await? {
            return Err(invalid(
                "login_email",
                "EMAIL_TAKEN",
                "Another account already uses this email",
            ));
        }
        repository::attach_login_email_in_tx(&mut tx, customer_id, email).await?;
    }
    repository::upsert_profile_in_tx(
        &mut tx,
        customer_id,
        short_name.as_deref(),
        bill_to.as_deref(),
        email.is_some().then_some(false),
    )
    .await?;
    audit_service::record_in_tx(
        &mut tx,
        event(
            actions::BIDDER_UPDATED,
            "user",
            customer_id,
            admin,
            ctx,
            json!({
                "short_name": short_name,
                "bill_to_name": bill_to,
                "login_enabled": email.is_some(),
            }),
        ),
    )
    .await?;
    tx.commit().await?;
    get_bidder(state, customer_id).await
}

// ---------------------------------------------------------------------------------------------
// Returned spreadsheets
// ---------------------------------------------------------------------------------------------

/// Auction that can take bids entered by an admin. Unlike customers, an admin may add sheets that
/// arrive after the bidding window closes.
async fn load_open_auction(
    state: &AppState,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<AuctionBiddingContextRow> {
    let auction = bidding_repo::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    match auction.status.as_str() {
        "published" | "closed" => Ok(auction),
        "draft" => Err(invalid(
            "auction_id",
            "AUCTION_NOT_PUBLISHED",
            "Publish this auction before adding bids",
        )),
        _ => Err(invalid(
            "auction_id",
            "AUCTION_ARCHIVED",
            "Archived auctions can no longer be changed",
        )),
    }
}

struct SheetOffer {
    auction_item_id: Uuid,
    quantity: i32,
    amount: Decimal,
}

struct ReadSheet {
    import_id: Option<Uuid>,
    sale_code: Option<String>,
    original_sale_stem: Option<String>,
    header_position: &'static str,
    matched_lots: usize,
    offers: Vec<SheetOffer>,
    issues: Vec<OfflineBidIssue>,
}

/// Match a returned sheet to the sale it belongs to and read the prices on it.
fn read_sheet(sheet: &ReturnedBidSheet, lots: &[SaleLotRow], forced: Option<Uuid>) -> ReadSheet {
    let by_listing: HashMap<&str, Vec<&SaleLotRow>> = lots.iter().fold(HashMap::new(), |mut m, l| {
        m.entry(l.source_item_id.trim()).or_default().push(l);
        m
    });

    let mut hits: HashMap<Uuid, usize> = HashMap::new();
    for line in &sheet.lines {
        for lot in by_listing.get(line.listing_id.as_str()).into_iter().flatten() {
            *hits.entry(lot.import_id).or_default() += 1;
        }
    }
    let import_id = forced.or_else(|| {
        hits.iter()
            .max_by_key(|(id, count)| (**count, **id))
            .map(|(id, _)| *id)
    });
    let matched_lot = import_id.and_then(|id| lots.iter().find(|l| l.import_id == id));
    let sale_code = matched_lot.map(sale_code_of);
    let original_sale_stem = matched_lot.map(|l| original_filename_stem(&l.original_filename));

    let mut offers: Vec<SheetOffer> = Vec::new();
    let mut seen: HashMap<Uuid, usize> = HashMap::new();
    let mut matched: HashSet<Uuid> = HashSet::new();
    let mut issues = Vec::new();
    for line in &sheet.lines {
        let mut report = |message: String| {
            if issues.len() < MAX_ISSUES {
                issues.push(OfflineBidIssue {
                    row_number: line.row_number,
                    listing_id: (!line.listing_id.is_empty()).then(|| line.listing_id.clone()),
                    raw_value: (!line.raw_price.is_empty()).then(|| line.raw_price.clone()),
                    message,
                });
            }
        };
        let lot = by_listing
            .get(line.listing_id.as_str())
            .into_iter()
            .flatten()
            .find(|l| Some(l.import_id) == import_id);
        let Some(lot) = lot else {
            if !line.raw_price.is_empty() {
                report("This listing is not in the sale, so its price was skipped".to_string());
            }
            continue;
        };
        matched.insert(lot.auction_item_id);
        // Bidders often write 0 or a dash for "no bid".
        let blank = matches!(line.raw_price.as_str(), "" | "-" | "$-")
            || line
                .raw_price
                .trim_start_matches('$')
                .parse::<Decimal>()
                .is_ok_and(|d| d.is_zero());
        if blank {
            continue;
        }
        match parse_positive_offer_price(&line.raw_price) {
            Ok(amount) => {
                let offer = SheetOffer {
                    auction_item_id: lot.auction_item_id,
                    quantity: lot.quantity,
                    amount,
                };
                if let Some(&at) = seen.get(&lot.auction_item_id) {
                    report("This listing appears twice; the last price was used".to_string());
                    offers[at] = offer;
                } else {
                    seen.insert(lot.auction_item_id, offers.len());
                    offers.push(offer);
                }
            }
            Err(message) => report(message),
        }
    }

    ReadSheet {
        import_id,
        sale_code,
        original_sale_stem,
        header_position: sheet.header_position.as_str(),
        matched_lots: matched.len(),
        offers,
        issues,
    }
}

fn sale_code_of(lot: &SaleLotRow) -> String {
    lot.sale_code
        .clone()
        .unwrap_or_else(|| naming::sale_code_from_filename(&lot.original_filename))
}

async fn parse_upload(
    state: &AppState,
    auction_id: Uuid,
    filename: &str,
    bytes: &[u8],
    forced_import: Option<Uuid>,
) -> AppResult<ReadSheet> {
    let format = detect_and_validate_format(filename, bytes, state.storage.max_upload_bytes())?;
    let lots = repository::list_sale_lots(&state.db, auction_id).await?;
    if lots.is_empty() {
        return Err(invalid(
            "auction_id",
            "NO_PUBLISHED_SHEETS",
            "This auction has no published Verizon sheets yet",
        ));
    }
    let mapping: ColumnMapping = lots
        .iter()
        .find(|l| forced_import.is_none_or(|id| l.import_id == id))
        .and_then(|l| serde_json::from_value(l.column_mapping.clone()).ok())
        .unwrap_or_default();
    let bytes = bytes.to_vec();
    tokio::task::spawn_blocking(move || {
        let sheet = parse_returned_bid_sheet(
            &bytes,
            format,
            mapping.source_item_id.as_deref(),
            Some(mapping.effective_offer_price_column()),
        )?;
        Ok(read_sheet(&sheet, &lots, forced_import))
    })
    .await
    .map_err(|err| AppError::internal(format!("bid sheet parse task panicked: {err}")))?
}

/// Recognise a known bidder from the client name extracted from the uploaded filename.
fn match_bidder(names: &[(Uuid, String)], detected_name: Option<&str>) -> (Option<Uuid>, &'static str) {
    let Some(raw) = detected_name else {
        return (None, "none");
    };
    let lower = raw.to_ascii_lowercase();
    let normalized = naming::normalize_match_key(raw);
    if normalized.is_empty() {
        return (None, "none");
    }
    if let Some((id, _)) = names
        .iter()
        .find(|(_, name)| *name == lower || naming::normalize_match_key(name) == normalized)
    {
        return (Some(*id), "exact");
    }
    if normalized.chars().count() < 5 {
        return (None, "none");
    }
    let closest = names
        .iter()
        .map(|(id, name)| (naming::edit_distance(&normalized, &naming::normalize_match_key(name)), *id))
        .min();
    match closest {
        Some((distance, id)) if distance <= 2 => (Some(id), "similar"),
        _ => (None, "none"),
    }
}

/// Read an uploaded sheet and report what would be saved, without saving anything.
pub async fn preview_offline_bids(
    state: &AppState,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    original_filename: String,
    bytes: Vec<u8>,
    forced_import: Option<Uuid>,
) -> AppResult<OfflineBidPreview> {
    load_open_auction(state, admin, auction_id).await?;
    let filename = sanitize_upload_filename(&original_filename);
    let sheet = parse_upload(state, auction_id, &filename, &bytes, forced_import).await?;
    let names = repository::list_bidder_names(&state.db).await?;
    let suggested_name =
        naming::bidder_name_from_filename(&filename, sheet.original_sale_stem.as_deref());
    let (customer_id, bidder_match) = match_bidder(&names, suggested_name.as_deref());

    let existing_bid_count = match (sheet.import_id, customer_id) {
        (Some(import_id), Some(customer_id)) => {
            repository::count_active_bids(&state.db, import_id, customer_id).await?
        }
        _ => 0,
    };

    let mut tx = database::begin_tx(&state.db).await?;
    let warnings = price_warnings(&mut tx, state, &sheet.offers).await?;
    tx.rollback().await?;

    Ok(OfflineBidPreview {
        suggested_name,
        filename,
        import_id: sheet.import_id,
        sale_code: sheet.sale_code,
        customer_id,
        bidder_match: bidder_match.to_string(),
        header_position: sheet.header_position.to_string(),
        matched_lots: sheet.matched_lots,
        priced_lots: sheet.offers.len(),
        price_warning_count: warnings.len(),
        total_offer_value: format_money(
            sheet
                .offers
                .iter()
                .map(|o| o.amount * Decimal::from(o.quantity))
                .sum(),
        ),
        existing_bid_count,
        issues: sheet.issues,
    })
}

async fn price_warnings(
    tx: &mut DbTransaction<'_>,
    state: &AppState,
    offers: &[SheetOffer],
) -> AppResult<HashMap<Uuid, serde_json::Value>> {
    let threshold = pricing_repo::get_active_threshold(&state.db).await?;
    let pairs: Vec<(Uuid, Decimal)> = offers
        .iter()
        .map(|o| (o.auction_item_id, o.amount))
        .collect();
    Ok(
        pricing_service::evaluate_submission_prices_in_tx(tx, &threshold, &pairs)
            .await?
            .into_iter()
            .filter_map(|(id, warning)| Some((id, serde_json::to_value(warning).ok()?)))
            .collect(),
    )
}

#[derive(Default)]
struct SavedCounts {
    added: usize,
    changed: usize,
    unchanged: usize,
    removed: usize,
    price_warnings: usize,
}

struct SaveBids<'a> {
    auction_id: Uuid,
    import_id: Uuid,
    customer_id: Uuid,
    bidder: &'a str,
    offers: &'a [SheetOffer],
    /// Listings whose bid must be withdrawn; `None` withdraws everything not in `offers`.
    remove: Option<&'a HashSet<Uuid>>,
    source: BidSource<'a>,
    reason: &'a str,
    admin_id: Uuid,
}

async fn save_bids_in_tx(
    tx: &mut DbTransaction<'_>,
    state: &AppState,
    save: SaveBids<'_>,
) -> AppResult<SavedCounts> {
    let warnings = price_warnings(tx, state, save.offers).await?;
    let mut existing: HashMap<Uuid, (Uuid, Decimal)> =
        repository::lock_active_bids_in_tx(tx, save.import_id, save.customer_id)
            .await?
            .into_iter()
            .map(|(bid_item_id, item_id, amount)| (item_id, (bid_item_id, amount)))
            .collect();
    let (bid_id, submitted_at) = bidding_repo::insert_bid_header_in_tx(
        tx,
        save.auction_id,
        save.customer_id,
        Some(save.import_id),
        "bulk",
        save.bidder,
        None,
        Some(save.reason),
        save.source,
    )
    .await?;

    let mut counts = SavedCounts {
        price_warnings: warnings.len(),
        ..SavedCounts::default()
    };
    let mut learned = Vec::new();
    for offer in save.offers {
        let warning = warnings.get(&offer.auction_item_id).cloned();
        let bid_item_id = match existing.remove(&offer.auction_item_id) {
            Some((bid_item_id, amount)) if amount == offer.amount => {
                repository::repoint_bid_in_tx(tx, bid_item_id, bid_id).await?;
                counts.unchanged += 1;
                continue;
            }
            Some((bid_item_id, amount)) => {
                bidding_repo::revise_bid_item_in_tx(
                    tx,
                    bid_item_id,
                    bid_id,
                    amount,
                    offer.amount,
                    save.bidder,
                    save.admin_id,
                    Some(save.reason),
                    warning.is_some(),
                    false,
                    warning,
                )
                .await?;
                counts.changed += 1;
                bid_item_id
            }
            None => {
                counts.added += 1;
                bidding_repo::insert_bid_item_in_tx(
                    tx,
                    bid_id,
                    save.auction_id,
                    offer.auction_item_id,
                    Some(save.import_id),
                    save.customer_id,
                    save.bidder,
                    offer.amount,
                    warning.is_some(),
                    false,
                    warning,
                )
                .await?
            }
        };
        learned.push((bid_item_id, offer.auction_item_id, offer.amount, submitted_at));
    }

    for (item_id, (bid_item_id, _)) in existing {
        if save.remove.is_none_or(|items| items.contains(&item_id)) {
            bidding_repo::withdraw_bid_item_in_tx(tx, bid_item_id).await?;
            counts.removed += 1;
        }
    }

    repository::lock_bids_if_closed_in_tx(tx, save.auction_id, save.customer_id).await?;
    pricing_service::learn_from_submitted_bids_in_tx(tx, &learned).await?;
    Ok(counts)
}

pub enum OfflineBidder {
    Existing(Uuid),
    New {
        short_name: String,
        bill_to_name: Option<String>,
    },
    /// Resolve automatically from the uploaded filename (match existing client or create new offline client).
    FromFilename,
}

pub struct OfflineUpload {
    pub filename: String,
    pub bytes: Vec<u8>,
    pub import_id: Option<Uuid>,
    pub bidder: OfflineBidder,
}

/// Save a returned sheet. It replaces everything this bidder had on the sale, so sending an updated
/// sheet always leaves exactly what is on that sheet.
pub async fn upload_offline_bids(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    upload: OfflineUpload,
) -> AppResult<OfflineBidUploadResponse> {
    load_open_auction(state, admin, auction_id).await?;
    let filename = sanitize_upload_filename(&upload.filename);
    let sheet =
        parse_upload(state, auction_id, &filename, &upload.bytes, upload.import_id).await?;
    let (import_id, sale_code) = match (sheet.import_id, sheet.sale_code) {
        (Some(id), Some(code)) if sheet.matched_lots > 0 => (id, code),
        _ => {
            return Err(invalid(
                "file",
                "NO_MATCHING_LISTINGS",
                "None of the listings in this file belong to the selected sale",
            ))
        }
    };
    if sheet.offers.is_empty() {
        return Err(invalid(
            "file",
            "NO_PRICES",
            "This file has no prices in the 'Unit Offer Price' column",
        ));
    }

    let detected_name =
        naming::bidder_name_from_filename(&filename, sheet.original_sale_stem.as_deref());
    let resolved_bidder = match upload.bidder {
        OfflineBidder::FromFilename => {
            let names = repository::list_bidder_names(&state.db).await?;
            match match_bidder(&names, detected_name.as_deref()) {
                (Some(id), "exact") => OfflineBidder::Existing(id),
                _ => {
                    let inferred = detected_name.clone().ok_or_else(|| {
                        invalid(
                            "new_bidder_name",
                            "CLIENT_NAME_NOT_FOUND",
                            "Could not read a client name from the filename; select a bidder or enter a name",
                        )
                    })?;
                    OfflineBidder::New {
                        short_name: inferred,
                        bill_to_name: None,
                    }
                }
            }
        }
        other => other,
    };

    let format = detect_and_validate_format(&filename, &upload.bytes, state.storage.max_upload_bytes())?;
    let byte_size = i64::try_from(upload.bytes.len())
        .map_err(|_| AppError::bad_request("Uploaded file size out of range"))?;
    let storage_key = FileStorage::build_storage_key("offline_bids", auction_id, format.extension());
    state.storage.put_bytes(&storage_key, &upload.bytes).await?;
    let new_bidder_hash = match resolved_bidder {
        OfflineBidder::New { .. } => Some(hash_password(generate_opaque_token()).await?),
        OfflineBidder::Existing(_) | OfflineBidder::FromFilename => None,
    };

    let mut tx = database::begin_tx(&state.db).await?;
    let customer_id = match (&resolved_bidder, new_bidder_hash.as_deref()) {
        (OfflineBidder::New { short_name, bill_to_name }, Some(hash)) => {
            let name = clean_name(Some(short_name), 60)
                .ok_or_else(|| invalid("new_bidder_name", "REQUIRED", "Enter the bidder's name"))?;
            let bill_to = clean_name(bill_to_name.as_deref(), 160);
            insert_offline_bidder_in_tx(&mut tx, hash, &name, bill_to.as_deref()).await?
        }
        (OfflineBidder::Existing(id), _) => *id,
        _ => {
            return Err(AppError::internal("missing credential for new offline bidder"))
        }
    };
    let bidder = repository::find_bidder_in_tx(&mut tx, customer_id)
        .await?
        .ok_or_else(|| invalid("customer_id", "BIDDER_NOT_FOUND", "Choose an existing bidder"))?;

    let file_id = insert_results_original_file_in_tx(
        &mut tx,
        &filename,
        format.content_type(),
        byte_size,
        &FileStorage::sha256_hex(&upload.bytes),
        &storage_key,
        admin.user_id,
    )
    .await?;
    let counts = save_bids_in_tx(
        &mut tx,
        state,
        SaveBids {
            auction_id,
            import_id,
            customer_id,
            bidder: &bidder.label,
            offers: &sheet.offers,
            remove: None,
            source: BidSource {
                channel: "offline_upload",
                filename: Some(&filename),
                file_id: Some(file_id),
            },
            reason: "Uploaded from the bidder's spreadsheet",
            admin_id: admin.user_id,
        },
    )
    .await?;
    if let Some(alias) = detected_name {
        repository::remember_alias_in_tx(&mut tx, customer_id, &alias.to_lowercase()).await?;
    }
    audit_service::record_in_tx(
        &mut tx,
        event(
            actions::BID_OFFLINE_UPLOADED,
            "import",
            import_id,
            admin,
            ctx,
            json!({
                "auction_id": auction_id,
                "customer_id": customer_id,
                "bidder": bidder.label,
                "filename": filename,
                "added": counts.added,
                "changed": counts.changed,
                "unchanged": counts.unchanged,
                "removed": counts.removed,
                "issues": sheet.issues.len(),
            }),
        ),
    )
    .await?;
    tx.commit().await?;

    Ok(OfflineBidUploadResponse {
        import_id,
        sale_code,
        customer_id,
        bidder: bidder.label,
        filename,
        added: counts.added,
        changed: counts.changed,
        unchanged: counts.unchanged,
        removed: counts.removed,
        price_warning_count: counts.price_warnings,
        issues: sheet.issues,
    })
}

/// Change or remove individual bids on behalf of a bidder.
pub async fn edit_bidder_bids(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    import_id: Uuid,
    customer_id: Uuid,
    payload: EditBidderBidsRequest,
) -> AppResult<EditBidderBidsResponse> {
    load_open_auction(state, admin, auction_id).await?;
    if payload.entries.is_empty() {
        return Err(invalid("entries", "REQUIRED", "Change at least one price"));
    }
    let lots: HashMap<Uuid, SaleLotRow> = repository::list_sale_lots(&state.db, auction_id)
        .await?
        .into_iter()
        .filter(|l| l.import_id == import_id)
        .map(|l| (l.auction_item_id, l))
        .collect();

    let mut offers: HashMap<Uuid, SheetOffer> = HashMap::new();
    let mut remove: HashSet<Uuid> = HashSet::new();
    let mut errors = Vec::new();
    for (idx, entry) in payload.entries.iter().enumerate() {
        let field = format!("entries[{idx}].unit_offer_price");
        let Some(lot) = lots.get(&entry.auction_item_id) else {
            errors.push(FieldError::with_code(field, "LISTING_NOT_FOUND", "This listing is not in the sale"));
            continue;
        };
        match entry.unit_offer_price.as_deref().map(str::trim).unwrap_or("") {
            "" => {
                offers.remove(&lot.auction_item_id);
                remove.insert(lot.auction_item_id);
            }
            raw => match parse_positive_offer_price(raw) {
                Ok(amount) => {
                    remove.remove(&lot.auction_item_id);
                    offers.insert(
                        lot.auction_item_id,
                        SheetOffer {
                            auction_item_id: lot.auction_item_id,
                            quantity: lot.quantity,
                            amount,
                        },
                    );
                }
                Err(msg) => errors.push(FieldError::with_code(field, "INVALID_OFFER_PRICE", msg)),
            },
        }
    }
    if !errors.is_empty() {
        return Err(AppError::validation_fields("Some prices are not valid", errors));
    }
    let offers: Vec<SheetOffer> = offers.into_values().collect();
    let reason = clean_name(payload.reason.as_deref(), 300)
        .unwrap_or_else(|| "Edited by an administrator".to_string());

    let mut tx = database::begin_tx(&state.db).await?;
    let bidder = repository::find_bidder_in_tx(&mut tx, customer_id)
        .await?
        .ok_or_else(|| AppError::not_found("Bidder was not found"))?;
    let filename = repository::latest_source_filename_in_tx(&mut tx, import_id, customer_id).await?;
    let counts = save_bids_in_tx(
        &mut tx,
        state,
        SaveBids {
            auction_id,
            import_id,
            customer_id,
            bidder: &bidder.label,
            offers: &offers,
            remove: Some(&remove),
            source: BidSource {
                channel: "admin_edit",
                filename: filename.as_deref(),
                file_id: None,
            },
            reason: &reason,
            admin_id: admin.user_id,
        },
    )
    .await?;
    audit_service::record_in_tx(
        &mut tx,
        event(
            actions::BID_ADMIN_EDITED,
            "import",
            import_id,
            admin,
            ctx,
            json!({
                "auction_id": auction_id,
                "customer_id": customer_id,
                "bidder": bidder.label,
                "added": counts.added,
                "changed": counts.changed,
                "removed": counts.removed,
                "reason": reason,
            }),
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(EditBidderBidsResponse {
        saved: counts.added + counts.changed + counts.unchanged,
        removed: counts.removed,
    })
}

/// Withdraw every bid a bidder has on one sale, for example after a sheet was filed under the wrong name.
pub async fn remove_bidder_sheet(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    import_id: Uuid,
    customer_id: Uuid,
) -> AppResult<EditBidderBidsResponse> {
    load_open_auction(state, admin, auction_id).await?;
    let mut tx = database::begin_tx(&state.db).await?;
    let bids = repository::lock_active_bids_in_tx(&mut tx, import_id, customer_id).await?;
    for (bid_item_id, _, _) in &bids {
        bidding_repo::withdraw_bid_item_in_tx(&mut tx, *bid_item_id).await?;
    }
    audit_service::record_in_tx(
        &mut tx,
        event(
            actions::BID_ADMIN_REMOVED,
            "import",
            import_id,
            admin,
            ctx,
            json!({ "auction_id": auction_id, "customer_id": customer_id, "removed": bids.len() }),
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(EditBidderBidsResponse {
        saved: 0,
        removed: bids.len(),
    })
}

// ---------------------------------------------------------------------------------------------
// Sale details
// ---------------------------------------------------------------------------------------------

pub async fn list_sales(
    state: &AppState,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
) -> AppResult<Vec<SaleDetailsResponse>> {
    bidding_repo::find_accessible_auction(&state.db, auction_id, admin)
        .await?
        .ok_or_else(|| AppError::not_found("Auction was not found"))?;
    Ok(repository::list_sale_details(&state.db, auction_id)
        .await?
        .into_iter()
        .map(|row| {
            let sale_code = row
                .sale_code
                .unwrap_or_else(|| naming::sale_code_from_filename(&row.original_filename));
            SaleDetailsResponse {
                import_id: row.import_id,
                award_date: row.award_date.or_else(|| naming::sale_date(&sale_code)),
                sale_code,
                original_filename: row.original_filename,
                lot_number: row.lot_number,
            }
        })
        .collect())
}

pub async fn update_sale(
    state: &AppState,
    ctx: &ClientContext,
    admin: &AuthenticatedUser,
    auction_id: Uuid,
    import_id: Uuid,
    payload: UpdateSaleDetailsRequest,
) -> AppResult<Vec<SaleDetailsResponse>> {
    if !list_sales(state, admin, auction_id)
        .await?
        .iter()
        .any(|s| s.import_id == import_id)
    {
        return Err(AppError::not_found("Sale was not found in this auction"));
    }
    let sale_code = clean_name(payload.sale_code.as_deref(), 60);
    let lot_number = clean_name(payload.lot_number.as_deref(), 40);
    let mut tx = database::begin_tx(&state.db).await?;
    repository::save_sale_details_in_tx(
        &mut tx,
        import_id,
        sale_code.as_deref(),
        lot_number.as_deref(),
        payload.award_date,
    )
    .await?;
    audit_service::record_in_tx(
        &mut tx,
        event(
            actions::RESULTS_SALE_DETAILS_UPDATED,
            "import",
            import_id,
            admin,
            ctx,
            json!({
                "sale_code": sale_code,
                "lot_number": lot_number,
                "award_date": payload.award_date,
            }),
        ),
    )
    .await?;
    tx.commit().await?;
    list_sales(state, admin, auction_id).await
}
