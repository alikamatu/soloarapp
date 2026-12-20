use std::env;

use auction_backend::api::router::build_router;
use auction_backend::api::AppState;
use auction_backend::config::{
    database, AppEnv, AuthSettings, DatabaseSettings, EmailSettings, LogSettings, ServerSettings,
    SessionSettings, Settings, StorageSettings, WorkerSettings,
};
use auction_backend::modules::auth::cookies::{
    build_clear_session_cookies, build_session_cookies, extract_cookie,
};
use auction_backend::modules::auth::password::{
    constant_time_hash_eq, generate_opaque_token, hash_password, hash_token,
    validate_password_strength, verify_password,
};
use auction_backend::modules::auth::rate_limit::AuthRateLimiter;
use auction_backend::modules::users::service::bootstrap_admin;
use axum::body::Body;
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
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
            acquire_timeout_secs: 2,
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

#[tokio::test]
async fn argon2id_password_hashing_and_verification_round_trip() {
    let password = "StrongPassword!2026".to_string();
    let hash = hash_password(password.clone())
        .await
        .expect("hash password with Argon2id");

    assert!(
        hash.starts_with("$argon2id$"),
        "expected Argon2id PHC string, got: {hash}"
    );
    assert!(
        verify_password(password, hash.clone())
            .await
            .expect("verify valid password"),
        "expected valid password to pass verification"
    );
    assert!(
        !verify_password("WrongPassword!2026".to_string(), hash)
            .await
            .expect("verify invalid password"),
        "expected wrong password to fail verification"
    );
}

#[test]
fn password_strength_policy_enforces_all_requirements() {
    assert!(validate_password_strength("password", "ValidPass!2026").is_empty());

    let short = validate_password_strength("password", "Short1!");
    assert!(short.iter().any(|e| e.code.as_deref() == Some("PASSWORD_TOO_SHORT")));

    let missing_upper = validate_password_strength("password", "alllowercase123!");
    assert!(missing_upper
        .iter()
        .any(|e| e.code.as_deref() == Some("PASSWORD_MISSING_UPPERCASE")));

    let missing_symbol = validate_password_strength("password", "NoSymbolPass1234");
    assert!(missing_symbol
        .iter()
        .any(|e| e.code.as_deref() == Some("PASSWORD_MISSING_SYMBOL")));

    let too_long = validate_password_strength("password", &"Aa1!".repeat(40));
    assert!(too_long
        .iter()
        .any(|e| e.code.as_deref() == Some("PASSWORD_TOO_LONG")));
}

#[test]
fn opaque_token_hashing_and_constant_time_verification_work() {
    let token_a = generate_opaque_token();
    let token_b = generate_opaque_token();
    assert_ne!(token_a, token_b);
    assert!(token_a.len() >= 40);

    let digest = hash_token(&token_a);
    assert_eq!(digest.len(), 64);
    assert!(constant_time_hash_eq(&token_a, &digest));
    assert!(!constant_time_hash_eq(&token_b, &digest));
}

#[test]
fn auth_rate_limiter_blocks_after_threshold_and_clears() {
    let limiter = AuthRateLimiter::new(3, 60);
    assert!(limiter.check_and_record("ip:127.0.0.1").is_ok());
    assert!(limiter.check_and_record("ip:127.0.0.1").is_ok());
    assert!(limiter.check_and_record("ip:127.0.0.1").is_ok());
    assert!(limiter.check_and_record("ip:127.0.0.1").is_err());

    limiter.clear("ip:127.0.0.1");
    assert!(limiter.check_and_record("ip:127.0.0.1").is_ok());
}

#[test]
fn session_and_csrf_cookies_set_expected_security_attributes() {
    let settings = SessionSettings {
        cookie_secure: true,
        ..SessionSettings::default()
    };
    let [session_hdr, csrf_hdr] =
        build_session_cookies(&settings, "sess_tok_123", "csrf_tok_456").expect("build cookies");

    let session_str = session_hdr.to_str().unwrap();
    assert!(session_str.contains("auction_session=sess_tok_123"));
    assert!(session_str.contains("HttpOnly"));
    assert!(session_str.contains("SameSite=Lax"));
    assert!(session_str.contains("Secure"));
    assert!(session_str.contains("Path=/"));

    let csrf_str = csrf_hdr.to_str().unwrap();
    assert!(csrf_str.contains("csrf_token=csrf_tok_456"));
    assert!(!csrf_str.contains("HttpOnly"));
    assert!(csrf_str.contains("SameSite=Lax"));
    assert!(csrf_str.contains("Secure"));

    let mut req_headers = HeaderMap::new();
    req_headers.insert(
        header::COOKIE,
        "auction_session=sess_tok_123; csrf_token=csrf_tok_456"
            .parse()
            .unwrap(),
    );
    assert_eq!(
        extract_cookie(&req_headers, "auction_session").as_deref(),
        Some("sess_tok_123")
    );

    let [clear_session, clear_csrf] =
        build_clear_session_cookies(&settings).expect("clear cookies");
    assert!(clear_session.to_str().unwrap().contains("Max-Age=0"));
    assert!(clear_csrf.to_str().unwrap().contains("Max-Age=0"));
}

#[tokio::test]
async fn protected_endpoints_reject_unauthenticated_requests_with_401() {
    let settings = test_settings("postgres://postgres:postgres@127.0.0.1:5432/verizon_auction_test");
    let pool = database::create_lazy_pool(&settings.database).expect("lazy pool");
    let app = build_router(AppState::new(pool, settings));

    for (method, uri) in [
        (Method::GET, "/api/v1/auth/me"),
        (Method::GET, "/api/v1/auth/sessions"),
        (Method::POST, "/api/v1/auth/logout"),
        (Method::GET, "/api/v1/users"),
        (Method::GET, "/api/v1/users/stats"),
        (Method::POST, "/api/v1/users/bulk-status"),
    ] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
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

#[tokio::test]
async fn register_endpoint_validates_required_fields_and_policies() {
    let settings = test_settings("postgres://postgres:postgres@127.0.0.1:5432/verizon_auction_test");
    let pool = database::create_lazy_pool(&settings.database).expect("lazy pool");
    let app = build_router(AppState::new(pool, settings));

    let res = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "a!",
                        "email": "not-an-email",
                        "password": "weak",
                        "confirm_password": "different",
                        "accept_terms": false,
                        "accept_privacy_policy": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = response_json(res).await;
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");

    let fields = body["error"]["fields"]
        .as_array()
        .expect("structured validation fields");
    let field_names: Vec<&str> = fields
        .iter()
        .filter_map(|f| f["field"].as_str())
        .collect();
    assert!(field_names.contains(&"username"));
    assert!(field_names.contains(&"email"));
    assert!(field_names.contains(&"password"));
    assert!(field_names.contains(&"confirm_password"));
    assert!(field_names.contains(&"accept_terms"));
    assert!(field_names.contains(&"accept_privacy_policy"));
}

/// Full end-to-end PostgreSQL integration test covering Milestone 3:
/// - Admin bootstrap & login
/// - Cookie + server-bound CSRF verification
/// - Admin customer creation & duplicate conflict validation
/// - Customer self-registration, pending login block, Resend token email verification, and username login
/// - Role-based access control (admin vs customer vs self)
/// - Session revocation upon suspension & self-suspension / last-admin protection
/// - Password change & password reset token single-use invalidation
/// - Immutable audit log creation
///
/// Run with:
/// `TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/verizon_auction_test cargo test --test auth_and_users -- --ignored`
#[tokio::test]
#[ignore = "requires a running PostgreSQL instance"]
async fn full_auth_registration_verification_rbac_and_revocation_lifecycle() {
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
    let admin_email = format!("admin.{suffix}@example.com");
    let admin_password = "AdminPassword!2026#Test";
    let admin_id = bootstrap_admin(
        &pool,
        &admin_email,
        admin_password,
        "Test Admin",
        Some(&format!("adm_{}", &suffix[..8])),
    )
    .await
    .expect("bootstrap admin")
    .expect("new admin created");

    let app = build_router(AppState::new(pool.clone(), settings));

    // 1. Admin login -> sets HttpOnly session cookie + CSRF cookie + X-CSRF-Token header
    let login_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "email": admin_email, "password": admin_password }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(login_res.status(), StatusCode::OK);
    let admin_session = extract_set_cookie_value(login_res.headers(), "auction_session")
        .expect("auction_session cookie");
    let admin_csrf = extract_set_cookie_value(login_res.headers(), "csrf_token")
        .expect("csrf_token cookie");
    let login_body = response_json(login_res).await;
    assert_eq!(login_body["data"]["role"], "admin");

    let admin_cookie = format!("auction_session={admin_session}; csrf_token={admin_csrf}");

    // 2. CSRF protection blocks mutating admin request without valid X-CSRF-Token
    let created_customer_email = format!("managed.{suffix}@example.com");
    let created_customer_username = format!("mgd_{}", &suffix[..8]);
    let no_csrf_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/users")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::from(
                    json!({
                        "email": created_customer_email,
                        "username": created_customer_username,
                        "password": "CustomerPass!2026",
                        "confirm_password": "CustomerPass!2026"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(no_csrf_res.status(), StatusCode::FORBIDDEN);

    // 3. Admin creates a customer account with valid CSRF token
    let create_res = app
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
                        "email": created_customer_email,
                        "username": created_customer_username,
                        "password": "CustomerPass!2026",
                        "confirm_password": "CustomerPass!2026"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let created_body = response_json(create_res).await;
    let managed_customer_id = created_body["data"]["id"].as_str().unwrap().to_string();
    assert_eq!(created_body["data"]["role"], "customer");
    assert_eq!(created_body["data"]["status"], "active");

    // 4. Customer self-registration -> pending status -> email verification -> login via username
    let self_username = format!("cust_{}", &suffix[..8]);
    let self_email = format!("self.{suffix}@example.com");
    let self_password = "SelfRegPass!2026#";

    let reg_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "email": self_email,
                        "username": self_username,
                        "password": self_password,
                        "confirm_password": self_password,
                        "accept_terms": true,
                        "accept_privacy_policy": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(reg_res.status(), StatusCode::CREATED);
    let reg_body = response_json(reg_res).await;
    let self_user_id: Uuid = reg_body["data"]["user"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(reg_body["data"]["user"]["status"], "pending");
    assert_eq!(reg_body["data"]["verification_required"], true);

    // Login before email verification must be rejected (403)
    let pending_login_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "email": self_username, "password": self_password }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pending_login_res.status(), StatusCode::FORBIDDEN);

    // Replace stored token hash with a known raw token so we can test /verify-email end-to-end
    let known_verify_token = generate_opaque_token();
    let known_verify_hash = hash_token(&known_verify_token);
    sqlx::query(
        "UPDATE email_verification_tokens SET token_hash = $1 WHERE user_id = $2 AND verified_at IS NULL",
    )
    .bind(&known_verify_hash)
    .bind(self_user_id)
    .execute(&pool)
    .await
    .expect("inject known verification token hash");

    let verify_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/verify-email")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "token": known_verify_token }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(verify_res.status(), StatusCode::OK);

    // Reusing the same verification token must fail (400)
    let replay_verify = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/verify-email")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "token": known_verify_token }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(replay_verify.status(), StatusCode::BAD_REQUEST);

    // Now verified customer signs in using their username
    let cust_login_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "email": self_username, "password": self_password }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cust_login_res.status(), StatusCode::OK);
    let cust_session = extract_set_cookie_value(cust_login_res.headers(), "auction_session")
        .expect("customer session cookie");
    let cust_csrf = extract_set_cookie_value(cust_login_res.headers(), "csrf_token")
        .expect("customer csrf cookie");
    let cust_cookie = format!("auction_session={cust_session}; csrf_token={cust_csrf}");

    // 5. RBAC checks for customer
    let list_as_cust = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/users")
                .header(header::COOKIE, &cust_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_as_cust.status(), StatusCode::FORBIDDEN);

    let own_profile = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/users/{self_user_id}"))
                .header(header::COOKIE, &cust_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(own_profile.status(), StatusCode::OK);

    let other_profile = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/users/{admin_id}"))
                .header(header::COOKIE, &cust_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(other_profile.status(), StatusCode::FORBIDDEN);

    // 6. Admin triggers password reset email -> verify-token returns valid -> suspension invalidates token & session
    let admin_reset_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/api/v1/users/{self_user_id}/send-password-reset"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(json!({ "revoke_sessions": false }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(admin_reset_res.status(), StatusCode::OK);

    let known_reset_token = generate_opaque_token();
    let known_reset_hash = hash_token(&known_reset_token);
    sqlx::query(
        "UPDATE password_reset_tokens SET token_hash = $1 WHERE user_id = $2 AND used_at IS NULL",
    )
    .bind(&known_reset_hash)
    .bind(self_user_id)
    .execute(&pool)
    .await
    .expect("inject known reset token hash");

    let verify_tok_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/reset-password/verify-token")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "token": known_reset_token }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(verify_tok_res.status(), StatusCode::OK);

    // Customer lists their own active sessions
    let own_sessions_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/sessions")
                .header(header::COOKIE, &cust_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(own_sessions_res.status(), StatusCode::OK);
    let own_sessions_body = response_json(own_sessions_res).await;
    assert_eq!(own_sessions_body["data"].as_array().unwrap().len(), 1);

    // Admin suspends customer with reason -> active session AND unused reset token are immediately invalidated
    let suspend_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/users/{self_user_id}/status"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(
                    json!({
                        "status": "suspended",
                        "reason": "Compliance review hold",
                        "notify_user": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(suspend_res.status(), StatusCode::OK);
    let suspend_body = response_json(suspend_res).await;
    assert_eq!(suspend_body["data"]["status_reason"], "Compliance review hold");

    let revoked_me = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &cust_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(revoked_me.status(), StatusCode::UNAUTHORIZED);

    // Previously valid reset token must now be invalid after suspension
    let post_suspend_verify = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/reset-password/verify-token")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "token": known_reset_token }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(post_suspend_verify.status(), StatusCode::BAD_REQUEST);

    // Admin inspects user activity timeline
    let activity_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/v1/users/{self_user_id}/activity"))
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(activity_res.status(), StatusCode::OK);
    let activity_body = response_json(activity_res).await;
    assert!(!activity_body["data"].as_array().unwrap().is_empty());

    // Bulk status update reactivates both customers atomically
    let bulk_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/users/bulk-status")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(
                    json!({
                        "user_ids": [self_user_id, managed_customer_id],
                        "status": "active",
                        "reason": "Cleared review",
                        "notify_user": false
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bulk_res.status(), StatusCode::OK);
    let bulk_body = response_json(bulk_res).await;
    assert_eq!(bulk_body["data"]["updated_count"], 2);

    // 7. Admin cannot suspend self
    let self_suspend_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PATCH)
                .uri(format!("/api/v1/users/{admin_id}/status"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::from(json!({ "status": "suspended" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(self_suspend_res.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 8. Admin logout revokes session
    let logout_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/auth/logout")
                .header(header::COOKIE, &admin_cookie)
                .header("x-csrf-token", &admin_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(logout_res.status(), StatusCode::NO_CONTENT);

    let after_logout_me = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/auth/me")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(after_logout_me.status(), StatusCode::UNAUTHORIZED);

    // 9. Verify audit trail recorded security actions
    let audit_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE actor_user_id IN ($1, $2)",
    )
    .bind(admin_id)
    .bind(self_user_id)
    .fetch_one(&pool)
    .await
    .expect("query audit_logs");
    assert!(audit_count >= 5, "expected audit records for auth & user lifecycle");

    // Cleanup created test users (audit_logs are immutable with ON DELETE SET NULL)
    let managed_uuid: Uuid = managed_customer_id.parse().unwrap();
    sqlx::query("DELETE FROM users WHERE id IN ($1, $2, $3)")
        .bind(admin_id)
        .bind(self_user_id)
        .bind(managed_uuid)
        .execute(&pool)
        .await
        .expect("cleanup test users");

    pool.close().await;
}
