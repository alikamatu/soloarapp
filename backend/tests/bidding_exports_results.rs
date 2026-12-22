use std::collections::{BTreeMap, HashSet};
use std::env;

use auction_backend::api::router::build_router;
use auction_backend::api::AppState;
use auction_backend::config::{
    database, AppEnv, AuthSettings, DatabaseSettings, EmailSettings, LogSettings, ServerSettings,
    SessionSettings, Settings, StorageSettings, WorkerSettings,
};
use auction_backend::modules::bidding::service::{
    build_customer_bid_filename, compute_deducted_unit_price, format_money, original_filename_stem,
    parse_non_negative_deduction, parse_positive_offer_price,
};
use rust_decimal::Decimal;
use auction_backend::modules::exports::generator::{
    filter_excluded_columns, generate_csv_bytes, generate_xlsx_workbook, resolve_export_filename,
    ExportSheetPayload,
};
use auction_backend::modules::exports::ExportFileFormat;
use auction_backend::modules::imports::parser::{
    export_to_xlsx, parse_spreadsheet, suggest_column_mapping,
};
use auction_backend::modules::imports::SpreadsheetFormat;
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
    fields: &[(&str, String)],
    filename: &str,
    content_type: &str,
    file_bytes: &[u8],
) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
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
fn verizon_auto_mapper_selects_listing_id_and_offer_price_column() {
    let verizon_headers = vec![
        "Listing Id".to_string(),
        "OEM".to_string(),
        "SKU".to_string(),
        "Description".to_string(),
        "Disposition".to_string(),
        "Quantity".to_string(),
        "Unit Offer Price".to_string(),
    ];

    let mapping = suggest_column_mapping(&verizon_headers);
    assert_eq!(mapping.source_item_id.as_deref(), Some("Listing Id"));
    assert_eq!(mapping.category.as_deref(), Some("OEM"));
    assert_eq!(mapping.grade.as_deref(), Some("Disposition"));
    assert_eq!(mapping.description.as_deref(), Some("Description"));
    assert_eq!(mapping.quantity.as_deref(), Some("Quantity"));
    assert_eq!(
        mapping.offer_price_column.as_deref(),
        Some("Unit Offer Price")
    );
    assert_eq!(
        mapping.reference_price, None,
        "Unit Offer Price must never be misclassified as reference_price"
    );
}

#[test]
fn offer_price_validation_and_filename_helpers_work_cleanly() {
    assert_eq!(
        format_money(parse_positive_offer_price("$245.50").unwrap()),
        "245.50"
    );
    assert_eq!(
        format_money(parse_positive_offer_price("1,250").unwrap()),
        "1250.00"
    );
    assert!(parse_positive_offer_price("0").is_err());
    assert!(parse_positive_offer_price("-10").is_err());
    assert!(parse_positive_offer_price("10.123").is_err());
    assert!(parse_positive_offer_price("").is_err());

    assert_eq!(original_filename_stem("122126-4I.xlsx"), "122126-4I");
    assert_eq!(
        build_customer_bid_filename("122126-4I.xlsx", "alex_buyer", "xlsx"),
        "122126-4I_alex_buyer.xlsx"
    );
    assert_eq!(
        resolve_export_filename(
            Some("Verizon Final Submission"),
            "{original_name}_highest",
            "122126-4I",
            "VZ-1221",
            None,
            ExportFileFormat::Xlsx
        ),
        "Verizon Final Submission.xlsx"
    );
    assert_eq!(
        resolve_export_filename(
            None,
            "{original_name}_highest_bids",
            "122126-4I",
            "VZ-1221",
            None,
            ExportFileFormat::Csv
        ),
        "122126-4I_highest_bids.csv"
    );
}

#[test]
fn multi_sheet_xlsx_and_column_exclusion_roundtrip() {
    let all_cols = vec![
        "Listing Id".to_string(),
        "OEM".to_string(),
        "SKU".to_string(),
        "Description".to_string(),
        "Disposition".to_string(),
        "Quantity".to_string(),
        "Unit Offer Price".to_string(),
        "Username".to_string(),
        "Bid Count".to_string(),
    ];

    let excluded = vec!["Username".to_string(), "Bid Count".to_string()];
    let verizon_cols = filter_excluded_columns(&all_cols, &excluded);
    assert_eq!(verizon_cols.len(), 7);
    assert!(!verizon_cols.contains(&"Username".to_string()));

    let mut row1 = BTreeMap::new();
    row1.insert("Listing Id".to_string(), "10935073".to_string());
    row1.insert("OEM".to_string(), "APPLE".to_string());
    row1.insert("SKU".to_string(), "MGF53LL/A".to_string());
    row1.insert("Description".to_string(), "IPHONE 12 64 WHITE".to_string());
    row1.insert("Disposition".to_string(), "DNC".to_string());
    row1.insert("Quantity".to_string(), "90".to_string());
    row1.insert("Unit Offer Price".to_string(), "215.50".to_string());

    let sheet1 = ExportSheetPayload {
        sheet_name: "122126-4I".to_string(),
        headers: verizon_cols.clone(),
        rows: vec![row1.clone()],
        money_columns: HashSet::from(["Unit Offer Price".to_string()]),
        integer_columns: HashSet::from(["Quantity".to_string()]),
    };

    let mut row2 = row1.clone();
    row2.insert("Listing Id".to_string(), "10930113".to_string());
    let sheet2 = ExportSheetPayload {
        sheet_name: "122126-3T".to_string(),
        headers: verizon_cols.clone(),
        rows: vec![row2],
        money_columns: HashSet::from(["Unit Offer Price".to_string()]),
        integer_columns: HashSet::from(["Quantity".to_string()]),
    };

    let xlsx = generate_xlsx_workbook(&[sheet1, sheet2]).expect("multi-sheet xlsx");
    let parsed_4i = parse_spreadsheet(&xlsx, SpreadsheetFormat::Xlsx, Some("122126-4I"))
        .expect("parse sheet 122126-4I");
    assert_eq!(parsed_4i.available_worksheets, vec!["122126-4I", "122126-3T"]);
    assert_eq!(parsed_4i.headers, verizon_cols);
    assert_eq!(parsed_4i.rows[0].cells.get("Listing Id").unwrap(), "10935073");

    let csv = generate_csv_bytes(&verizon_cols, &[row1]).expect("csv");
    let parsed_csv = parse_spreadsheet(&csv, SpreadsheetFormat::Csv, None).expect("parse csv");
    assert_eq!(parsed_csv.headers, verizon_cols);
}

#[test]
fn invisible_deduction_precedence_option_a_skip_and_add_back_work() {
    // 1. Global deduction applied when no per-file override exists ($250 - $10 = $240)
    let global_only = compute_deducted_unit_price(
        Decimal::from(250),
        None,
        Some(Decimal::from(10)),
    );
    assert_eq!(global_only.scope, "global");
    assert_eq!(format_money(global_only.applied_deduction), "10.00");
    assert_eq!(format_money(global_only.adjusted_unit_price), "240.00");
    assert!(!global_only.deduction_skipped);
    // Adding back the invisible deduction after Verizon awards $240 restores $250.00
    assert_eq!(
        format_money(global_only.adjusted_unit_price + global_only.applied_deduction),
        "250.00"
    );

    // 2. Per-file override takes precedence over global ($250 - $15 = $235)
    let per_file = compute_deducted_unit_price(
        Decimal::from(250),
        Some(Decimal::from(15)),
        Some(Decimal::from(10)),
    );
    assert_eq!(per_file.scope, "per_file");
    assert_eq!(format_money(per_file.applied_deduction), "15.00");
    assert_eq!(format_money(per_file.adjusted_unit_price), "235.00");
    assert!(!per_file.deduction_skipped);

    // 3. Explicit per-file $0.00 exempts the file even when a Global deduction exists
    let exempt = compute_deducted_unit_price(
        Decimal::from(250),
        Some(Decimal::ZERO),
        Some(Decimal::from(10)),
    );
    assert_eq!(exempt.scope, "per_file");
    assert_eq!(format_money(exempt.applied_deduction), "0.00");
    assert_eq!(format_money(exempt.adjusted_unit_price), "250.00");
    assert!(!exempt.deduction_skipped);

    // 4. Option A low-price safety guard: when customer bid <= deduction ($6 <= $10), skip deduction!
    let skipped = compute_deducted_unit_price(
        Decimal::from(6),
        None,
        Some(Decimal::from(10)),
    );
    assert_eq!(skipped.scope, "global");
    assert_eq!(format_money(skipped.configured_deduction), "10.00");
    assert_eq!(format_money(skipped.applied_deduction), "0.00");
    assert_eq!(format_money(skipped.adjusted_unit_price), "6.00");
    assert!(skipped.deduction_skipped);

    // 5. Deduction input parsing
    assert_eq!(
        format_money(parse_non_negative_deduction("$12.50").unwrap()),
        "12.50"
    );
    assert_eq!(
        format_money(parse_non_negative_deduction("0").unwrap()),
        "0.00"
    );
    assert!(parse_non_negative_deduction("-5").is_err());
}

#[tokio::test]
async fn end_to_end_verizon_bidding_aggregation_export_snapshot_and_won_matching() {
    let Ok(db_url) = env::var("TEST_DATABASE_URL") else {
        eprintln!("skipping DB bidding/exports/results integration test: TEST_DATABASE_URL not set");
        return;
    };

    let temp_storage = env::temp_dir().join(format!("soloarapp_m6_test_{}", Uuid::new_v4()));
    let settings = test_settings(&db_url, temp_storage.to_str().unwrap());
    let pool = database::create_pool(&settings.database)
        .await
        .expect("connect test db");
    database::run_migrations(&pool)
        .await
        .expect("run migrations");

    let suffix = Uuid::new_v4().simple().to_string();
    let admin_email = format!("admin_m6_{suffix}@example.com");
    let admin_user = format!("admin_m6_{}", &suffix[..8]);
    let admin_pass = "AdminPass!2026#M6";

    bootstrap_admin(
        &pool,
        &admin_email,
        admin_pass,
        "M6 Admin",
        Some(&admin_user),
    )
    .await
    .expect("bootstrap admin");

    let state = AppState::new(pool.clone(), settings);
    let app = build_router(state);
    let (admin_cookie, admin_csrf) = login_session(&app, &admin_email, admin_pass).await;

    // 1. Create two customer accounts
    let buyer_a_email = format!("buyera_{suffix}@example.com");
    let buyer_a_username = format!("buyera_{}", &suffix[..6]);
    let buyer_b_email = format!("buyerb_{suffix}@example.com");
    let buyer_b_username = format!("buyerb_{}", &suffix[..6]);
    let buyer_pass = "BuyerPass!2026#M6";

    for (email, uname, full_name) in [
        (&buyer_a_email, &buyer_a_username, "Buyer Alpha"),
        (&buyer_b_email, &buyer_b_username, "Buyer Beta"),
    ] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/v1/users")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &admin_cookie)
                    .header("X-CSRF-Token", &admin_csrf)
                    .body(Body::from(
                        json!({
                            "email": email,
                            "username": uname,
                            "full_name": full_name,
                            "password": buyer_pass,
                            "role": "customer"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
    }

    let (buyer_a_cookie, buyer_a_csrf) = login_session(&app, &buyer_a_email, buyer_pass).await;
    let (buyer_b_cookie, buyer_b_csrf) = login_session(&app, &buyer_b_email, buyer_pass).await;

    // 2. Create auction + daily batch
    let create_auction = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auctions")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .body(Body::from(
                    json!({
                        "title": format!("Verizon Daily Event {}", &suffix[..6]),
                        "reference_code": format!("VZ-{}", &suffix[..8].to_ascii_uppercase()),
                        "access_scope": "all_customers"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_auction.status(), StatusCode::CREATED);
    let auction_id = Uuid::parse_str(
        response_json(create_auction).await["data"]["id"]
            .as_str()
            .unwrap(),
    )
    .unwrap();

    let create_batch = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auctions/{auction_id}/batches"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .body(Body::from(json!({ "batch_name": "Dec 21 Batch" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_batch.status(), StatusCode::CREATED);
    let batch_id = Uuid::parse_str(
        response_json(create_batch).await["data"]["id"]
            .as_str()
            .unwrap(),
    )
    .unwrap();

    // 3. Upload two Verizon-format spreadsheets (122126-4I.xlsx & 122126-3T.xlsx)
    let vz_headers = vec![
        "Listing Id".to_string(),
        "OEM".to_string(),
        "SKU".to_string(),
        "Description".to_string(),
        "Disposition".to_string(),
        "Quantity".to_string(),
        "Unit Offer Price".to_string(),
    ];

    let make_vz_row = |id: &str, sku: &str, desc: &str, disp: &str, qty: &str| {
        let mut r = BTreeMap::new();
        r.insert("Listing Id".to_string(), id.to_string());
        r.insert("OEM".to_string(), "APPLE".to_string());
        r.insert("SKU".to_string(), sku.to_string());
        r.insert("Description".to_string(), desc.to_string());
        r.insert("Disposition".to_string(), disp.to_string());
        r.insert("Quantity".to_string(), qty.to_string());
        r.insert("Unit Offer Price".to_string(), String::new());
        r
    };

    let xlsx_4i = export_to_xlsx(
        "122126-4I",
        &vz_headers,
        &[
            make_vz_row("10935073", "MGF53LL/A", "IPHONE 12 64 WHITE", "DNC", "90"),
            make_vz_row("10935081", "MTLV3LL/A", "IPHONE 15 128 GB BLACK", "DNC", "71"),
        ],
    )
    .unwrap();

    let xlsx_3t = export_to_xlsx(
        "122126-3T",
        &vz_headers,
        &[make_vz_row(
            "10930113",
            "MU683LL/A",
            "IPHONE 15 PRO MAX 256",
            "DND",
            "95",
        )],
    )
    .unwrap();

    let mut import_ids = Vec::new();
    for (fname, bytes) in [("122126-4I.xlsx", xlsx_4i), ("122126-3T.xlsx", xlsx_3t)] {
        let boundary = "----VerizonM6Boundary";
        let body = build_multipart_upload(
            boundary,
            &[("auction_batch_id", batch_id.to_string())],
            fname,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            &bytes,
        );
        let up = app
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
                    .header("X-CSRF-Token", &admin_csrf)
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(up.status(), StatusCode::CREATED);
        let up_json = response_json(up).await;
        assert_eq!(
            up_json["data"]["column_mapping"]["source_item_id"],
            "Listing Id"
        );
        assert_eq!(
            up_json["data"]["column_mapping"]["offer_price_column"],
            "Unit Offer Price"
        );
        let imp_id = Uuid::parse_str(up_json["data"]["id"].as_str().unwrap()).unwrap();
        import_ids.push(imp_id);

        // Confirm & publish each import
        let conf = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/api/v1/imports/{imp_id}/confirm"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &admin_cookie)
                    .header("X-CSRF-Token", &admin_csrf)
                    .body(Body::from(json!({ "publish_items": true }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(conf.status(), StatusCode::OK);
    }

    // Publish batch and auction
    let pub_batch = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auctions/{auction_id}/batches/{batch_id}/publish"))
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_batch.status(), StatusCode::OK);

    let pub_auc = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auctions/{auction_id}/publish"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .body(Body::from(json!({}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_auc.status(), StatusCode::OK);

    // 4. Customer A views bid sheets & rows, drafts across BOTH files, then submits in BULK!
    let sheets_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/auctions/{auction_id}/bid-sheets"))
                .header(header::COOKIE, &buyer_a_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sheets_res.status(), StatusCode::OK);
    let sheets_json = response_json(sheets_res).await;
    assert_eq!(sheets_json["data"]["sheets"].as_array().unwrap().len(), 2);

    let imp_4i = import_ids[0];
    let imp_3t = import_ids[1];

    let rows_4i = response_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(format!("/api/v1/auctions/{auction_id}/bid-sheets/{imp_4i}/rows"))
                    .header(header::COOKIE, &buyer_a_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let item_5073 = rows_4i["data"][0]["auction_item_id"].as_str().unwrap().to_string();
    let item_5081 = rows_4i["data"][1]["auction_item_id"].as_str().unwrap().to_string();

    let rows_3t = response_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(format!("/api/v1/auctions/{auction_id}/bid-sheets/{imp_3t}/rows"))
                    .header(header::COOKIE, &buyer_a_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let item_0113 = rows_3t["data"][0]["auction_item_id"].as_str().unwrap().to_string();

    // Buyer A saves drafts on both 122126-4I and 122126-3T
    for (imp, entries) in [
        (
            imp_4i,
            json!([
                { "auction_item_id": item_5073, "unit_offer_price": "220.00" },
                { "auction_item_id": item_5081, "unit_offer_price": "410.00" }
            ]),
        ),
        (
            imp_3t,
            json!([
                { "auction_item_id": item_0113, "unit_offer_price": "650.00" }
            ]),
        ),
    ] {
        let save = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri(format!("/api/v1/auctions/{auction_id}/bid-sheets/{imp}/drafts"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, &buyer_a_cookie)
                    .header("X-CSRF-Token", &buyer_a_csrf)
                    .body(Body::from(json!({ "entries": entries }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(save.status(), StatusCode::OK);
    }

    // Buyer A submits BULK across all files
    let bulk_a = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/bids/bulk")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &buyer_a_cookie)
                .header("X-CSRF-Token", &buyer_a_csrf)
                .body(Body::from(json!({ "auction_id": auction_id }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bulk_a.status(), StatusCode::OK);
    let bulk_a_json = response_json(bulk_a).await;
    assert_eq!(bulk_a_json["data"]["total_submitted"], 3);
    assert_eq!(bulk_a_json["data"]["submitted_username"], buyer_a_username);

    // 5. Buyer B checks 122126-4I (must NOT see Buyer A's bids!) and submits single-file bids:
    //    Outbids Buyer A on 10935073 ($250 > $220) and ties on 10935081 ($410 == $410)
    let buyer_b_rows = response_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(format!("/api/v1/auctions/{auction_id}/bid-sheets/{imp_4i}/rows"))
                    .header(header::COOKIE, &buyer_b_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert!(buyer_b_rows["data"][0]["submitted_amount"].is_null());

    let submit_b = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/bids/sheets/{imp_4i}/submit"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &buyer_b_cookie)
                .header("X-CSRF-Token", &buyer_b_csrf)
                .body(Body::from(
                    json!({
                        "entries": [
                            { "auction_item_id": item_5073, "unit_offer_price": "250.00" },
                            { "auction_item_id": item_5081, "unit_offer_price": "410.00" }
                        ]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(submit_b.status(), StatusCode::OK);

    // 6. Admin verifies Aggregated Highest Bids:
    //    10935073 -> Buyer B ($250.00)
    //    10935081 -> Buyer A ($410.00, earliest timestamp tie-breaker, has_tie = true)
    //    10930113 -> Buyer A ($650.00)
    let agg_res = response_json(
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(format!("/api/v1/admin/auctions/{auction_id}/aggregated-bids"))
                    .header(header::COOKIE, &admin_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    let agg_items = agg_res["data"].as_array().unwrap();
    let row_5073 = agg_items
        .iter()
        .find(|r| r["source_item_id"] == "10935073")
        .unwrap();
    assert_eq!(row_5073["winning_username"], buyer_b_username);
    assert_eq!(row_5073["winning_unit_price"], "250.00");

    let row_5081 = agg_items
        .iter()
        .find(|r| r["source_item_id"] == "10935081")
        .unwrap();
    assert_eq!(row_5081["winning_username"], buyer_a_username);
    assert_eq!(row_5081["has_tie"], true);

    // 7. Admin sets invisible deductions: Global $10.00 across all files, AND Per-File $15.00 on 122126-3T
    //    10935073 (in 122126-4I): Buyer B $250 - $10 global = $240 sent to Verizon
    //    10930113 (in 122126-3T): Buyer A $650 - $15 file override = $635 sent to Verizon
    let ded_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(format!("/api/v1/admin/auctions/{auction_id}/deductions"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .body(Body::from(
                    json!({
                        "global_deduction": "10.00",
                        "file_deductions": [
                            { "import_id": imp_3t, "deduction_amount": "15.00" }
                        ],
                        "notes": "Daily invisible spread"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ded_res.status(), StatusCode::OK);

    // 8. Admin creates custom Aggregated Export EXCLUDING `Username` & deduction columns (clean Verizon file)
    //    Verizon receives $240 (10935073) and $635 (10930113), while `highest_bid_snapshots` invisibly retains
    //    the $10 and $15 deductions + winning usernames!
    let exp_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/exports")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .body(Body::from(
                    json!({
                        "auction_id": auction_id,
                        "export_type": "aggregated_highest",
                        "format": "xlsx",
                        "filename": "Verizon_Clean_Submit",
                        "excluded_columns": [
                            "Username",
                            "Customer Highest Bid",
                            "Invisible Deduction",
                            "Estimated Margin",
                            "Bid Count",
                            "Runner-Up Price",
                            "Extended Total",
                            "Tie Flag",
                            "Source File"
                        ],
                        "include_unbid_rows": true,
                        "multi_sheet": true,
                        "apply_deductions": true,
                        "save_as_default": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(exp_res.status(), StatusCode::CREATED);
    let exp_json = response_json(exp_res).await;
    assert_eq!(exp_json["data"]["filename"], "Verizon_Clean_Submit.xlsx");
    assert_eq!(exp_json["data"]["snapshot_count"], 3);
    let export_id = exp_json["data"]["id"].as_str().unwrap().to_string();

    // 9. Admin uploads Verizon's returned Won-Bids CSV at Verizon's awarded prices ($240 and $635)
    //    and verifies automatic add-back restores $250 (Buyer B) and $650 (Buyer A) with 0 mismatches!
    let won_csv = b"Listing Id,Unit Offer Price\n10935073,240.00\n10930113,635.00\n";
    let won_boundary = "----VerizonWonBoundary";
    let won_body = build_multipart_upload(
        won_boundary,
        &[
            ("auction_id", auction_id.to_string()),
            ("export_id", export_id.clone()),
        ],
        "verizon_won_122126.csv",
        "text/csv",
        won_csv,
    );
    let won_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/results/match-won-bids")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={won_boundary}"),
                )
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .body(Body::from(won_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(won_res.status(), StatusCode::OK);
    let won_json = response_json(won_res).await;
    assert_eq!(won_json["data"]["matched_won_count"], 2);
    assert_eq!(won_json["data"]["unmatched_count"], 0);
    assert_eq!(won_json["data"]["price_mismatch_count"], 0);
    let matched_5073 = won_json["data"]["matched_rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["listing_id"] == "10935073")
        .unwrap();
    assert_eq!(matched_5073["verizon_won_price"], "240.00");
    assert_eq!(matched_5073["deduction_added_back"], "10.00");
    assert_eq!(matched_5073["restored_customer_price"], "250.00");
    assert_eq!(
        won_json["data"]["winners_by_customer"].as_array().unwrap().len(),
        2
    );

    let _ = std::fs::remove_dir_all(&temp_storage);
}
