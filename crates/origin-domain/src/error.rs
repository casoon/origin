//! The normalised error model.
//!
//! Adapters translate their native errors (`reqwest`, `rusqlite`, `tauri`, ...) into
//! [`AppError`] at the boundary. Nothing else ever reaches the frontend, so the UI can
//! offer one consistent error experience.

use serde::{Deserialize, Serialize};

pub type Result<T, E = AppError> = std::result::Result<T, E>;

/// Stable, serialisable classification of a failure.
///
/// The frontend switches on this — never on an error message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    Authentication,
    Permission,
    Network,
    Offline,
    RateLimited,
    Storage,
    ExternalService,
    Validation,
    /// The data changed since the caller read it (optimistic locking, ADR-0035).
    Conflict,
    Configuration,
    Internal,
}

impl ErrorKind {
    /// Whether retrying the same operation later can plausibly succeed.
    pub fn is_retryable(self) -> bool {
        matches!(
            self,
            Self::Network | Self::Offline | Self::RateLimited | Self::ExternalService
        )
    }

    /// Whether the user has to act (re-authenticate, grant access, fix config).
    pub fn needs_user_action(self) -> bool {
        matches!(
            self,
            Self::Authentication
                | Self::Permission
                | Self::Configuration
                | Self::Validation
                | Self::Conflict
        )
    }
}

/// One clash behind a refused change, next to the sentence in [`ErrorContract::message`].
///
/// `kind` is the product's own code (e.g. `capacity`), so a view can offer the matching
/// way out without reading the message; Origin does not interpret it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ErrorConflict {
    pub kind: String,
    pub message: String,
}

impl ErrorConflict {
    pub fn new(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("authentication failed: {0}")]
    Authentication(String),

    #[error("permission denied: {0}")]
    Permission(String),

    #[error("network error: {0}")]
    Network(String),

    #[error("offline: {0}")]
    Offline(String),

    #[error("rate limited: {message}")]
    RateLimited {
        message: String,
        /// Seconds to wait before the next attempt, if the service told us.
        retry_after_seconds: Option<u64>,
    },

    #[error("storage error: {0}")]
    Storage(String),

    #[error("external service error: {0}")]
    ExternalService(String),

    #[error("validation error: {0}")]
    Validation(String),

    /// A [`AppError::Validation`] that also names every blocking clash, with its kind.
    /// `message` is the sentence of the first one.
    #[error("validation error: {message}")]
    ValidationConflicts {
        message: String,
        conflicts: Vec<ErrorConflict>,
    },

    /// Someone else changed the same record in the meantime; the caller has to reload
    /// before it can change it. Not retryable: the same call fails the same way.
    #[error("conflict: {0}")]
    Conflict(String),

    #[error("configuration error: {0}")]
    Configuration(String),

    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn kind(&self) -> ErrorKind {
        match self {
            Self::Authentication(_) => ErrorKind::Authentication,
            Self::Permission(_) => ErrorKind::Permission,
            Self::Network(_) => ErrorKind::Network,
            Self::Offline(_) => ErrorKind::Offline,
            Self::RateLimited { .. } => ErrorKind::RateLimited,
            Self::Storage(_) => ErrorKind::Storage,
            Self::ExternalService(_) => ErrorKind::ExternalService,
            Self::Validation(_) | Self::ValidationConflicts { .. } => ErrorKind::Validation,
            Self::Conflict(_) => ErrorKind::Conflict,
            Self::Configuration(_) => ErrorKind::Configuration,
            Self::Internal(_) => ErrorKind::Internal,
        }
    }

    pub fn is_retryable(&self) -> bool {
        self.kind().is_retryable()
    }

    /// The text a caller wrote into the error, without the category prefix `Display`
    /// adds for logs.
    fn detail(&self) -> &str {
        match self {
            Self::Authentication(detail)
            | Self::Permission(detail)
            | Self::Network(detail)
            | Self::Offline(detail)
            | Self::Storage(detail)
            | Self::ExternalService(detail)
            | Self::Validation(detail)
            | Self::Conflict(detail)
            | Self::Configuration(detail)
            | Self::Internal(detail) => detail,
            Self::RateLimited { message, .. } | Self::ValidationConflicts { message, .. } => {
                message
            }
        }
    }

    /// The sentence for the person in front of the screen.
    ///
    /// `Display` reads `validation error: the name must not be empty` — right for a log,
    /// where the category matters and nobody else reads it. Shown to a person, the
    /// English prefix is noise, and the category already travels
    /// separately as [`ErrorContract::kind`] for any code that needs to branch on it. So
    /// this is the detail alone, with its first letter capitalised: details are written
    /// to follow the prefix (`the name …`), so on their own they would start mid-sentence.
    ///
    /// An empty detail falls back to `Display`, so a caller who wrote no text still
    /// yields something better than a blank banner.
    pub fn human_message(&self) -> String {
        let detail = self.detail().trim();
        let mut characters = detail.chars();
        match characters.next() {
            Some(first) => first.to_uppercase().chain(characters).collect(),
            None => self.to_string(),
        }
    }

    /// The IPC representation. This is what the frontend receives — never a raw
    /// `rusqlite::Error` or `reqwest::Error`.
    pub fn to_contract(&self) -> ErrorContract {
        ErrorContract {
            kind: self.kind(),
            message: self.human_message(),
            retryable: self.is_retryable(),
            needs_user_action: self.kind().needs_user_action(),
            conflicts: match self {
                Self::ValidationConflicts { conflicts, .. } => conflicts.clone(),
                _ => Vec::new(),
            },
            retry_after_seconds: match self {
                Self::RateLimited {
                    retry_after_seconds,
                    ..
                } => *retry_after_seconds,
                _ => None,
            },
        }
    }

    pub fn storage(message: impl Into<String>) -> Self {
        Self::Storage(message.into())
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal(message.into())
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::Validation(message.into())
    }

    /// A refusal that lists its clashes; `conflicts` must not be empty, its first entry
    /// supplies the message.
    pub fn validation_conflicts(conflicts: Vec<ErrorConflict>) -> Self {
        let message = conflicts
            .first()
            .map(|conflict| conflict.message.clone())
            .unwrap_or_default();
        Self::ValidationConflicts { message, conflicts }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::Conflict(message.into())
    }

    pub fn configuration(message: impl Into<String>) -> Self {
        Self::Configuration(message.into())
    }
}

/// Serialisable error payload crossing the IPC boundary.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct ErrorContract {
    pub kind: ErrorKind,
    /// A sentence for a person, ready to show as it is — no category prefix, since that is
    /// what `kind` is for. Logs keep the prefixed form (`AppError`'s `Display`).
    pub message: String,
    pub retryable: bool,
    pub needs_user_action: bool,
    pub retry_after_seconds: Option<u64>,
    /// The clashes behind a refused change, empty for every other error. The message
    /// stays the readable form; this lets a view branch on the kind.
    #[serde(default)]
    pub conflicts: Vec<ErrorConflict>,
}

impl From<&AppError> for ErrorContract {
    fn from(error: &AppError) -> Self {
        error.to_contract()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limit_is_retryable_and_carries_retry_after() {
        let error = AppError::RateLimited {
            message: "secondary rate limit".into(),
            retry_after_seconds: Some(60),
        };
        let contract = error.to_contract();

        assert_eq!(contract.kind, ErrorKind::RateLimited);
        assert!(contract.retryable);
        assert_eq!(contract.retry_after_seconds, Some(60));
    }

    #[test]
    fn the_contract_message_is_for_people_and_the_log_keeps_the_category() {
        let error = AppError::validation("the name must not be empty");

        // What a person sees: a sentence, no English category in front of it.
        assert_eq!(error.to_contract().message, "The name must not be empty");
        // The category still reaches code that needs it — just not through the text.
        assert_eq!(error.to_contract().kind, ErrorKind::Validation);
        // And the log line is unchanged.
        assert_eq!(
            error.to_string(),
            "validation error: the name must not be empty"
        );
    }

    #[test]
    fn a_rate_limit_shows_its_own_message() {
        let error = AppError::RateLimited {
            message: "too many requests, please wait".into(),
            retry_after_seconds: Some(30),
        };

        assert_eq!(
            error.to_contract().message,
            "Too many requests, please wait"
        );
    }

    #[test]
    fn an_empty_detail_falls_back_to_the_log_form() {
        // A blank banner explains nothing; the prefixed form at least names the category.
        assert_eq!(
            AppError::internal("  ").to_contract().message,
            "internal error:   "
        );
    }

    #[test]
    fn authentication_needs_user_action_and_is_not_retryable() {
        let contract = AppError::Authentication("token expired".into()).to_contract();

        assert!(contract.needs_user_action);
        assert!(!contract.retryable);
    }

    #[test]
    fn a_conflict_carries_its_own_kind_and_is_not_retryable() {
        let contract =
            AppError::conflict("Changed by Anna in the meantime, please reload").to_contract();

        assert_eq!(contract.kind, ErrorKind::Conflict);
        assert_eq!(
            contract.message,
            "Changed by Anna in the meantime, please reload"
        );
        assert!(!contract.retryable);
        assert!(contract.needs_user_action);
    }

    #[test]
    fn conflicts_travel_with_their_kind_and_the_first_one_is_the_message() {
        let error = AppError::validation_conflicts(vec![
            ErrorConflict::new("capacity", "No free place left"),
            ErrorConflict::new("room", "Room taken"),
        ]);
        let contract = error.to_contract();

        assert_eq!(contract.kind, ErrorKind::Validation);
        assert_eq!(contract.message, "No free place left");
        assert_eq!(contract.conflicts.len(), 2);
        assert_eq!(contract.conflicts[0].kind, "capacity");
        assert_eq!(error.to_string(), "validation error: No free place left");
        assert!(AppError::validation("x").to_contract().conflicts.is_empty());
    }
}
