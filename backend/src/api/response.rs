use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

use crate::shared::{ApiResponse, MessageResponse, PaginatedResponse, PaginationMeta};

impl<T: Serialize> IntoResponse for ApiResponse<T> {
    fn into_response(self) -> Response {
        (StatusCode::OK, Json(self)).into_response()
    }
}

impl<T: Serialize> IntoResponse for PaginatedResponse<T> {
    fn into_response(self) -> Response {
        (StatusCode::OK, Json(self)).into_response()
    }
}

/// Wrapper returning `201 Created` with the standard `{ "data": ... }` JSON envelope.
#[derive(Debug)]
pub struct Created<T: Serialize>(pub ApiResponse<T>);

impl<T: Serialize> Created<T> {
    pub fn new(data: T) -> Self {
        Self(ApiResponse::new(data))
    }
}

impl<T: Serialize> IntoResponse for Created<T> {
    fn into_response(self) -> Response {
        (StatusCode::CREATED, Json(self.0)).into_response()
    }
}

/// Empty `204 No Content` response for endpoints with no response body (e.g., logout, delete).
#[derive(Debug, Clone, Copy)]
pub struct NoContent;

impl IntoResponse for NoContent {
    fn into_response(self) -> Response {
        StatusCode::NO_CONTENT.into_response()
    }
}

/// Return `200 OK` with `{ "data": data }`.
pub fn ok<T: Serialize>(data: T) -> ApiResponse<T> {
    ApiResponse::new(data)
}

/// Return `201 Created` with `{ "data": data }`.
pub fn created<T: Serialize>(data: T) -> Created<T> {
    Created::new(data)
}

/// Return `200 OK` with `{ "data": items, "pagination": meta }`.
pub fn paginated<T: Serialize>(data: Vec<T>, pagination: PaginationMeta) -> PaginatedResponse<T> {
    PaginatedResponse::new(data, pagination)
}

/// Return `200 OK` with `{ "data": { "message": "..." } }`.
pub fn message(text: impl Into<String>) -> ApiResponse<MessageResponse> {
    ApiResponse::new(MessageResponse::new(text))
}
