use std::any::Any;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use tower_http::catch_panic::ResponseForPanic;

use crate::api::middleware::REQUEST_ID_HEADER;
use crate::shared::{AppError, ErrorCode, ErrorResponse, FieldError};

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, payload) = match self {
            AppError::BadRequest(message) => (
                StatusCode::BAD_REQUEST,
                ErrorResponse::new(ErrorCode::BadRequest, message),
            ),
            AppError::Validation {
                message,
                fields,
                details,
            } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                ErrorResponse::new(ErrorCode::ValidationError, message)
                    .with_fields(fields)
                    .with_details(details),
            ),
            AppError::Unauthorized(message) => (
                StatusCode::UNAUTHORIZED,
                ErrorResponse::new(ErrorCode::Unauthorized, message),
            ),
            AppError::Forbidden(message) => (
                StatusCode::FORBIDDEN,
                ErrorResponse::new(ErrorCode::Forbidden, message),
            ),
            AppError::NotFound(message) => (
                StatusCode::NOT_FOUND,
                ErrorResponse::new(ErrorCode::NotFound, message),
            ),
            AppError::MethodNotAllowed(message) => (
                StatusCode::METHOD_NOT_ALLOWED,
                ErrorResponse::new(ErrorCode::MethodNotAllowed, message),
            ),
            AppError::Conflict(message) => (
                StatusCode::CONFLICT,
                ErrorResponse::new(ErrorCode::Conflict, message),
            ),
            AppError::PayloadTooLarge(message) => (
                StatusCode::PAYLOAD_TOO_LARGE,
                ErrorResponse::new(ErrorCode::PayloadTooLarge, message),
            ),
            AppError::UnsupportedMediaType(message) => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                ErrorResponse::new(ErrorCode::UnsupportedMediaType, message),
            ),
            AppError::TooManyRequests(message) => (
                StatusCode::TOO_MANY_REQUESTS,
                ErrorResponse::new(ErrorCode::TooManyRequests, message),
            ),
            AppError::ServiceUnavailable(message) => (
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorResponse::new(ErrorCode::ServiceUnavailable, message),
            ),
            AppError::Database(err) => map_sqlx_error(err),
            AppError::Internal(err) => {
                tracing::error!(error = %err, "internal server error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    ErrorResponse::new(
                        ErrorCode::InternalError,
                        "An internal server error occurred",
                    ),
                )
            }
        };

        (status, Json(payload)).into_response()
    }
}

/// Map SQLx and PostgreSQL SQLSTATE errors to safe HTTP status codes without leaking internals.
fn map_sqlx_error(err: sqlx::Error) -> (StatusCode, ErrorResponse) {
    match err {
        sqlx::Error::RowNotFound => (
            StatusCode::NOT_FOUND,
            ErrorResponse::new(ErrorCode::NotFound, "Requested record was not found"),
        ),
        sqlx::Error::Database(db_err) => {
            if db_err.is_unique_violation() {
                tracing::warn!(
                    sqlstate = ?db_err.code(),
                    constraint = ?db_err.constraint(),
                    "database unique constraint violation"
                );
                return (
                    StatusCode::CONFLICT,
                    ErrorResponse::new(
                        ErrorCode::Conflict,
                        "A record with the given unique value already exists",
                    ),
                );
            }

            if db_err.is_foreign_key_violation() {
                tracing::warn!(
                    sqlstate = ?db_err.code(),
                    constraint = ?db_err.constraint(),
                    "database foreign key constraint violation"
                );
                return (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    ErrorResponse::new(
                        ErrorCode::ValidationError,
                        "Referenced record does not exist",
                    ),
                );
            }

            match db_err.code().as_deref() {
                Some("23514") => {
                    tracing::warn!(
                        constraint = ?db_err.constraint(),
                        "database check constraint violation"
                    );
                    (
                        StatusCode::UNPROCESSABLE_ENTITY,
                        ErrorResponse::new(
                            ErrorCode::ValidationError,
                            "Input violates data integrity constraints",
                        ),
                    )
                }
                Some("23502") => {
                    tracing::warn!("database not-null constraint violation");
                    (
                        StatusCode::UNPROCESSABLE_ENTITY,
                        ErrorResponse::new(
                            ErrorCode::ValidationError,
                            "A required field is missing",
                        )
                        .with_fields(vec![FieldError::new(
                            "body",
                            "One or more required fields are missing",
                        )]),
                    )
                }
                Some("22P02") => {
                    tracing::warn!("database invalid text representation error");
                    (
                        StatusCode::BAD_REQUEST,
                        ErrorResponse::new(ErrorCode::BadRequest, "Invalid input format"),
                    )
                }
                _ => {
                    tracing::error!(
                        sqlstate = ?db_err.code(),
                        constraint = ?db_err.constraint(),
                        error = %db_err,
                        "unhandled database error"
                    );
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        ErrorResponse::new(
                            ErrorCode::InternalError,
                            "An internal server error occurred",
                        ),
                    )
                }
            }
        }
        sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed => {
            tracing::error!(error = %err, "database pool unavailable");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorResponse::new(
                    ErrorCode::ServiceUnavailable,
                    "Database service is temporarily unavailable",
                ),
            )
        }
        other => {
            tracing::error!(error = %other, "database error");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                ErrorResponse::new(
                    ErrorCode::InternalError,
                    "An internal server error occurred",
                ),
            )
        }
    }
}

/// Fallback handler returning a consistent JSON 404 envelope for unmatched routes.
pub async fn fallback_not_found() -> AppError {
    AppError::not_found("The requested endpoint does not exist")
}

/// Fallback handler returning a consistent JSON 405 envelope when a route exists but the HTTP method is unsupported.
pub async fn fallback_method_not_allowed() -> AppError {
    AppError::method_not_allowed("HTTP method is not allowed for this endpoint")
}

/// Middleware that converts bare non-JSON middleware errors (such as 408 Timeout or 413 Payload Too Large)
/// into the shared JSON `ErrorResponse` format with correlation `request_id`.
pub async fn normalize_error_responses(req: Request<Body>, next: Next) -> Response {
    let request_id = req
        .headers()
        .get(REQUEST_ID_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(ToOwned::to_owned);

    let response = next.run(req).await;
    let status = response.status();

    let is_json = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| ct.contains("application/json"));

    if is_json {
        return response;
    }

    match status {
        StatusCode::REQUEST_TIMEOUT => (
            status,
            Json(
                ErrorResponse::new(
                    ErrorCode::RequestTimeout,
                    "The request timed out before completing",
                )
                .with_request_id(request_id),
            ),
        )
            .into_response(),
        StatusCode::PAYLOAD_TOO_LARGE => (
            status,
            Json(
                ErrorResponse::new(
                    ErrorCode::PayloadTooLarge,
                    "Request body exceeds maximum allowed size",
                )
                .with_request_id(request_id),
            ),
        )
            .into_response(),
        _ => response,
    }
}

/// Converts unexpected handler panics into safe JSON `500 INTERNAL_ERROR` responses.
#[derive(Clone, Debug, Default)]
pub struct JsonPanicHandler;

impl ResponseForPanic for JsonPanicHandler {
    type ResponseBody = Body;

    fn response_for_panic(
        &mut self,
        err: Box<dyn Any + Send + 'static>,
    ) -> Response<Self::ResponseBody> {
        let panic_message = if let Some(s) = err.downcast_ref::<String>() {
            s.as_str()
        } else if let Some(s) = err.downcast_ref::<&str>() {
            s
        } else {
            "unknown panic payload"
        };

        tracing::error!(panic = %panic_message, "HTTP handler panicked");

        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse::new(
                ErrorCode::InternalError,
                "An internal server error occurred",
            )),
        )
            .into_response()
    }
}
