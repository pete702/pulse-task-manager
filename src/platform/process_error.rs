//! Structured process-action failures with stable human-readable messages.

use std::fmt;

use crate::platform::trim::TrimSkipReason;

/// Why a verified process action could not be performed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessError {
    /// Protected, critical or system-owned target.
    Protected,
    /// The process could not be opened or the operation was denied.
    AccessDenied,
    /// Creation time, live identity or image path did not match the snapshot.
    IdentityMismatch,
    /// The target has exited or no longer exists.
    NotFound,
    /// The action is unavailable on this platform.
    Unsupported,
    /// Any other failure; the message is kept verbatim.
    Other(String),
}

impl ProcessError {
    /// Stable message shown to the user and used by legacy callers.
    pub fn message(&self) -> &str {
        match self {
            Self::Protected => "System process is protected",
            Self::AccessDenied => "Access denied while opening process",
            Self::IdentityMismatch => "Process identity verification failed",
            Self::NotFound => "Process not found",
            Self::Unsupported => "Process action is not supported on this platform",
            Self::Other(message) => message,
        }
    }
}

impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for ProcessError {}

impl From<TrimSkipReason> for ProcessError {
    fn from(reason: TrimSkipReason) -> Self {
        match reason {
            TrimSkipReason::Protected => Self::Protected,
            TrimSkipReason::AccessDenied => Self::AccessDenied,
            #[cfg(target_os = "windows")]
            TrimSkipReason::NotFoundOrMismatch => Self::IdentityMismatch,
            #[cfg(target_os = "windows")]
            TrimSkipReason::Other => Self::Other("Trim failed".to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_messages_are_stable() {
        assert_eq!(ProcessError::Protected.to_string(), "System process is protected");
        assert_eq!(ProcessError::AccessDenied.to_string(), "Access denied while opening process");
        assert_eq!(
            ProcessError::IdentityMismatch.to_string(),
            "Process identity verification failed"
        );
        assert_eq!(ProcessError::NotFound.to_string(), "Process not found");
        assert_eq!(
            ProcessError::Unsupported.to_string(),
            "Process action is not supported on this platform"
        );
        assert_eq!(ProcessError::Other("Trim failed".to_owned()).to_string(), "Trim failed");
    }

    #[test]
    fn clone_debug_and_equality_round_trip() {
        let error = ProcessError::Other("custom failure".to_owned());
        assert_eq!(error.clone(), error);
        assert_eq!(format!("{error:?}"), "Other(\"custom failure\")");
        assert_ne!(ProcessError::Protected, ProcessError::AccessDenied);
    }

    #[test]
    fn trim_skip_reason_converts_to_structured_error() {
        assert_eq!(ProcessError::from(TrimSkipReason::Protected), ProcessError::Protected);
        assert_eq!(ProcessError::from(TrimSkipReason::AccessDenied), ProcessError::AccessDenied);
        #[cfg(target_os = "windows")]
        {
            assert_eq!(
                ProcessError::from(TrimSkipReason::NotFoundOrMismatch),
                ProcessError::IdentityMismatch
            );
            assert_eq!(
                ProcessError::from(TrimSkipReason::Other),
                ProcessError::Other("Trim failed".to_owned())
            );
        }
    }

    #[test]
    fn error_trait_object_is_usable() {
        let error: Box<dyn std::error::Error> = Box::new(ProcessError::NotFound);
        assert_eq!(error.to_string(), "Process not found");
    }
}
