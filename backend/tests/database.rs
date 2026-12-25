use std::env;

use auction_backend::api::router::build_router;
use auction_backend::api::AppState;
use auction_backend::config::{
    database, AppEnv, AuthSettings, DatabaseSettings, EmailSettings, LogSettings, ServerSettings,
    SessionSettings, Settings, StorageSettings, WorkerSettings,
};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::migrate::MigrationType;
use tower::ServiceExt;

#[test]
fn database_settings_validation_enforces_pool_bounds() {
    let valid = DatabaseSettings::with_url("postgres://postgres:postgres@127.0.0.1:5432/test");
    assert!(valid.validate().is_ok());

    let empty_url = DatabaseSettings::with_url("   ");
    assert!(empty_url.validate().is_err());

    let zero_max = DatabaseSettings {
        max_connections: 0,
        min_connections: 0,
        ..DatabaseSettings::with_url("postgres://postgres:postgres@127.0.0.1:5432/test")
    };
    assert!(zero_max.validate().is_err());

    let min_exceeds_max = DatabaseSettings {
        max_connections: 2,
        min_connections: 5,
        ..DatabaseSettings::with_url("postgres://postgres:postgres@127.0.0.1:5432/test")
    };
    assert!(min_exceeds_max.validate().is_err());

    let zero_acquire = DatabaseSettings {
        acquire_timeout_secs: 0,
        ..DatabaseSettings::with_url("postgres://postgres:postgres@127.0.0.1:5432/test")
    };
    assert!(zero_acquire.validate().is_err());
}

#[test]
fn build_connect_options_validates_connection_urls() {
    let valid = DatabaseSettings::with_url(
        "postgres://postgres:postgres@127.0.0.1:5432/verizon_auction_test",
    );
    assert!(database::build_connect_options(&valid).is_ok());

    let invalid = DatabaseSettings::with_url("not-a-valid-postgres-url");
    assert!(database::build_connect_options(&invalid).is_err());
}

#[test]
fn embedded_migrator_has_matched_reversible_migrations() {
    let mut up_versions: Vec<i64> = database::MIGRATOR
        .iter()
        .filter(|m| m.migration_type == MigrationType::ReversibleUp)
        .map(|m| m.version)
        .collect();
    let mut down_versions: Vec<i64> = database::MIGRATOR
        .iter()
        .filter(|m| m.migration_type == MigrationType::ReversibleDown)
        .map(|m| m.version)
        .collect();
    let simple_count = database::MIGRATOR
        .iter()
        .filter(|m| m.migration_type == MigrationType::Simple)
        .count();

    assert_eq!(simple_count, 0, "all migrations should be reversible");
    assert_eq!(up_versions.len(), 14);
    assert!(up_versions.windows(2).all(|w| w[0] < w[1]));

    up_versions.sort_unstable();
    down_versions.sort_unstable();
    assert_eq!(
        up_versions, down_versions,
        "every .up.sql migration must have a matching .down.sql migration"
    );
}

/// Live PostgreSQL verification test.
/// Start Postgres with `docker compose up -d postgres` and run:
/// `TEST_DATABASE_URL=postgres://postgres:postgres@localhost:5432/verizon_auction_test cargo test --test database -- --ignored`
#[tokio::test]
#[ignore = "requires a running PostgreSQL instance"]
async fn postgres_migrations_readiness_and_rollback_work() {
    let db_url = env::var("TEST_DATABASE_URL")
        .or_else(|_| env::var("DATABASE_URL"))
        .expect("set TEST_DATABASE_URL or DATABASE_URL to run PostgreSQL integration tests");

    let db_settings = DatabaseSettings {
        run_migrations: true,
        ..DatabaseSettings::with_url(db_url)
    };
    let pool = database::create_pool(&db_settings)
        .await
        .expect("connect to PostgreSQL");

    database::run_migrations(&pool)
        .await
        .expect("run SQLx migrations");

    database::check_connection(&pool)
        .await
        .expect("verify SELECT 1 connectivity");

    // Verify all expected tables exist in public schema.
    let expected_tables = [
        "roles",
        "users",
        "user_sessions",
        "password_reset_tokens",
        "email_verification_tokens",
        "auctions",
        "auction_batches",
        "original_files",
        "imports",
        "auction_items",
        "item_attributes",
        "bids",
        "bid_items",
        "bid_revisions",
        "price_observations",
        "price_profiles",
        "auction_results",
        "exports",
        "notifications",
        "audit_logs",
        "auction_customer_access",
        "import_column_mappings",
        "import_row_errors",
        "pricing_thresholds",
    ];

    for table in expected_tables {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (
                SELECT 1
                FROM information_schema.tables
                WHERE table_schema = 'public' AND table_name = $1
            )",
        )
        .bind(table)
        .fetch_one(&pool)
        .await
        .expect("query information_schema");
        assert!(exists, "expected table '{table}' to exist after migrations");
    }

    // Verify seeded roles exist.
    let role_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM roles WHERE name IN ('admin', 'customer')")
            .fetch_one(&pool)
            .await
            .expect("query seeded roles");
    assert_eq!(role_count, 2);

    // Verify audit_logs immutability trigger inside a rolled-back transaction.
    let mut tx = database::begin_tx(&pool)
        .await
        .expect("begin transaction");
    let log_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO audit_logs (action, entity_type) VALUES ('test.created', 'test') RETURNING id",
    )
    .fetch_one(&mut *tx)
    .await
    .expect("insert audit_log");

    let update_result = sqlx::query("UPDATE audit_logs SET action = 'tampered' WHERE id = $1")
        .bind(log_id)
        .execute(&mut *tx)
        .await;
    assert!(
        update_result.is_err(),
        "audit_logs UPDATE must be blocked by immutability trigger"
    );
    tx.rollback().await.expect("rollback test transaction");

    // Verify /ready endpoint returns 200 OK against live PostgreSQL.
    let settings = Settings {
        env: AppEnv::Development,
        server: ServerSettings {
            host: "127.0.0.1".to_string(),
            port: 8080,
            request_timeout_secs: 30,
            max_body_bytes: 1024 * 1024,
            cors_allowed_origins: vec!["http://localhost:3000".to_string()],
            enable_swagger_ui: false,
        },
        database: db_settings,
        session: SessionSettings::default(),
        auth: AuthSettings::default(),
        email: EmailSettings::default(),
        storage: StorageSettings::default(),
        worker: WorkerSettings::default(),
        log: LogSettings {
            filter: "auction_backend=warn".to_string(),
            json_format: false,
        },
    };
    let app = build_router(AppState::new(pool.clone(), settings));

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ready")
                .body(Body::empty())
                .expect("build /ready request"),
        )
        .await
        .expect("router oneshot");
    assert_eq!(response.status(), StatusCode::OK);

    let body = response
        .into_body()
        .collect()
        .await
        .expect("collect body")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("parse JSON");
    assert_eq!(json["status"], "ready");
    assert_eq!(json["database"], "ok");

    // Verify every .down.sql reverts cleanly in reverse order and re-applies cleanly.
    database::revert_migrations(&pool, 0)
        .await
        .expect("revert all SQLx migrations");
    database::run_migrations(&pool)
        .await
        .expect("re-apply SQLx migrations after full rollback");

    pool.close().await;
}
