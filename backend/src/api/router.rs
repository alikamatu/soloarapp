use axum::routing::get;
use axum::Router;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::api::docs::ApiDoc;
use crate::api::errors::{fallback_method_not_allowed, fallback_not_found};
use crate::api::health::{health_check, readiness_check};
use crate::api::middleware::apply_common_middleware_with_body_limit;
use crate::api::AppState;
use crate::modules;

/// Assemble the complete Axum application router with versioned `/api/v1` routes,
/// operational probes, optional Swagger UI, and standard HTTP middleware.
pub fn build_router(state: AppState) -> Router {
    let settings = state.settings.clone();

    let api_v1 = Router::new()
        .route("/health", get(health_check))
        .merge(modules::auth::router())
        .merge(modules::users::router())
        .merge(modules::auctions::router())
        .merge(modules::inventory::router())
        .merge(modules::bidders::router())
        .merge(modules::bidding::router())
        .merge(modules::pricing::router())
        .merge(modules::imports::router())
        .merge(modules::exports::router())
        .merge(modules::results::router())
        .merge(modules::notifications::router())
        .merge(modules::audit::router())
        .merge(modules::reports::router());

    let mut router = Router::new()
        .route("/health", get(health_check))
        .route("/ready", get(readiness_check))
        .nest("/api/v1", api_v1)
        .fallback(fallback_not_found)
        .method_not_allowed_fallback(fallback_method_not_allowed)
        .with_state(state);

    if settings.server.enable_swagger_ui {
        router = router.merge(
            SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()),
        );
    }

    let effective_body_limit = settings
        .server
        .max_body_bytes
        .max(settings.storage.max_upload_bytes.saturating_add(1024 * 1024));

    apply_common_middleware_with_body_limit(
        router,
        settings.env,
        &settings.server,
        effective_body_limit,
    )
}
