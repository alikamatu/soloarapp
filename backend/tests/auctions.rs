use std::env;
use std::str::FromStr;

use auction_backend::api::router::build_router;
use auction_backend::api::AppState;
use auction_backend::config::{
    database, AppEnv, AuthSettings, DatabaseSettings, EmailSettings, LogSettings, ServerSettings,
    SessionSettings, Settings, StorageSettings, WorkerSettings,
};
use auction_backend::modules::auctions::service::{
    normalize_and_validate_reference_code, normalize_and_validate_timezone, validate_auction_window,
};
use auction_backend::modules::auctions::{AuctionAccessScope, AuctionStatus, BatchStatus};
use auction_backend::modules::users::service::bootstrap_admin;
use axum::body::Body;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use chrono::{Duration, Utc};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

fn test_settings(db_url: &str) -> Settings {
    Settings {
        env: AppEnv::Development,
        server: ServerSettings {
            host: "127.0.0.1".to_string(),
            port: 8080,
            request_timeout_secs: 30,
            max_body_bytes: 1024 * 1024,
            cors_allowed_origins: vec![
                "http://localhost:3000".to_string(),
                "http://localhost:8088".to_string(),
            ],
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
        storage: StorageSettings::default(),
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

async fn login_session(
    app: &axum::Router,
    identifier: &str,
    password: &str,
) -> (String, String) {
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
    let session = extract_set_cookie_value(res.headers(), "auction_session")
        .expect("auction_session cookie");
    let csrf =
        extract_set_cookie_value(res.headers(), "csrf_token").expect("csrf_token cookie");
    (
        format!("auction_session={session}; csrf_token={csrf}"),
        csrf,
    )
}

#[test]
fn auction_enums_parse_and_round_trip() {
    assert_eq!(AuctionStatus::from_str("draft").unwrap(), AuctionStatus::Draft);
    assert_eq!(
        AuctionStatus::from_str("PUBLISHED").unwrap(),
        AuctionStatus::Published
    );
    assert_eq!(AuctionStatus::from_str("closed").unwrap(), AuctionStatus::Closed);
    assert_eq!(
        AuctionStatus::from_str("archived").unwrap(),
        AuctionStatus::Archived
    );
    assert!(AuctionStatus::from_str("cancelled").is_err());

    assert_eq!(
        AuctionAccessScope::from_str("all_customers").unwrap(),
        AuctionAccessScope::AllCustomers
    );
    assert_eq!(
        AuctionAccessScope::from_str("selected_customers").unwrap(),
        AuctionAccessScope::SelectedCustomers
    );
    assert!(AuctionAccessScope::from_str("public").is_err());

    assert_eq!(BatchStatus::from_str("draft").unwrap(), BatchStatus::Draft);
    assert_eq!(
        BatchStatus::from_str("ready_for_review").unwrap(),
        BatchStatus::ReadyForReview
    );
    assert_eq!(
        BatchStatus::from_str("published").unwrap(),
        BatchStatus::Published
    );
    assert_eq!(BatchStatus::from_str("closed").unwrap(), BatchStatus::Closed);
    assert_eq!(
        BatchStatus::from_str("archived").unwrap(),
        BatchStatus::Archived
    );
    assert!(BatchStatus::from_str("invalid").is_err());
}

#[test]
fn reference_code_normalization_and_validation() {
    assert_eq!(
        normalize_and_validate_reference_code(" vz-2026.q4_01 ").unwrap(),
        "VZ-2026.Q4_01"
    );

    let too_short = normalize_and_validate_reference_code("A").unwrap_err();
    assert_eq!(too_short.code.as_deref(), Some("TOO_SHORT"));

    let too_long = normalize_and_validate_reference_code(&"X".repeat(65)).unwrap_err();
    assert_eq!(too_long.code.as_deref(), Some("TOO_LONG"));

    let bad_chars = normalize_and_validate_reference_code("VZ#2026@1").unwrap_err();
    assert_eq!(bad_chars.code.as_deref(), Some("INVALID_REFERENCE_CODE"));
}

#[test]
fn timezone_validation_accepts_iana_and_rejects_malformed() {
    assert_eq!(normalize_and_validate_timezone("").unwrap(), "UTC");
    assert_eq!(
        normalize_and_validate_timezone("  America/New_York ").unwrap(),
        "America/New_York"
    );
    assert_eq!(
        normalize_and_validate_timezone("Etc/GMT+5").unwrap(),
        "Etc/GMT+5"
    );

    let bad = normalize_and_validate_timezone("America/New York; DROP").unwrap_err();
    assert_eq!(bad.code.as_deref(), Some("INVALID_TIMEZONE"));
}

#[test]
fn auction_window_validation_enforces_close_after_open() {
    let now = Utc::now();
    assert!(validate_auction_window(None, None).is_ok());
    assert!(validate_auction_window(Some(now), None).is_ok());
    assert!(validate_auction_window(None, Some(now)).is_ok());
    assert!(validate_auction_window(Some(now), Some(now + Duration::hours(24))).is_ok());

    let equal = validate_auction_window(Some(now), Some(now)).unwrap_err();
    assert_eq!(equal.code.as_deref(), Some("INVALID_WINDOW"));

    let inverted = validate_auction_window(Some(now), Some(now - Duration::minutes(5))).unwrap_err();
    assert_eq!(inverted.code.as_deref(), Some("INVALID_WINDOW"));
}

#[tokio::test]
async fn auction_endpoints_reject_unauthenticated_requests_with_401() {
    let settings = test_settings("postgres://postgres:postgres@127.0.0.1:5432/verizon_auction_test");
    let pool = database::create_lazy_pool(&settings.database).expect("lazy pool");
    let app = build_router(AppState::new(pool, settings));
    let sample_id = Uuid::new_v4();

    for (method, uri) in [
        (Method::GET, "/api/v1/auctions".to_string()),
        (Method::GET, "/api/v1/auctions/summary".to_string()),
        (Method::POST, "/api/v1/auctions".to_string()),
        (Method::GET, format!("/api/v1/auctions/{sample_id}")),
        (Method::POST, format!("/api/v1/auctions/{sample_id}/publish")),
        (Method::POST, format!("/api/v1/auctions/{sample_id}/close")),
        (Method::POST, format!("/api/v1/auctions/{sample_id}/archive")),
        (Method::GET, format!("/api/v1/auctions/{sample_id}/batches")),
        (Method::GET, format!("/api/v1/auctions/{sample_id}/access")),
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
            "expected 401 for unauthenticated {uri}"
        );
        let body = response_json(res).await;
        assert_eq!(body["error"]["code"], "UNAUTHORIZED");
    }
}

/// Full end-to-end PostgreSQL integration test covering Milestone 4:
/// - Auction creation (with initial daily batch) & duplicate reference_code guard
/// - Publication control rules (`selected_customers` requires >= 1 customer)
/// - Publishing an auction cascades batches & draft items to `published`
/// - Customer access scoping (authorized customer sees auction with scrubbed admin fields; unauthorized customer gets 403)
/// - Batch creation, `draft <-> ready_for_review` toggle, individual batch publish, empty draft batch deletion
/// - Closing an auction cascades batches/items to `closed` and locks `submitted`/`revised` `bid_items`
/// - Archiving blocks `published` auctions, archives `closed` auctions + batches, and makes archived auctions immutable
/// - Live Admin Dashboard summary (`GET /api/v1/auctions/summary`) & immutable audit logs
///
/// Run with:
/// `TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/verizon_auction_test cargo test --test auctions -- --ignored`
#[tokio::test]
#[ignore = "requires a running PostgreSQL instance"]
async fn full_auction_batch_publication_access_close_and_archive_lifecycle() {
    let db_url = env::var("TEST_DATABASE_URL")
        .or_else(|_| env::var("DATABASE_URL"))
        .expect("set TEST_DATABASE_URL or DATABASE_URL");

    let settings = test_settings(&db_url);
    let pool = database::create_pool(&settings.database)
        .await
        .expect("connect to PostgreSQL");
    database::run_migrations(&pool)
        .await
        .expect("run migrations");

    let suffix = Uuid::new_v4().simple().to_string();
    let admin_email = format!("auc.admin.{suffix}@example.com");
    let admin_password = "AdminPassword!2026#Auc";
    let admin_id = bootstrap_admin(
        &pool,
        &admin_email,
        admin_password,
        "Auction Test Admin",
        Some(&format!("auca_{}", &suffix[..8])),
    )
    .await
    .expect("bootstrap admin")
    .expect("new admin created");

    let app = build_router(AppState::new(pool.clone(), settings));
    let (admin_cookie, admin_csrf) = login_session(&app, &admin_email, admin_password).await;

    // Create two active customer accounts via admin API
    let cust_a_email = format!("custa.{suffix}@example.com");
    let cust_b_email = format!("custb.{suffix}@example.com");
    let cust_pass = "CustomerPass!2026#Auc";

    let create_a_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/users")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(
                    json!({
                        "email": cust_a_email,
                        "username": format!("ca_{}", &suffix[..8]),
                        "password": cust_pass,
                        "confirm_password": cust_pass
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_a_res.status(), StatusCode::CREATED);
    let cust_a_id: Uuid = response_json(create_a_res).await["data"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();

    let create_b_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/users")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(
                    json!({
                        "email": cust_b_email,
                        "username": format!("cb_{}", &suffix[..8]),
                        "password": cust_pass,
                        "confirm_password": cust_pass
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_b_res.status(), StatusCode::CREATED);
    let cust_b_id: Uuid = response_json(create_b_res).await["data"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();

    let (cust_a_cookie, _) = login_session(&app, &cust_a_email, cust_pass).await;
    let (cust_b_cookie, _) = login_session(&app, &cust_b_email, cust_pass).await;

    // 1. Create a restricted draft auction with an initial daily batch
    let ref_code = format!("VZ-{}", &suffix[..10]).to_ascii_uppercase();
    let opens_at = Utc::now() + Duration::hours(1);
    let closes_at = Utc::now() + Duration::hours(36);

    let create_auc_res = app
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
                        "title": "Verizon Wireless Q4 Flagship Batch",
                        "reference_code": ref_code,
                        "description": "Restricted wholesale inventory event",
                        "access_scope": "selected_customers",
                        "timezone": "America/New_York",
                        "opens_at": opens_at,
                        "closes_at": closes_at,
                        "initial_batch_name": "Day 1 Intake",
                        "initial_batch_date": "2026-12-20"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_auc_res.status(), StatusCode::CREATED);
    let create_auc_body = response_json(create_auc_res).await;
    let auction_id: Uuid = create_auc_body["data"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(create_auc_body["data"]["status"], "draft");
    assert_eq!(create_auc_body["data"]["access_scope"], "selected_customers");
    assert_eq!(create_auc_body["data"]["batches"].as_array().unwrap().len(), 1);
    let batch1_id: Uuid = create_auc_body["data"]["batches"][0]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();

    // Duplicate reference_code must be rejected with 422
    let dup_res = app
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
                        "title": "Duplicate Reference Auction",
                        "reference_code": ref_code
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_res.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 2. Publishing selected_customers with 0 assigned customers must fail (422)
    let bad_publish_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auctions/{auction_id}/publish"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(json!({ "publish_all_batches": true }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_publish_res.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 3. Assign Customer A via PUT /access
    let access_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri(format!("/api/v1/auctions/{auction_id}/access"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(
                    json!({
                        "access_scope": "selected_customers",
                        "customer_ids": [cust_a_id]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(access_res.status(), StatusCode::OK);
    let access_body = response_json(access_res).await;
    assert_eq!(access_body["data"]["customers"].as_array().unwrap().len(), 1);

    // Seed a draft inventory item in Batch 1 so we verify publish & close cascades end-to-end
    let item_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO auction_items (
            auction_id, auction_batch_id, source_item_id, source_row_number,
            model, category, grade, quantity, availability_status
        )
        VALUES ($1, $2, $3, 1, 'iPhone 16 Pro 256GB', 'Smartphone', 'A', 10, 'draft')
        RETURNING id
        "#,
    )
    .bind(auction_id)
    .bind(batch1_id)
    .bind(format!("SKU-{}", &suffix[..8]))
    .fetch_one(&pool)
    .await
    .expect("seed draft item");

    // 4. Publish the auction -> cascades Batch 1 and item to `published`
    let pub_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auctions/{auction_id}/publish"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(json!({ "publish_all_batches": true }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_res.status(), StatusCode::OK);
    let pub_body = response_json(pub_res).await;
    assert_eq!(pub_body["data"]["auction"]["status"], "published");
    assert_eq!(pub_body["data"]["affected_batches"], 1);
    assert_eq!(pub_body["data"]["affected_items"], 1);

    // 5. Verify customer visibility scoping & admin field scrubbing
    let cust_a_list = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/auctions?search={ref_code}"))
                .header(header::COOKIE, &cust_a_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cust_a_list.status(), StatusCode::OK);
    let cust_a_list_body = response_json(cust_a_list).await;
    assert_eq!(cust_a_list_body["data"].as_array().unwrap().len(), 1);
    assert_eq!(cust_a_list_body["data"][0]["selected_customer_count"], 0);
    assert!(cust_a_list_body["data"][0]["created_by_email"].is_null());

    let cust_a_detail = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/auctions/{auction_id}"))
                .header(header::COOKIE, &cust_a_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cust_a_detail.status(), StatusCode::OK);
    let cust_a_detail_body = response_json(cust_a_detail).await;
    assert!(cust_a_detail_body["data"]["selected_customers"]
        .as_array()
        .unwrap()
        .is_empty());

    let cust_b_list = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/auctions?search={ref_code}"))
                .header(header::COOKIE, &cust_b_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cust_b_list.status(), StatusCode::OK);
    assert!(response_json(cust_b_list).await["data"]
        .as_array()
        .unwrap()
        .is_empty());

    let cust_b_detail = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/auctions/{auction_id}"))
                .header(header::COOKIE, &cust_b_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cust_b_detail.status(), StatusCode::FORBIDDEN);

    // Customers must be rejected from admin endpoints
    let cust_summary = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auctions/summary")
                .header(header::COOKIE, &cust_a_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cust_summary.status(), StatusCode::FORBIDDEN);

    // 6. Create Batch 2, toggle ready_for_review, publish Batch 2; create & delete empty Batch 3
    let batch2_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auctions/{auction_id}/batches"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(
                    json!({ "batch_name": "Day 2 Supplemental", "batch_date": "2026-12-21" })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(batch2_res.status(), StatusCode::CREATED);
    let batch2_id: Uuid = response_json(batch2_res).await["data"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();

    let review_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/auctions/{auction_id}/batches/{batch2_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(json!({ "status": "ready_for_review" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(review_res.status(), StatusCode::OK);
    assert_eq!(response_json(review_res).await["data"]["status"], "ready_for_review");

    let pub_batch2_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!(
                    "/api/v1/auctions/{auction_id}/batches/{batch2_id}/publish"
                ))
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_batch2_res.status(), StatusCode::OK);
    assert_eq!(response_json(pub_batch2_res).await["data"]["status"], "published");

    let batch3_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auctions/{auction_id}/batches"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(json!({ "batch_name": "Temporary Draft" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(batch3_res.status(), StatusCode::CREATED);
    let batch3_id: Uuid = response_json(batch3_res).await["data"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();

    let del_batch3_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/api/v1/auctions/{auction_id}/batches/{batch3_id}"))
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_batch3_res.status(), StatusCode::NO_CONTENT);

    // 7. Seed a submitted bid by Customer A to verify bid locking when auction closes
    let bid_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO bids (auction_id, customer_id, submission_type)
        VALUES ($1, $2, 'individual')
        RETURNING id
        "#,
    )
    .bind(auction_id)
    .bind(cust_a_id)
    .fetch_one(&pool)
    .await
    .expect("seed bid");

    let bid_item_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO bid_items (bid_id, auction_id, auction_item_id, customer_id, amount, status)
        VALUES ($1, $2, $3, $4, 525.00, 'submitted')
        RETURNING id
        "#,
    )
    .bind(bid_id)
    .bind(auction_id)
    .bind(item_id)
    .bind(cust_a_id)
    .fetch_one(&pool)
    .await
    .expect("seed bid_item");

    // Archiving a published auction must fail (422)
    let early_archive = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auctions/{auction_id}/archive"))
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(early_archive.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 8. Close the published auction -> closes both batches + item and locks bid_item
    let close_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auctions/{auction_id}/close"))
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(close_res.status(), StatusCode::OK);
    let close_body = response_json(close_res).await;
    assert_eq!(close_body["data"]["auction"]["status"], "closed");
    assert_eq!(close_body["data"]["affected_batches"], 2);
    assert_eq!(close_body["data"]["affected_items"], 1);
    assert_eq!(close_body["data"]["locked_bids"], 1);

    let locked_status: String =
        sqlx::query_scalar("SELECT status FROM bid_items WHERE id = $1")
            .bind(bid_item_id)
            .fetch_one(&pool)
            .await
            .expect("query bid_item status");
    assert_eq!(locked_status, "locked");

    // 9. Archive the closed auction -> cascades batches to archived & makes auction immutable
    let archive_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/auctions/{auction_id}/archive"))
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(archive_res.status(), StatusCode::OK);
    let archive_body = response_json(archive_res).await;
    assert_eq!(archive_body["data"]["auction"]["status"], "archived");
    assert_eq!(archive_body["data"]["affected_batches"], 2);

    let edit_archived = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/auctions/{auction_id}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(json!({ "title": "Should Fail" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(edit_archived.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 10. Dashboard summary returns aggregated counts and recent activity
    let summary_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auctions/summary")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(summary_res.status(), StatusCode::OK);
    let summary_body = response_json(summary_res).await;
    assert!(summary_body["data"]["stats"]["archived_auctions"].as_u64().unwrap() >= 1);
    assert!(!summary_body["data"]["recent_activity"]
        .as_array()
        .unwrap()
        .is_empty());

    // Cleanup test fixtures in foreign-key safe order
    sqlx::query("DELETE FROM bids WHERE id = $1")
        .bind(bid_id)
        .execute(&pool)
        .await
        .expect("cleanup bid");
    sqlx::query("DELETE FROM auctions WHERE id = $1")
        .bind(auction_id)
        .execute(&pool)
        .await
        .expect("cleanup auction");
    sqlx::query("DELETE FROM users WHERE id IN ($1, $2, $3)")
        .bind(admin_id)
        .bind(cust_a_id)
        .bind(cust_b_id)
        .execute(&pool)
        .await
        .expect("cleanup users");

    pool.close().await;
}
