use std::env;

use auction_backend::api::router::build_router;
use auction_backend::api::AppState;
use auction_backend::config::{
    database, AppEnv, AuthSettings, DatabaseSettings, EmailSettings, LogSettings, ServerSettings,
    SessionSettings, Settings, StorageSettings, WorkerSettings,
};
use auction_backend::modules::audit::model::{classify_severity, CRITICAL_ACTIONS, WARNING_ACTIONS};
use auction_backend::modules::audit::{actions, AuditCategory, AuditSeverity};
use auction_backend::modules::users::service::bootstrap_admin;
use axum::body::Body;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

#[test]
fn audit_action_classification_and_catalog_are_consistent() {
    assert!(
        actions::ALL.len() >= 64,
        "expected comprehensive audit action catalog, got {}",
        actions::ALL.len()
    );

    // Every critical & warning action must exist in actions::ALL.
    for action in CRITICAL_ACTIONS {
        assert!(
            actions::ALL.contains(action),
            "CRITICAL_ACTIONS entry '{action}' missing from actions::ALL"
        );
    }
    for action in WARNING_ACTIONS {
        assert!(
            actions::ALL.contains(action),
            "WARNING_ACTIONS entry '{action}' missing from actions::ALL"
        );
    }

    // Security and failed auth actions map to Critical severity & Security/Auth categories.
    assert_eq!(
        classify_severity(actions::SECURITY_ACCESS_DENIED, &json!({})),
        AuditSeverity::Critical
    );
    assert_eq!(
        classify_severity(actions::SECURITY_CSRF_REJECTED, &json!({})),
        AuditSeverity::Critical
    );
    assert_eq!(
        classify_severity(actions::SECURITY_RATE_LIMITED, &json!({})),
        AuditSeverity::Critical
    );
    assert_eq!(
        classify_severity(actions::AUTH_LOGIN_FAILED, &json!({})),
        AuditSeverity::Critical
    );

    // Account suspension escalates `user.status_updated` to Critical; reactivation stays Warning.
    assert_eq!(
        classify_severity(
            actions::USER_STATUS_UPDATED,
            &json!({ "new_status": "suspended" })
        ),
        AuditSeverity::Critical
    );
    assert_eq!(
        classify_severity(
            actions::USER_STATUS_UPDATED,
            &json!({ "new_status": "active" })
        ),
        AuditSeverity::Warning
    );

    // High-impact operational & pricing actions classify as Warning.
    assert_eq!(
        classify_severity(actions::BID_DEDUCTIONS_UPDATED, &json!({})),
        AuditSeverity::Warning
    );
    assert_eq!(
        classify_severity(actions::BID_DEDUCTIONS_CLEARED, &json!({})),
        AuditSeverity::Warning
    );
    assert_eq!(
        classify_severity(actions::EXPORT_SNAPSHOT_DOWNLOADED, &json!({})),
        AuditSeverity::Warning
    );
    assert_eq!(
        classify_severity(actions::AUDIT_EXPORTED, &json!({})),
        AuditSeverity::Warning
    );

    // Standard operational actions classify as Info.
    assert_eq!(
        classify_severity(actions::AUTH_LOGIN_SUCCEEDED, &json!({})),
        AuditSeverity::Info
    );
    assert_eq!(
        classify_severity(actions::BID_SUBMITTED, &json!({})),
        AuditSeverity::Info
    );
    assert_eq!(
        classify_severity(actions::BID_PRICES_IMPORTED, &json!({})),
        AuditSeverity::Info
    );

    // Category extraction from action prefixes.
    assert_eq!(
        AuditCategory::from_action(actions::SECURITY_CSRF_REJECTED),
        AuditCategory::Security
    );
    assert_eq!(
        AuditCategory::from_action(actions::BID_DEDUCTIONS_CLEARED),
        AuditCategory::Bid
    );
    assert_eq!(
        AuditCategory::from_action(actions::IMPORT_ORIGINAL_DOWNLOADED),
        AuditCategory::Import
    );
    assert_eq!(
        AuditCategory::from_action(actions::EXPORT_SNAPSHOT_DOWNLOADED),
        AuditCategory::Export
    );
    assert_eq!(
        AuditCategory::from_action(actions::AUDIT_EXPORTED),
        AuditCategory::Audit
    );
}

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
                .expect("build login request"),
        )
        .await
        .expect("login request");
    assert_eq!(res.status(), StatusCode::OK, "login should succeed");
    let cookie = extract_set_cookie_value(res.headers(), "verizon_auction_session")
        .expect("session cookie");
    let csrf = extract_set_cookie_value(res.headers(), "verizon_auction_csrf")
        .expect("csrf cookie");
    (cookie, csrf)
}

/// Live PostgreSQL integration test verifying Audit Logs RBAC, security event capture,
/// filtering, summary KPIs, detail correlation, and self-audited CSV/XLSX exports.
#[tokio::test]
#[ignore = "requires a running PostgreSQL instance"]
async fn audit_logs_end_to_end_rbac_search_detail_and_export() {
    let db_url = env::var("TEST_DATABASE_URL")
        .or_else(|_| env::var("DATABASE_URL"))
        .expect("set TEST_DATABASE_URL or DATABASE_URL");

    let storage_dir = format!("/tmp/verizon_audit_test_{}", Uuid::new_v4());
    let settings = test_settings(&db_url, &storage_dir);
    let pool = database::create_pool(&settings.database)
        .await
        .expect("connect to Postgres");
    database::run_migrations(&pool)
        .await
        .expect("apply migrations");

    let run_tag = Uuid::new_v4().simple().to_string();
    let admin_email = format!("audit_admin_{run_tag}@example.com");
    let admin_username = format!("aadm_{}", &run_tag[..8]);
    let admin_password = "AuditAdmin#2026Strong!";

    bootstrap_admin(
        &pool,
        &admin_email,
        admin_password,
        "Audit Admin",
        Some(&admin_username),
    )
    .await
    .expect("bootstrap admin");

    let app = build_router(AppState::new(pool.clone(), settings));

    // 1. Unauthenticated request is rejected with 401.
    let unauth = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/audit-logs")
                .body(Body::empty())
                .expect("build unauth request"),
        )
        .await
        .expect("unauth request");
    assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

    // 2. Admin logs in and creates a customer account.
    let (admin_cookie, admin_csrf) = login_session(&app, &admin_email, admin_password).await;
    let cust_email = format!("audit_cust_{run_tag}@example.com");
    let cust_username = format!("acst_{}", &run_tag[..8]);
    let cust_password = "AuditCust#2026Strong!";

    let create_cust = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/users")
                .header(header::CONTENT_TYPE, "application/json")
                .header(
                    header::COOKIE,
                    format!("verizon_auction_session={admin_cookie}"),
                )
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(
                    json!({
                        "username": cust_username,
                        "email": cust_email,
                        "full_name": "Audit Customer",
                        "password": cust_password,
                        "role": "customer",
                        "status": "active"
                    })
                    .to_string(),
                ))
                .expect("build create customer"),
        )
        .await
        .expect("create customer");
    assert_eq!(create_cust.status(), StatusCode::CREATED);

    // 3. Customer attempts to read /api/v1/audit-logs -> 403 AND records `security.access_denied`!
    let (cust_cookie, _cust_csrf) = login_session(&app, &cust_email, cust_password).await;
    let forbidden = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/audit-logs")
                .header(
                    header::COOKIE,
                    format!("verizon_auction_session={cust_cookie}"),
                )
                .body(Body::empty())
                .expect("build customer audit request"),
        )
        .await
        .expect("customer audit request");
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    // 4. Admin triggers a CSRF rejection on a mutating route -> 403 AND records `security.csrf_rejected`!
    let bad_csrf = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/logout")
                .header(
                    header::COOKIE,
                    format!("verizon_auction_session={cust_cookie}"),
                )
                .body(Body::empty())
                .expect("build missing csrf request"),
        )
        .await
        .expect("missing csrf request");
    assert_eq!(bad_csrf.status(), StatusCode::FORBIDDEN);

    // 5. Admin queries /api/v1/audit-logs/summary.
    let summary_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/audit-logs/summary")
                .header(
                    header::COOKIE,
                    format!("verizon_auction_session={admin_cookie}"),
                )
                .body(Body::empty())
                .expect("build summary request"),
        )
        .await
        .expect("summary request");
    assert_eq!(summary_res.status(), StatusCode::OK);
    let summary_json = response_json(summary_res).await;
    assert!(summary_json["data"]["total_events"].as_i64().unwrap_or(0) >= 4);
    assert!(
        summary_json["data"]["security_alerts_24h"]
            .as_i64()
            .unwrap_or(0)
            >= 2
    );

    // 6. Admin filters by category=security and verifies both security events exist.
    let sec_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/audit-logs?category=security&severity=critical&per_page=50")
                .header(
                    header::COOKIE,
                    format!("verizon_auction_session={admin_cookie}"),
                )
                .body(Body::empty())
                .expect("build security query"),
        )
        .await
        .expect("security query");
    assert_eq!(sec_res.status(), StatusCode::OK);
    let sec_json = response_json(sec_res).await;
    let items = sec_json["data"].as_array().expect("items array");
    assert!(items.iter().any(|r| r["action"] == "security.access_denied"));
    assert!(items.iter().any(|r| r["action"] == "security.csrf_rejected"));

    // 7. Fetch forensic detail for the first security record.
    let first_id = items[0]["id"].as_str().expect("first audit id");
    let detail_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/audit-logs/{first_id}"))
                .header(
                    header::COOKIE,
                    format!("verizon_auction_session={admin_cookie}"),
                )
                .body(Body::empty())
                .expect("build detail query"),
        )
        .await
        .expect("detail query");
    assert_eq!(detail_res.status(), StatusCode::OK);
    let detail_json = response_json(detail_res).await;
    assert_eq!(detail_json["data"]["event"]["id"], first_id);

    // 8. Export CSV & XLSX and confirm `audit.exported` is self-recorded.
    let csv_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/audit-logs/export?format=csv&category=security")
                .header(
                    header::COOKIE,
                    format!("verizon_auction_session={admin_cookie}"),
                )
                .body(Body::empty())
                .expect("build csv export"),
        )
        .await
        .expect("csv export");
    assert_eq!(csv_res.status(), StatusCode::OK);
    let csv_bytes = csv_res
        .into_body()
        .collect()
        .await
        .expect("csv bytes")
        .to_bytes();
    let csv_text = String::from_utf8_lossy(&csv_bytes);
    assert!(csv_text.contains("Timestamp (UTC)"));
    assert!(csv_text.contains("security.access_denied"));

    let xlsx_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/audit-logs/export?format=xlsx&category=audit")
                .header(
                    header::COOKIE,
                    format!("verizon_auction_session={admin_cookie}"),
                )
                .body(Body::empty())
                .expect("build xlsx export"),
        )
        .await
        .expect("xlsx export");
    assert_eq!(xlsx_res.status(), StatusCode::OK);
    let xlsx_bytes = xlsx_res
        .into_body()
        .collect()
        .await
        .expect("xlsx bytes")
        .to_bytes();
    assert!(
        xlsx_bytes.starts_with(b"PK"),
        "expected valid .xlsx zip payload"
    );

    // Confirm `audit.exported` records were written.
    let self_audit = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/audit-logs?action=audit.exported")
                .header(
                    header::COOKIE,
                    format!("verizon_auction_session={admin_cookie}"),
                )
                .body(Body::empty())
                .expect("build self-audit check"),
        )
        .await
        .expect("self-audit check");
    assert_eq!(self_audit.status(), StatusCode::OK);
    let self_audit_json = response_json(self_audit).await;
    assert!(
        self_audit_json["data"]
            .as_array()
            .expect("audit.exported array")
            .len()
            >= 2
    );

    let _ = std::fs::remove_dir_all(&storage_dir);
    pool.close().await;
}
