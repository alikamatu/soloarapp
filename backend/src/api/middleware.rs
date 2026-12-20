use std::time::Duration;

use axum::body::Body;
use axum::extract::DefaultBodyLimit;
use axum::http::request::Parts;
use axum::http::{header, HeaderName, HeaderValue, Method, Request, StatusCode};
use axum::middleware::from_fn;
use axum::Router;
use tower::ServiceBuilder;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::{DefaultOnFailure, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::api::errors::{normalize_error_responses, JsonPanicHandler};
use crate::config::{AppEnv, ServerSettings};

pub const REQUEST_ID_HEADER: &str = "x-request-id";
pub const CSRF_TOKEN_HEADER: &str = "x-csrf-token";

/// Check whether a browser `Origin` header is permitted.
/// In `development`, any loopback `http://localhost[:port]` or `http://127.0.0.1[:port]`
/// origin is accepted in addition to `CORS_ALLOWED_ORIGINS`.
pub fn is_allowed_origin(origin: &str, allowed_origins: &[String], allow_local_dev: bool) -> bool {
    if allowed_origins
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(origin))
    {
        return true;
    }

    if allow_local_dev {
        return is_local_loopback_origin(origin);
    }

    false
}

fn is_local_loopback_origin(origin: &str) -> bool {
    let Some(rest) = origin.strip_prefix("http://") else {
        return false;
    };
    if rest.eq_ignore_ascii_case("localhost") || rest == "127.0.0.1" {
        return true;
    }
    if let Some(port) = rest
        .strip_prefix("localhost:")
        .or_else(|| rest.strip_prefix("127.0.0.1:"))
    {
        return !port.is_empty() && port.len() <= 5 && port.chars().all(|c| c.is_ascii_digit());
    }
    false
}

/// Build a CORS layer compatible with cookie-based authentication.
/// Explicit origins are enforced in staging/production; development also allows local loopback ports.
pub fn build_cors_layer(settings: &ServerSettings) -> CorsLayer {
    build_cors_layer_for_env(AppEnv::Production, settings)
}

pub fn build_cors_layer_for_env(env: AppEnv, settings: &ServerSettings) -> CorsLayer {
    let allow_local_dev = !env.is_production() && matches!(env, AppEnv::Development);
    let configured = settings.cors_allowed_origins.clone();

    let allow_origin = AllowOrigin::predicate(move |origin: &HeaderValue, _parts: &Parts| {
        origin
            .to_str()
            .ok()
            .is_some_and(|raw| is_allowed_origin(raw, &configured, allow_local_dev))
    });

    CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::ACCEPT,
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            HeaderName::from_static(CSRF_TOKEN_HEADER),
            HeaderName::from_static(REQUEST_ID_HEADER),
        ])
        .expose_headers([
            HeaderName::from_static(REQUEST_ID_HEADER),
            HeaderName::from_static(CSRF_TOKEN_HEADER),
            header::CONTENT_DISPOSITION,
        ])
}

/// Apply standard cross-cutting HTTP middleware layers to the root Axum router.
pub fn apply_common_middleware(router: Router, settings: &ServerSettings) -> Router {
    apply_common_middleware_for_env(router, AppEnv::Production, settings)
}

pub fn apply_common_middleware_for_env(
    router: Router,
    env: AppEnv,
    settings: &ServerSettings,
) -> Router {
    apply_common_middleware_with_body_limit(router, env, settings, settings.max_body_bytes)
}

pub fn apply_common_middleware_with_body_limit(
    router: Router,
    env: AppEnv,
    settings: &ServerSettings,
    max_body_bytes: usize,
) -> Router {
    let x_request_id = HeaderName::from_static(REQUEST_ID_HEADER);

    let trace_layer = TraceLayer::new_for_http()
        .make_span_with(|request: &Request<Body>| {
            let request_id = request
                .headers()
                .get(REQUEST_ID_HEADER)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("unknown");

            tracing::info_span!(
                "http_request",
                method = %request.method(),
                uri = %request.uri(),
                request_id = %request_id,
            )
        })
        .on_response(DefaultOnResponse::new().level(Level::INFO))
        .on_failure(DefaultOnFailure::new().level(Level::ERROR));

    let outer_middleware = ServiceBuilder::new()
        .layer(SetRequestIdLayer::new(
            x_request_id.clone(),
            MakeRequestUuid,
        ))
        .layer(PropagateRequestIdLayer::new(x_request_id))
        .layer(trace_layer)
        .layer(build_cors_layer_for_env(env, settings))
        .layer(CompressionLayer::new());

    router
        .layer(CatchPanicLayer::custom(JsonPanicHandler))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(settings.request_timeout_secs),
        ))
        .layer(RequestBodyLimitLayer::new(max_body_bytes))
        .layer(DefaultBodyLimit::disable())
        .layer(from_fn(normalize_error_responses))
        .layer(outer_middleware)
}
