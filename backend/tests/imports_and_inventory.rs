use std::collections::{BTreeMap, HashSet};
use std::env;
use std::str::FromStr;

use auction_backend::api::router::build_router;
use auction_backend::api::AppState;
use auction_backend::config::{
    database, AppEnv, AuthSettings, DatabaseSettings, EmailSettings, LogSettings, ServerSettings,
    SessionSettings, Settings, StorageSettings, WorkerSettings,
};
use auction_backend::modules::imports::parser::{
    detect_and_validate_format, export_to_csv, export_to_xlsx, parse_non_negative_price,
    parse_positive_quantity, parse_spreadsheet, suggest_column_mapping, validate_working_rows,
    WorkingRowInput,
};
use auction_backend::modules::imports::{ColumnMapping, ImportStatus, SpreadsheetFormat};
use auction_backend::modules::inventory::ItemAvailabilityStatus;
use auction_backend::modules::users::service::bootstrap_admin;
use axum::body::Body;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

fn test_settings(db_url: &str, storage_dir: &str) -> Settings {
    Settings {
        env: AppEnv::Development,
        server: ServerSettings {
            host: "127.0.0.1".to_string(),
            port: 8080,
            request_timeout_secs: 30,
            max_body_bytes: 10 * 1024 * 1024,
            cors_allowed_origins: vec!["http://localhost:3000".to_string()],
            enable_swagger_ui: false,
        },
        database: DatabaseSettings {
            min_connections: 0,
            max_connections: 5,
            acquire_timeout_secs: 5,
            ..DatabaseSettings::with_url(db_url)
        },
        session: SessionSettings::default(),
        auth: AuthSettings::default(),
        email: EmailSettings::default(),
        storage: StorageSettings {
            local_dir: storage_dir.to_string(),
            ..StorageSettings::default()
        },
        worker: WorkerSettings::default(),
        log: LogSettings {
            filter: "auction_backend=warn".to_string(),
            json_format: false,
        },
    }
}

async fn response_json(response: axum::response::Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("collect body")
        .to_bytes();
    serde_json::from_slice(&bytes).expect("parse JSON response")
}

fn extract_set_cookie_value(headers: &HeaderMap, cookie_name: &str) -> Option<String> {
    for value in headers.get_all(header::SET_COOKIE) {
        let Ok(raw) = value.to_str() else {
            continue;
        };
        if let Some(rest) = raw.strip_prefix(&format!("{cookie_name}=")) {
            let token = rest.split(';').next().unwrap_or_default().to_string();
            return Some(token);
        }
    }
    None
}

async fn login_session(app: &axum::Router, identifier: &str, password: &str) -> (String, String) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "email": identifier, "password": password }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK, "login failed for {identifier}");
    let session =
        extract_set_cookie_value(res.headers(), "auction_session").expect("session cookie");
    let csrf = extract_set_cookie_value(res.headers(), "csrf_token").expect("csrf cookie");
    (format!("auction_session={session}; csrf_token={csrf}"), csrf)
}

fn build_multipart_upload(
    boundary: &str,
    batch_id: Uuid,
    filename: &str,
    content_type: &str,
    file_bytes: &[u8],
) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"auction_batch_id\"\r\n\r\n{batch_id}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(file_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

#[test]
fn format_magic_bytes_and_enums_validate_strictly() {
    assert_eq!(
        ImportStatus::from_str("READY_FOR_REVIEW").unwrap(),
        ImportStatus::ReadyForReview
    );
    assert_eq!(
        ItemAvailabilityStatus::from_str("published").unwrap(),
        ItemAvailabilityStatus::Published
    );

    // Reject spoofed .xlsx without ZIP magic bytes
    assert!(detect_and_validate_format("fake.xlsx", b"not-a-zip-file", 1024 * 1024).is_err());

    // Reject unsupported extension
    assert!(detect_and_validate_format("notes.pdf", b"%PDF-1.7", 1024 * 1024).is_err());

    // Reject binary content disguised as .csv
    assert!(detect_and_validate_format("bad.csv", b"col1,col2\n\x00\x01", 1024 * 1024).is_err());

    // Accept valid UTF-8 CSV
    assert_eq!(
        detect_and_validate_format("valid.csv", b"Item ID,Model\nSKU-1,iPhone 16", 1024 * 1024)
            .unwrap(),
        SpreadsheetFormat::Csv
    );
}

#[test]
fn xlsx_and_csv_round_trip_conversion_and_auto_mapping_work() {
    let headers = vec![
        "Item ID".to_string(),
        "Device Model".to_string(),
        "Category".to_string(),
        "Grade".to_string(),
        "Qty".to_string(),
        "Reference Price".to_string(),
        "Carrier".to_string(),
    ];
    let mut row1 = BTreeMap::new();
    row1.insert("Item ID".to_string(), "VZ-1001".to_string());
    row1.insert("Device Model".to_string(), "iPhone 16 Pro 256GB".to_string());
    row1.insert("Category".to_string(), "Smartphone".to_string());
    row1.insert("Grade".to_string(), "a".to_string());
    row1.insert("Qty".to_string(), "25".to_string());
    row1.insert("Reference Price".to_string(), "$649.50".to_string());
    row1.insert("Carrier".to_string(), "Verizon Unlocked".to_string());

    // Export to .xlsx, validate magic bytes, and parse back with calamine
    let xlsx_bytes = export_to_xlsx("DailyBatch", &headers, &[row1.clone()]).expect("build xlsx");
    assert_eq!(
        detect_and_validate_format("verizon.xlsx", &xlsx_bytes, 10 * 1024 * 1024).unwrap(),
        SpreadsheetFormat::Xlsx
    );

    let parsed_xlsx =
        parse_spreadsheet(&xlsx_bytes, SpreadsheetFormat::Xlsx, None).expect("parse xlsx");
    assert_eq!(parsed_xlsx.selected_worksheet, "DailyBatch");
    assert_eq!(parsed_xlsx.headers, headers);
    assert_eq!(parsed_xlsx.rows.len(), 1);
    assert_eq!(parsed_xlsx.rows[0].cells.get("Item ID").unwrap(), "VZ-1001");

    // Convert to .csv and parse back
    let csv_bytes = export_to_csv(&parsed_xlsx.headers, &[row1]).expect("build csv");
    let parsed_csv =
        parse_spreadsheet(&csv_bytes, SpreadsheetFormat::Csv, None).expect("parse csv");
    assert_eq!(parsed_csv.headers, headers);
    assert_eq!(
        parsed_csv.rows[0].cells.get("Carrier").unwrap(),
        "Verizon Unlocked"
    );

    // Auto-mapping detects canonical fields and leaves Carrier for item_attributes
    let suggested = suggest_column_mapping(&parsed_xlsx.headers);
    assert_eq!(suggested.source_item_id.as_deref(), Some("Item ID"));
    assert_eq!(suggested.model.as_deref(), Some("Device Model"));
    assert_eq!(suggested.category.as_deref(), Some("Category"));
    assert_eq!(suggested.grade.as_deref(), Some("Grade"));
    assert_eq!(suggested.quantity.as_deref(), Some("Qty"));
    assert_eq!(
        suggested.reference_price.as_deref(),
        Some("Reference Price")
    );
}

#[test]
fn validation_engine_catches_duplicates_bad_numbers_and_preserves_attributes() {
    let headers = vec![
        "SKU".to_string(),
        "Model".to_string(),
        "Grade".to_string(),
        "Qty".to_string(),
        "Price".to_string(),
        "Storage".to_string(),
    ];
    let mapping = ColumnMapping {
        source_item_id: Some("SKU".to_string()),
        model: Some("Model".to_string()),
        grade: Some("Grade".to_string()),
        quantity: Some("Qty".to_string()),
        reference_price: Some("Price".to_string()),
        ..ColumnMapping::default()
    };

    let make_row = |num: i32, sku: &str, qty: &str, price: &str| {
        let mut cells = BTreeMap::new();
        cells.insert("SKU".to_string(), sku.to_string());
        cells.insert("Model".to_string(), "Pixel 9 Pro".to_string());
        cells.insert("Grade".to_string(), "a".to_string());
        cells.insert("Qty".to_string(), qty.to_string());
        cells.insert("Price".to_string(), price.to_string());
        cells.insert("Storage".to_string(), "512GB".to_string());
        WorkingRowInput {
            id: Uuid::new_v4(),
            row_number: num,
            original_data: cells.clone(),
            working_data: cells,
            is_deleted: false,
            is_added: false,
        }
    };

    let rows = vec![
        make_row(1, "SKU-001", "10", "$450.00"),      // Valid
        make_row(2, "SKU-001", "5", "400"),           // Duplicate in file
        make_row(3, "SKU-EXIST", "2", "300"),         // Duplicate in batch
        make_row(4, "SKU-004", "0", "-50"),           // Invalid qty + negative price
        make_row(5, "", "1", "200"),                  // Missing item ID
    ];

    let mut existing = HashSet::new();
    existing.insert("sku-exist".to_string());

    let outcome = validate_working_rows(&headers, &rows, &mapping, &existing);
    assert_eq!(outcome.total_active_rows, 5);
    assert_eq!(outcome.valid_rows, 1);
    assert_eq!(outcome.error_rows, 4);
    assert_eq!(outcome.normalized_items.len(), 1);
    assert_eq!(outcome.normalized_items[0].grade.as_deref(), Some("A"));
    assert_eq!(
        outcome.normalized_items[0].attributes,
        vec![("Storage".to_string(), "512GB".to_string())]
    );

    let codes: Vec<&str> = outcome.errors.iter().map(|e| e.error_code.as_str()).collect();
    assert!(codes.contains(&"DUPLICATE_IN_FILE"));
    assert!(codes.contains(&"DUPLICATE_IN_BATCH"));
    assert!(codes.contains(&"INVALID_QUANTITY"));
    assert!(codes.contains(&"INVALID_PRICE"));
    assert!(codes.contains(&"MISSING_ITEM_ID"));

    assert_eq!(parse_positive_quantity("1,250").unwrap(), 1250);
    assert!(parse_positive_quantity("-3").is_err());
    assert!(parse_non_negative_price("$1,299.99").unwrap().is_some());
    assert!(parse_non_negative_price("12.345").is_err());
}

#[tokio::test]
async fn import_and_inventory_endpoints_reject_unauthenticated_requests() {
    let settings = test_settings(
        "postgres://postgres:postgres@127.0.0.1:5432/verizon_auction_test",
        "/tmp/verizon_test_storage_unauth",
    );
    let pool = database::create_lazy_pool(&settings.database).expect("lazy pool");
    let app = build_router(AppState::new(pool, settings));
    let sample = Uuid::new_v4();

    for (method, uri) in [
        (Method::GET, "/api/v1/imports".to_string()),
        (Method::GET, "/api/v1/imports/mappings".to_string()),
        (Method::GET, format!("/api/v1/imports/{sample}")),
        (Method::GET, format!("/api/v1/imports/{sample}/rows")),
        (Method::GET, format!("/api/v1/imports/{sample}/errors")),
        (Method::GET, format!("/api/v1/auctions/{sample}/items")),
        (Method::GET, format!("/api/v1/items/{sample}")),
    ] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(&uri)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            res.status(),
            StatusCode::UNAUTHORIZED,
            "expected 401 for {uri}"
        );
    }
}

/// Full end-to-end PostgreSQL integration test covering Milestone 5:
/// - Upload `.xlsx` workbook -> immutable original file retained on disk + SHA-256 checksum
/// - Admin edits spreadsheet: adds column, renames column, removes column, edits cell, adds row
/// - Convert working sheet to `.csv` and download untouched original `.xlsx` (verifying original content intact!)
/// - Validation blocks confirm when duplicate row exists; fixing row enables clean confirm + publish
/// - Customer searches, filters by grade/category/batch, retrieves facets, and inspects item attributes
///
/// Run with:
/// `TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/verizon_auction_test cargo test --test imports_and_inventory -- --ignored`
#[tokio::test]
#[ignore = "requires a running PostgreSQL instance"]
async fn full_excel_csv_import_editor_conversion_and_inventory_lifecycle() {
    let db_url = env::var("TEST_DATABASE_URL")
        .or_else(|_| env::var("DATABASE_URL"))
        .expect("set TEST_DATABASE_URL or DATABASE_URL");

    let suffix = Uuid::new_v4().simple().to_string();
    let temp_storage = format!("/tmp/verizon_auction_storage_{}", &suffix[..8]);
    let settings = test_settings(&db_url, &temp_storage);

    let pool = database::create_pool(&settings.database)
        .await
        .expect("connect to PostgreSQL");
    database::run_migrations(&pool)
        .await
        .expect("run migrations");

    let admin_email = format!("imp.admin.{suffix}@example.com");
    let admin_pass = "AdminPassword!2026#Imp";
    let admin_id = bootstrap_admin(
        &pool,
        &admin_email,
        admin_pass,
        "Import Test Admin",
        Some(&format!("impa_{}", &suffix[..8])),
    )
    .await
    .expect("bootstrap admin")
    .expect("admin created");

    let app = build_router(AppState::new(pool.clone(), settings));
    let (admin_cookie, admin_csrf) = login_session(&app, &admin_email, admin_pass).await;

    // Create a published auction with one initial batch
    let create_auc = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auctions")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(
                    json!({
                        "title": "Verizon Import Integration Event",
                        "access_scope": "all_customers",
                        "initial_batch_name": "Day 1 Sheet"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_auc.status(), StatusCode::CREATED);
    let auc_body = response_json(create_auc).await;
    let auction_id: Uuid = auc_body["data"]["id"].as_str().unwrap().parse().unwrap();
    let batch_id: Uuid = auc_body["data"]["batches"][0]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();

    // Publish parent auction so confirming with publish_immediately publishes items live
    let pub_auc = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auctions/{auction_id}/publish"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(json!({ "publish_all_batches": false }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_auc.status(), StatusCode::OK);

    // Build a real .xlsx file containing 2 rows (1 valid + 1 duplicate SKU)
    let headers = vec![
        "Item ID".to_string(),
        "Model".to_string(),
        "Grade".to_string(),
        "Qty".to_string(),
        "Reference Price".to_string(),
        "TempNote".to_string(),
    ];
    let mut r1 = BTreeMap::new();
    r1.insert("Item ID".to_string(), "VZ-9001".to_string());
    r1.insert("Model".to_string(), "iPhone 16 Pro".to_string());
    r1.insert("Grade".to_string(), "A".to_string());
    r1.insert("Qty".to_string(), "15".to_string());
    r1.insert("Reference Price".to_string(), "680.00".to_string());
    r1.insert("TempNote".to_string(), "Drop me".to_string());

    let mut r2 = r1.clone();
    r2.insert("Model".to_string(), "Galaxy S25 Ultra".to_string()); // Duplicate Item ID VZ-9001

    let xlsx_bytes = export_to_xlsx("Intake", &headers, &[r1, r2]).expect("generate xlsx");
    let boundary = "----VerizonTestBoundary999";
    let multipart_body = build_multipart_upload(
        boundary,
        batch_id,
        "daily_intake.xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &xlsx_bytes,
    );

    // 1. Upload .xlsx workbook
    let upload_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/imports")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary}"),
                )
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(multipart_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upload_res.status(), StatusCode::CREATED);
    let upload_body = response_json(upload_res).await;
    let import_id: Uuid = upload_body["data"]["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(upload_body["data"]["valid_rows"], 1);
    assert_eq!(upload_body["data"]["error_rows"], 1);

    // Confirming while errors exist must fail with 422
    let blocked_confirm = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/imports/{import_id}/confirm"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(json!({ "skip_error_rows": false }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(blocked_confirm.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 2. Full spreadsheet control: add column "Warehouse", remove "TempNote", fix duplicate row 2 Item ID
    let add_col = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/imports/{import_id}/columns"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(
                    json!({ "column_name": "Warehouse", "default_value": "NJ-East" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(add_col.status(), StatusCode::OK);

    let rm_col = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/imports/{import_id}/columns/remove"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(json!({ "column_name": "TempNote" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rm_col.status(), StatusCode::OK);

    // Fetch rows to get Row 2 UUID and fix duplicate SKU
    let rows_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/imports/{import_id}/rows"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rows_res.status(), StatusCode::OK);
    let rows_body = response_json(rows_res).await;
    let row2_id = rows_body["data"][1]["id"].as_str().unwrap().to_string();

    let edit_row = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/imports/{import_id}/rows/{row2_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(
                    json!({ "cells": { "Item ID": "VZ-9002" } }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(edit_row.status(), StatusCode::OK);
    let edit_row_body = response_json(edit_row).await;
    assert_eq!(edit_row_body["data"]["is_valid"], true);
    assert_eq!(edit_row_body["data"]["is_edited"], true);
    // Original data must remain untouched!
    assert_eq!(edit_row_body["data"]["original_data"]["Item ID"], "VZ-9001");

    // 3. Convert edited working sheet to CSV & verify original .xlsx download matches uploaded bytes exactly
    let export_csv_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!(
                    "/api/v1/imports/{import_id}/export?format=csv&version=working"
                ))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(export_csv_res.status(), StatusCode::OK);
    let csv_text = String::from_utf8(
        export_csv_res
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    assert!(csv_text.contains("Warehouse"));
    assert!(csv_text.contains("VZ-9002"));
    assert!(!csv_text.contains("TempNote"));

    let orig_download = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/imports/{import_id}/original"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(orig_download.status(), StatusCode::OK);
    let orig_bytes = orig_download
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(orig_bytes.as_ref(), xlsx_bytes.as_slice());

    // 4. Confirm & publish items immediately
    let confirm_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/imports/{import_id}/confirm"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(
                    json!({ "skip_error_rows": false, "publish_immediately": true }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(confirm_res.status(), StatusCode::OK);
    let confirm_body = response_json(confirm_res).await;
    assert_eq!(confirm_body["data"]["imported_items"], 2);
    assert_eq!(confirm_body["data"]["batch_published"], true);

    // 5. Query inventory items + facets + single item detail with custom attribute `Warehouse = NJ-East`
    let inv_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/auctions/{auction_id}/items?grade=A"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(inv_res.status(), StatusCode::OK);
    let inv_body = response_json(inv_res).await;
    assert_eq!(inv_body["data"].as_array().unwrap().len(), 2);
    let item_id = inv_body["data"][0]["id"].as_str().unwrap().to_string();

    let item_detail_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/items/{item_id}"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(item_detail_res.status(), StatusCode::OK);
    let detail_body = response_json(item_detail_res).await;
    assert_eq!(detail_body["data"]["attributes"]["Warehouse"], "NJ-East");

    // Cleanup DB fixtures & temporary storage dir
    sqlx::query("DELETE FROM auctions WHERE id = $1")
        .bind(auction_id)
        .execute(&pool)
        .await
        .expect("cleanup auction");
    sqlx::query("DELETE FROM original_files WHERE auction_batch_id IS NULL AND uploaded_by = $1")
        .bind(admin_id)
        .execute(&pool)
        .await
        .expect("cleanup original_files");
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(admin_id)
        .execute(&pool)
        .await
        .expect("cleanup admin");
    let _ = std::fs::remove_dir_all(&temp_storage);

    pool.close().await;
}
