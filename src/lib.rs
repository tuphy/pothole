//! Standardized, structured errors for Tuphy Rust projects.
//!
//! Enable the `serde` feature to serialize errors, e.g. as JSON API responses.

mod validation;

pub use validation::{FieldError, Param, ValidationErrors};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Bad request: {0}")]
    BadRequest(String),

    #[error("Validation failed")]
    Validation(#[from] ValidationErrors),

    #[error("Conflict: {0}")]
    Conflict(String),

    #[error("Internal server error")]
    Internal,

    #[error("Resource not found")]
    NotFound,

    #[error("Not implemented")]
    NotImplemented,
}

impl Error {
    /// A stable, machine-readable code for this error, e.g. `"not_found"`.
    pub fn code(&self) -> &'static str {
        match self {
            Error::BadRequest(_) => "bad_request",
            Error::Validation(_) => "validation_failed",
            Error::Conflict(_) => "conflict",
            Error::Internal => "internal",
            Error::NotFound => "not_found",
            Error::NotImplemented => "not_implemented",
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Serializes as `{"code": ..., "message": ..., "fields"?: [...]}`.
/// `fields` is only present for [`Error::Validation`].
#[cfg(feature = "serde")]
impl serde::Serialize for Error {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;

        let fields = match self {
            Error::Validation(errors) => Some(errors),
            _ => None,
        };
        let mut map = serializer.serialize_map(Some(if fields.is_some() { 3 } else { 2 }))?;
        map.serialize_entry("code", self.code())?;
        map.serialize_entry("message", &self.to_string())?;
        if let Some(fields) = fields {
            map.serialize_entry("fields", fields)?;
        }
        map.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_errors_convert_with_question_mark() {
        fn run() -> Result<()> {
            let mut errors = ValidationErrors::new();
            errors.push(FieldError::new("name", "required", "is required"));
            Err(errors)?
        }

        let err = run().unwrap_err();
        assert_eq!(err.code(), "validation_failed");
        assert_eq!(err.to_string(), "Validation failed");
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serializes_to_json() {
        let mut errors = ValidationErrors::new();
        errors.push(
            FieldError::new("name", "too_short", "must be at least 3 characters")
                .with_param("min", 3),
        );
        let json = serde_json::to_value(Error::Validation(errors)).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "code": "validation_failed",
                "message": "Validation failed",
                "fields": [{
                    "path": "name",
                    "code": "too_short",
                    "message": "must be at least 3 characters",
                    "params": { "min": 3 }
                }]
            })
        );

        let json = serde_json::to_value(Error::NotFound).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "code": "not_found", "message": "Resource not found" })
        );
    }
}
