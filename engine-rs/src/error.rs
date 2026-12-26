//! The one error type of the engine. Every failure leaves as
//! `{"error": {"code": "...", "message": "...", "details": {...}}}` with the HTTP status the `FastAPI`
//! engine gave, so `sero/web` and the tests in `engine/tests` cannot tell the two apart.

use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};

/// An API error with the `FastAPI` error body shape.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct EngineError {
    /// HTTP status code of the answer.
    pub status: StatusCode,
    /// Stable machine-readable code (`text_too_short`, `invalid_request`, ...).
    pub code: &'static str,
    /// Human readable message.
    pub message: String,
    /// Optional structured details (limits, validation errors).
    pub details: Option<Value>,
}

impl EngineError {
    /// Build an error from a status, a code and a message.
    #[must_use]
    pub fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            code,
            message: message.into(),
            details: None,
        }
    }

    /// Attach a `details` object.
    #[must_use]
    pub fn details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    /// 400 `invalid_request`.
    #[must_use]
    pub fn invalid_request(message: impl Into<String>) -> Self {
        Self::new(400, "invalid_request", message)
    }

    /// 404 `not_found`.
    #[must_use]
    pub fn not_found() -> Self {
        Self::new(404, "not_found", "Not Found")
    }

    /// 405 `method_not_allowed`.
    #[must_use]
    pub fn method_not_allowed() -> Self {
        Self::new(405, "method_not_allowed", "Method Not Allowed")
    }

    /// 401 `unauthorized`.
    #[must_use]
    pub fn unauthorized() -> Self {
        Self::new(401, "unauthorized", "Missing or wrong engine key.")
    }

    /// 503 `not_configured`: a hosted engine always needs a secret.
    #[must_use]
    pub fn not_configured() -> Self {
        Self::new(503, "not_configured", "This engine has no key configured.")
    }

    /// 500 `internal_error`.
    #[must_use]
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(500, "internal_error", message)
    }

    /// Map an `axum` JSON body rejection onto the `FastAPI` validation error (400 `invalid_request`).
    #[must_use]
    pub fn from_json_rejection(rejection: &JsonRejection) -> Self {
        Self::new(400, "invalid_request", "The request body is not valid.")
            .details(json!({"errors": [{"loc": ["body"], "msg": rejection.body_text()}]}))
    }

    /// The JSON body of the error.
    #[must_use]
    pub fn body(&self) -> Value {
        let mut err = json!({"code": self.code, "message": self.message});
        if let Some(details) = &self.details
            && let Some(obj) = err.as_object_mut()
        {
            obj.insert("details".into(), details.clone());
        }
        json!({"error": err})
    }
}

impl IntoResponse for EngineError {
    fn into_response(self) -> Response {
        (self.status, axum::Json(self.body())).into_response()
    }
}

impl From<std::io::Error> for EngineError {
    fn from(err: std::io::Error) -> Self {
        Self::internal(format!("io error: {err}"))
    }
}

impl From<serde_json::Error> for EngineError {
    fn from(err: serde_json::Error) -> Self {
        Self::invalid_request(format!("invalid JSON: {err}"))
    }
}

/// `Ok` accepts a JSON body; a rejection becomes the contract's 400 `invalid_request`.
///
/// # Errors
/// Returns 400 `invalid_request` (with the rejection message in `details.errors`) when the body is not
/// valid JSON for `T`.
pub fn parse_body<T>(body: Result<axum::Json<T>, JsonRejection>) -> Result<T, EngineError> {
    match body {
        Ok(axum::Json(value)) => Ok(value),
        Err(rejection) => Err(EngineError::from_json_rejection(&rejection)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_has_error_code_message_and_details() {
        let err = EngineError::new(422, "text_too_short", "too short").details(json!({"words": 3}));
        assert_eq!(
            err.body(),
            json!({"error": {"code": "text_too_short", "message": "too short", "details": {"words": 3}}})
        );
    }

    #[test]
    fn body_has_no_details_when_none() {
        let err = EngineError::not_found();
        assert_eq!(err.body(), json!({"error": {"code": "not_found", "message": "Not Found"}}));
    }
}
