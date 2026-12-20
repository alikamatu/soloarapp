use axum::extract::State;
use axum::Json;
use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use crate::api::AppState;
use crate::config::database;
use crate::shared::{AppError, AppResult};

#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
    pub environment: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReadinessResponse {
    pub status: &'static str,
    pub database: &'static str,
    pub timestamp: DateTime<Utc>,
}

/// Liveness probe confirming the HTTP service is running.
#[utoipa::path(
    get,
    path = "/health",
    tag = "system",
    responses(
        (status = 200, description = "Service is alive", body = HealthResponse)
    )
)]
pub async fn health_check(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        service: env!("CARGO_PKG_NAME"),
        version: env!("CARGO_PKG_VERSION"),
        environment: state.settings.env.to_string(),
        timestamp: Utc::now(),
    })
}

/// Readiness probe verifying PostgreSQL connectivity before serving traffic.
#[utoipa::path(
    get,
    path = "/ready",
    tag = "system",
    responses(
        (status = 200, description = "Service and database are ready", body = ReadinessResponse),
        (status = 503, description = "Database connection is unavailable", body = crate::shared::ErrorResponse)
    )
)]
pub async fn readiness_check(State(state): State<AppState>) -> AppResult<Json<ReadinessResponse>> {
    if let Err(err) = database::check_connection(&state.db).await {
        tracing::warn!(error = %err, "readiness check failed: database unavailable");
        return Err(AppError::service_unavailable("Database is unavailable"));
    }

    Ok(Json(ReadinessResponse {
        status: "ready",
        database: "ok",
        timestamp: Utc::now(),
    }))
}
