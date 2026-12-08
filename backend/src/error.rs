use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

/// Typed application error. Client-visible responses always use a stable
/// machine-readable `code` plus a human message; internal details are logged but
/// never serialised.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{2}")]
    Api(StatusCode, String, String, Option<serde_json::Value>),
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error(transparent)]
    Anyhow(#[from] anyhow::Error),
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    NotFound(String),
}

impl AppError {
    pub fn api(
        status: StatusCode,
        code: impl Into<String>,
        message: impl Into<String>,
        details: Option<serde_json::Value>,
    ) -> Self {
        Self::Api(status, code.into(), message.into(), details)
    }

    pub fn bad_request(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Api(StatusCode::BAD_REQUEST, code.into(), message.into(), None)
    }

    pub fn unauthorized(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Api(StatusCode::UNAUTHORIZED, code.into(), message.into(), None)
    }

    pub fn forbidden(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Api(StatusCode::FORBIDDEN, code.into(), message.into(), None)
    }

    pub fn not_found(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Api(StatusCode::NOT_FOUND, code.into(), message.into(), None)
    }

    pub fn conflict(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Api(StatusCode::CONFLICT, code.into(), message.into(), None)
    }

    pub fn conflict_with_details(
        code: impl Into<String>,
        message: impl Into<String>,
        details: serde_json::Value,
    ) -> Self {
        Self::Api(
            StatusCode::CONFLICT,
            code.into(),
            message.into(),
            Some(details),
        )
    }

    pub fn unprocessable(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Api(
            StatusCode::UNPROCESSABLE_ENTITY,
            code.into(),
            message.into(),
            None,
        )
    }

    pub fn too_many_requests(message: impl Into<String>) -> Self {
        Self::Api(
            StatusCode::TOO_MANY_REQUESTS,
            "RATE_LIMITED".into(),
            message.into(),
            None,
        )
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::Api(
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR".into(),
            message.into(),
            None,
        )
    }

    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        if let AppError::Api(_, _, _, ref mut d) = self {
            *d = Some(details);
        }
        self
    }

    pub fn code(&self) -> &str {
        match self {
            AppError::Api(_, code, _, _) => code,
            AppError::Sqlx(_) => "DB_ERROR",
            AppError::Anyhow(_) => "INTERNAL_ERROR",
            AppError::BadRequest(_) => "BAD_REQUEST",
            AppError::Unauthorized(_) => "UNAUTHORIZED",
            AppError::Forbidden(_) => "FORBIDDEN",
            AppError::NotFound(_) => "NOT_FOUND",
        }
    }

    pub fn status(&self) -> StatusCode {
        match self {
            AppError::Api(status, _, _, _) => *status,
            AppError::Sqlx(_) | AppError::Anyhow(_) => StatusCode::INTERNAL_SERVER_ERROR,
            AppError::BadRequest(_) => StatusCode::BAD_REQUEST,
            AppError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            AppError::Forbidden(_) => StatusCode::FORBIDDEN,
            AppError::NotFound(_) => StatusCode::NOT_FOUND,
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(value: serde_json::Error) -> Self {
        AppError::bad_request("INVALID_JSON", value.to_string())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let status = self.status();
        if status.is_server_error() {
            tracing::error!(error = %self, code = self.code(), "request failed");
        } else {
            tracing::debug!(error = %self, code = self.code(), "request rejected");
        }

        let body = match self {
            AppError::Api(_, code, message, details) => ErrorBody {
                code,
                message,
                details,
            },
            AppError::Sqlx(_) => ErrorBody {
                code: "DB_ERROR".into(),
                message: "Database error".into(),
                details: None,
            },
            AppError::Anyhow(_) => ErrorBody {
                code: "INTERNAL_ERROR".into(),
                message: "Internal error".into(),
                details: None,
            },
            AppError::BadRequest(message) => ErrorBody {
                code: "BAD_REQUEST".into(),
                message,
                details: None,
            },
            AppError::Unauthorized(message) => ErrorBody {
                code: "UNAUTHORIZED".into(),
                message,
                details: None,
            },
            AppError::Forbidden(message) => ErrorBody {
                code: "FORBIDDEN".into(),
                message,
                details: None,
            },
            AppError::NotFound(message) => ErrorBody {
                code: "NOT_FOUND".into(),
                message,
                details: None,
            },
        };

        (status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_code_is_stable() {
        let err = AppError::conflict("SYNC_CONFLICT", "head moved");
        assert_eq!(err.status(), StatusCode::CONFLICT);
        assert_eq!(err.code(), "SYNC_CONFLICT");
    }
}
