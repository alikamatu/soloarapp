use auction_backend::api::extractors::{ApiJson, ApiPath, ApiQuery, RequestId};
use auction_backend::api::middleware::apply_common_middleware;
use auction_backend::api::response::{created, message, ok, paginated, NoContent};
use auction_backend::api::router::build_router;
use auction_backend::api::AppState;
use auction_backend::config::{
    database, AppEnv, AuthSettings, DatabaseSettings, EmailSettings, LogSettings, ServerSettings,
    SessionSettings, Settings, StorageSettings, WorkerSettings,
};
use auction_backend::shared::{AppError, AppResult, FieldError, PaginationMeta};
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::routing::{get, post};
use axum::Router;
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tower::ServiceExt;

#[derive(Debug, Deserialize, Serialize)]
struct SamplePayload {
    name: String,
    amount: u32,
}

#[derive(Debug, Deserialize)]
struct SampleQuery {
    page: u32,
}

fn server_settings(max_body_bytes: usize) -> ServerSettings {
    ServerSettings {
        host: "127.0.0.1".to_string(),
        port: 8080,
        request_timeout_secs: 5,
        max_body_bytes,
        cors_allowed_origins: vec!["http://localhost:3000".to_string()],
        enable_swagger_ui: false,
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

#[tokio::test]
async fn shared_response_helpers_emit_consistent_envelopes() {
    let app = Router::new()
        .route(
            "/ok",
            get(|| async {
                ok(SamplePayload {
                    name: "item-1".to_string(),
                    amount: 100,
                })
            }),
        )
        .route(
            "/created",
            post(|ApiJson(payload): ApiJson<SamplePayload>| async move { created(payload) }),
        )
        .route(
            "/paginated",
            get(|| async { paginated(vec!["a", "b"], PaginationMeta::new(1, 25, 2)) }),
        )
        .route("/message", get(|| async { message("Done") }))
        .route("/no-content", get(|| async { NoContent }));

    let res = app
        .clone()
        .oneshot(Request::get("/ok").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = response_json(res).await;
    assert_eq!(body["data"]["name"], "item-1");
    assert_eq!(body["data"]["amount"], 100);

    let res = app
        .clone()
        .oneshot(
            Request::post("/created")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"name":"lot-9","amount":250}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = response_json(res).await;
    assert_eq!(body["data"]["name"], "lot-9");

    let res = app
        .clone()
        .oneshot(Request::get("/paginated").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = response_json(res).await;
    assert_eq!(body["data"], serde_json::json!(["a", "b"]));
    assert_eq!(body["pagination"]["total"], 2);
    assert_eq!(body["pagination"]["total_pages"], 1);

    let res = app
        .clone()
        .oneshot(Request::get("/message").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = response_json(res).await;
    assert_eq!(body["data"]["message"], "Done");

    let res = app
        .oneshot(Request::get("/no-content").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn validation_and_internal_errors_follow_shared_contract() {
    async fn validation_handler() -> AppResult<()> {
        Err(AppError::validation_fields(
            "Invalid bid submission",
            vec![
                FieldError::with_code("amount", "POSITIVE_REQUIRED", "Must be > 0"),
                FieldError::new("item_id", "Item is required"),
            ],
        ))
    }

    async fn internal_handler() -> AppResult<()> {
        Err(AppError::internal("sensitive db password or stack detail"))
    }

    let app = Router::new()
        .route("/validation", get(validation_handler))
        .route("/internal", get(internal_handler));

    let res = app
        .clone()
        .oneshot(Request::get("/validation").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = response_json(res).await;
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
    assert_eq!(body["error"]["message"], "Invalid bid submission");
    assert_eq!(body["error"]["fields"][0]["field"], "amount");
    assert_eq!(body["error"]["fields"][0]["code"], "POSITIVE_REQUIRED");
    assert_eq!(body["error"]["fields"][1]["field"], "item_id");

    let res = app
        .oneshot(Request::get("/internal").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let body = response_json(res).await;
    assert_eq!(body["error"]["code"], "INTERNAL_ERROR");
    assert_eq!(body["error"]["message"], "An internal server error occurred");
    assert!(
        !body.to_string().contains("sensitive"),
        "internal error message must never leak to clients"
    );
}

#[tokio::test]
async fn custom_extractors_return_json_rejections() {
    let app = Router::new()
        .route(
            "/items",
            post(|ApiJson(payload): ApiJson<SamplePayload>| async move { ok(payload) }),
        )
        .route(
            "/search",
            get(|ApiQuery(query): ApiQuery<SampleQuery>| async move { ok(query.page) }),
        )
        .route(
            "/items/{id}",
            get(|ApiPath(id): ApiPath<uuid::Uuid>| async move { ok(id) }),
        )
        .route(
            "/req-id",
            get(|RequestId(id): RequestId| async move { ok(id) }),
        );

    let app = apply_common_middleware(app, &server_settings(1024));

    // Missing Content-Type -> 415 JSON
    let res = app
        .clone()
        .oneshot(
            Request::post("/items")
                .body(Body::from(r#"{"name":"a","amount":1}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let body = response_json(res).await;
    assert_eq!(body["error"]["code"], "UNSUPPORTED_MEDIA_TYPE");

    // Malformed JSON syntax -> 400 JSON
    let res = app
        .clone()
        .oneshot(
            Request::post("/items")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{invalid"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let body = response_json(res).await;
    assert_eq!(body["error"]["code"], "BAD_REQUEST");

    // Missing required field -> 422 JSON
    let res = app
        .clone()
        .oneshot(
            Request::post("/items")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"name":"only-name"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = response_json(res).await;
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");

    // Invalid query param -> 400 JSON
    let res = app
        .clone()
        .oneshot(Request::get("/search?page=abc").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let body = response_json(res).await;
    assert_eq!(body["error"]["code"], "BAD_REQUEST");

    // Invalid UUID path param -> 400 JSON
    let res = app
        .clone()
        .oneshot(
            Request::get("/items/not-a-uuid")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let body = response_json(res).await;
    assert_eq!(body["error"]["code"], "BAD_REQUEST");

    // RequestId extractor receives generated x-request-id
    let res = app
        .oneshot(Request::get("/req-id").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let header_id = res
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(ToOwned::to_owned)
        .expect("x-request-id header");
    let body = response_json(res).await;
    assert_eq!(body["data"], header_id);
}

#[tokio::test]
async fn method_not_allowed_panic_and_payload_limit_return_json_errors() {
    let settings = Settings {
        env: AppEnv::Development,
        server: server_settings(32),
        database: DatabaseSettings {
            min_connections: 0,
            max_connections: 2,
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
    };
    let pool = database::create_lazy_pool(&settings.database).expect("lazy pool");
    let app = build_router(AppState::new(pool, settings));

    // POST /health -> 405 Method Not Allowed JSON
    let res = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::METHOD_NOT_ALLOWED);
    let body = response_json(res).await;
    assert_eq!(body["error"]["code"], "METHOD_NOT_ALLOWED");

    async fn panic_handler() -> &'static str {
        panic!("secret panic string")
    }

    // Panic and PayloadTooLarge normalization
    let guarded = apply_common_middleware(
        Router::new()
            .route("/panic", get(panic_handler))
            .route(
                "/upload",
                post(|ApiJson(payload): ApiJson<SamplePayload>| async move { ok(payload) }),
            ),
        &server_settings(16),
    );

    let res = guarded
        .clone()
        .oneshot(Request::get("/panic").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let body = response_json(res).await;
    assert_eq!(body["error"]["code"], "INTERNAL_ERROR");
    assert!(!body.to_string().contains("secret panic string"));

    let res = guarded
        .oneshot(
            Request::post("/upload")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"name":"this payload definitely exceeds sixteen bytes","amount":1}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let body = response_json(res).await;
    assert_eq!(body["error"]["code"], "PAYLOAD_TOO_LARGE");
}
