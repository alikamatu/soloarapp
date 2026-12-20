use auction_backend::api::router::build_router;
use auction_backend::api::AppState;
use auction_backend::config::{
    database, AppEnv, AuthSettings, DatabaseSettings, EmailSettings, LogSettings, ServerSettings,
    SessionSettings, Settings, StorageSettings, WorkerSettings,
};
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

fn test_settings(enable_swagger_ui: bool) -> Settings {
    Settings {
        env: AppEnv::Development,
        server: ServerSettings {
            host: "127.0.0.1".to_string(),
            port: 8080,
            request_timeout_secs: 30,
            max_body_bytes: 1024 * 1024,
            cors_allowed_origins: vec!["http://localhost:3000".to_string()],
            enable_swagger_ui,
        },
        database: DatabaseSettings {
            min_connections: 0,
            max_connections: 5,
            acquire_timeout_secs: 1,
            ..DatabaseSettings::with_url(
                "postgres://postgres:postgres@127.0.0.1:5432/verizon_auction_test",
            )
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

fn test_app(enable_swagger_ui: bool) -> axum::Router {
    let settings = test_settings(enable_swagger_ui);
    let pool = database::create_lazy_pool(&settings.database).expect("lazy pool creation failed");
    build_router(AppState::new(pool, settings))
}

#[tokio::test]
async fn health_endpoint_returns_ok_and_request_id() {
    let app = test_app(true);

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/health")
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("router oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.headers().contains_key("x-request-id"));

    let body = response
        .into_body()
        .collect()
        .await
        .expect("collect body")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("parse JSON");

    assert_eq!(json["status"], "ok");
    assert_eq!(json["service"], "auction-backend");
    assert_eq!(json["environment"], "development");
    assert!(json["timestamp"].is_string());
}

#[tokio::test]
async fn versioned_health_endpoint_returns_ok() {
    let app = test_app(false);

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/health")
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("router oneshot");

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn unknown_route_returns_consistent_json_404() {
    let app = test_app(false);

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/does-not-exist")
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("router oneshot");

    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    let body = response
        .into_body()
        .collect()
        .await
        .expect("collect body")
        .to_bytes();
    let json: Value = serde_json::from_slice(&body).expect("parse JSON");

    assert_eq!(json["error"]["code"], "NOT_FOUND");
    assert!(json["error"]["message"].is_string());
}

#[tokio::test]
async fn openapi_spec_served_only_when_enabled() {
    let enabled_app = test_app(true);
    let enabled_res = enabled_app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api-docs/openapi.json")
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("router oneshot");
    assert_eq!(enabled_res.status(), StatusCode::OK);

    let body = enabled_res
        .into_body()
        .collect()
        .await
        .expect("collect body")
        .to_bytes();
    let spec: Value = serde_json::from_slice(&body).expect("valid OpenAPI JSON");
    assert!(spec["openapi"].is_string());

    let disabled_app = test_app(false);
    let disabled_res = disabled_app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api-docs/openapi.json")
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("router oneshot");
    assert_eq!(disabled_res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn cors_allows_configured_origin_with_credentials() {
    let app = test_app(false);

    let response = app
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/health")
                .header(header::ORIGIN, "http://localhost:3000")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("router oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|v| v.to_str().ok()),
        Some("http://localhost:3000")
    );
    assert_eq!(
        response
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
            .and_then(|v| v.to_str().ok()),
        Some("true")
    );
}
