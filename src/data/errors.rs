//! Error types for smolvm.
//!
//! # Error Message Style Guide
//!
//! All error messages follow a consistent format for clarity and actionability:
//!
//! - **Format**: `"<operation> failed: <reason>"` or `"<entity> not found: <identifier>"`
//! - **Case**: All lowercase (Rust convention for error messages)
//! - **Context**: Include relevant identifiers (VM name, path, key) when available
//! - **Actionability**: Messages should help users understand what went wrong and how to fix it
//!
//! ## Preferred Patterns
//!
//! ```text
//! // Operation failures (use "failed" consistently)
//! "vm creation failed: insufficient memory"
//! "database write failed: disk full"
//!
//! // Not found errors (use structured variants)
//! "vm not found: my-vm"
//! "mount source not found: /path/to/dir"
//!
//! // Invalid state/input errors
//! "invalid vm state: expected running, got stopped"
//! "invalid mount path: source must be absolute"
//! ```
//!
//! ## Anti-patterns to Avoid
//!
//! ```text
//! // Don't use "error" as a suffix - redundant
//! "storage error: ..."  // Bad
//! "storage operation failed: ..."  // Good
//!
//! // Don't omit context when available
//! "failed to open database"  // Bad - which database?
//! "database open failed: /path/to/db"  // Good
//! ```

use std::path::PathBuf;
use thiserror::Error;

/// Classification for agent errors, used to map to HTTP status codes
/// without fragile string matching on error messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AgentErrorKind {
    /// Resource not found (maps to 404).
    NotFound,
    /// Conflict / resource already exists (maps to 409).
    Conflict,
    /// Refused by this server's policy (maps to 403).
    Forbidden,
    /// General error (maps to 500).
    #[default]
    Other,
}

/// Result type alias using smolvm's Error type.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors that can occur in smolvm operations.
///
/// Error messages follow a consistent format. See module documentation for style guide.
#[derive(Error, Debug)]
pub enum Error {
    // ========================================================================
    // VM Lifecycle Errors
    // ========================================================================
    /// Failed to create a VM.
    #[error("vm creation failed: {0}")]
    VmCreation(String),

    /// VM not found by name.
    #[error("vm not found: {name}")]
    VmNotFound {
        /// Name of the VM that was not found.
        name: String,
    },

    /// Hypervisor is not available on this system.
    #[error("hypervisor not available: {0}")]
    HypervisorUnavailable(String),

    /// A stop or delete of the machine cut off an operation still running on
    /// it, such as a command or a file transfer.
    #[error("{operation} failed: machine '{name}' was {by} while it ran ({reason})")]
    Interrupted {
        /// Machine the operation ran on.
        name: String,
        /// What was cut off ("exec", "write file", ...).
        operation: String,
        /// What happened to the machine: "stopped" or "deleted".
        by: String,
        /// The failure the operation itself saw.
        reason: String,
    },

    /// VM is in an invalid state for the requested operation.
    #[error("invalid vm state: expected {expected}, got {actual}")]
    InvalidState {
        /// Expected state.
        expected: String,
        /// Actual state.
        actual: String,
    },

    // ========================================================================
    // Rootfs Errors
    // ========================================================================
    /// Rootfs operation failed.
    #[error("rootfs operation failed: {0}")]
    Rootfs(String),

    /// Rootfs path does not exist.
    #[error("rootfs not found: {}", path.display())]
    RootfsNotFound {
        /// Path that was not found.
        path: PathBuf,
    },

    // ========================================================================
    // Storage Errors
    // ========================================================================
    /// Storage operation failed.
    #[error("storage operation failed: {operation}: {reason}")]
    Storage {
        /// The operation that failed (e.g., "create directory", "copy template").
        operation: String,
        /// The reason for the failure.
        reason: String,
    },

    /// Disk not found at expected path.
    #[error("disk not found: {}", path.display())]
    DiskNotFound {
        /// Path to the disk.
        path: PathBuf,
    },

    // ========================================================================
    // Mount Errors
    // ========================================================================
    /// Mount operation failed.
    #[error("mount operation failed: {operation}: {reason}")]
    Mount {
        /// The operation that failed (e.g., "validate source", "canonicalize path").
        operation: String,
        /// The reason for the failure.
        reason: String,
    },

    /// Invalid mount path specification.
    #[error("invalid mount path: {reason}")]
    InvalidMountPath {
        /// Explanation of why the path is invalid.
        reason: String,
    },

    /// Mount source path does not exist.
    #[error("mount source not found: {}", path.display())]
    MountSourceNotFound {
        /// Path that was not found.
        path: PathBuf,
    },

    // ========================================================================
    // Configuration Errors
    // ========================================================================
    /// Configuration operation failed.
    #[error("config operation failed: {operation}: {reason}")]
    Config {
        /// The operation that failed (e.g., "load", "save", "parse").
        operation: String,
        /// The reason for the failure.
        reason: String,
    },

    // ========================================================================
    // Database Errors
    // ========================================================================
    /// Database operation failed.
    #[error("database operation failed: {operation}: {reason}")]
    Database {
        /// The operation that failed (e.g., "open", "read", "write").
        operation: String,
        /// The reason for the failure.
        reason: String,
    },

    /// Database is not available (closed or not initialized).
    #[error("database not available: {0}")]
    DatabaseUnavailable(String),

    // ========================================================================
    // Command Execution Errors
    // ========================================================================
    /// External command failed.
    #[error("command '{command}' failed: {reason}")]
    CommandFailed {
        /// The command that failed.
        command: String,
        /// Error message or reason for failure.
        reason: String,
    },

    // ========================================================================
    // Agent VM Errors
    // ========================================================================
    /// Agent operation failed (structured).
    #[error("agent operation failed: {operation}: {reason}")]
    Agent {
        /// The operation that failed (e.g., "start", "connect", "pull image").
        operation: String,
        /// The reason for the failure.
        reason: String,
        /// Classification for HTTP status mapping.
        kind: AgentErrorKind,
    },

    // ========================================================================
    // KVM Errors (Linux)
    // ========================================================================
    /// KVM is not available (module not loaded).
    #[error("kvm not available: {0}")]
    KvmUnavailable(String),

    /// KVM permission denied (user not in kvm group).
    #[error("kvm permission denied: {0}")]
    KvmPermission(String),

    // ========================================================================
    // IO Errors
    // ========================================================================
    /// IO error wrapper.
    #[error("io operation failed: {0}")]
    Io(#[from] std::io::Error),
}

impl Error {
    /// A stable code naming what kind of failure this is, the same one the
    /// SDKs put on `SmolError.code`, for callers that branch on the kind of
    /// failure instead of matching message text (`smolvm --error-format json`).
    pub fn code(&self) -> &'static str {
        match self {
            Self::VmNotFound { .. }
            | Self::RootfsNotFound { .. }
            | Self::DiskNotFound { .. }
            | Self::MountSourceNotFound { .. } => "NOT_FOUND",
            Self::Agent { kind, .. } => match kind {
                AgentErrorKind::NotFound => "NOT_FOUND",
                AgentErrorKind::Conflict => "CONFLICT",
                AgentErrorKind::Forbidden => "FORBIDDEN",
                AgentErrorKind::Other => "SMOLVM_ERROR",
            },
            Self::Interrupted { .. } => "INTERRUPTED",
            Self::InvalidState { .. } => "INVALID_STATE",
            Self::HypervisorUnavailable(_) => "HYPERVISOR_UNAVAILABLE",
            Self::KvmUnavailable(_) | Self::KvmPermission(_) => "KVM_UNAVAILABLE",
            Self::Storage { .. } => "STORAGE_ERROR",
            Self::Mount { .. } | Self::InvalidMountPath { .. } => "MOUNT_ERROR",
            Self::Config { .. } => "CONFIG_ERROR",
            Self::CommandFailed { .. } => "COMMAND_FAILED",
            _ => "SMOLVM_ERROR",
        }
    }

    // ========================================================================
    // VM Error Constructors
    // ========================================================================

    /// Create a VM creation error.
    pub fn vm_creation(reason: impl Into<String>) -> Self {
        Self::VmCreation(reason.into())
    }

    /// Create a VM not found error.
    pub fn vm_not_found(name: impl Into<String>) -> Self {
        Self::VmNotFound { name: name.into() }
    }

    // ========================================================================
    // Rootfs Error Constructors
    // ========================================================================

    /// Create a rootfs operation error.
    pub fn rootfs(reason: impl Into<String>) -> Self {
        Self::Rootfs(reason.into())
    }

    // ========================================================================
    // Storage Error Constructors
    // ========================================================================

    /// Create a storage operation error.
    pub fn storage(operation: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Storage {
            operation: operation.into(),
            reason: reason.into(),
        }
    }

    // ========================================================================
    // Mount Error Constructors
    // ========================================================================

    /// Create a mount operation error.
    pub fn mount(operation: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Mount {
            operation: operation.into(),
            reason: reason.into(),
        }
    }

    /// Create an invalid mount path error.
    pub fn invalid_mount_path(reason: impl Into<String>) -> Self {
        Self::InvalidMountPath {
            reason: reason.into(),
        }
    }

    // ========================================================================
    // Config Error Constructors
    // ========================================================================

    /// Create a config operation error.
    pub fn config(operation: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Config {
            operation: operation.into(),
            reason: reason.into(),
        }
    }

    // ========================================================================
    // Database Error Constructors
    // ========================================================================

    /// Create a database operation error.
    pub fn database(operation: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Database {
            operation: operation.into(),
            reason: reason.into(),
        }
    }

    /// Create a database unavailable error.
    pub fn database_unavailable(reason: impl Into<String>) -> Self {
        Self::DatabaseUnavailable(reason.into())
    }

    // ========================================================================
    // Command Error Constructors
    // ========================================================================

    /// Create a command failed error.
    pub fn command_failed(command: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::CommandFailed {
            command: command.into(),
            reason: reason.into(),
        }
    }

    // ========================================================================
    // Agent Error Constructors
    // ========================================================================

    /// Create an agent operation error.
    pub fn agent(operation: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Agent {
            operation: operation.into(),
            reason: reason.into(),
            kind: AgentErrorKind::Other,
        }
    }

    /// Create an agent "not found" error (maps to 404).
    pub fn agent_not_found(operation: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Agent {
            operation: operation.into(),
            reason: reason.into(),
            kind: AgentErrorKind::NotFound,
        }
    }

    /// Create an agent "conflict" error (maps to 409).
    pub fn agent_conflict(operation: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Agent {
            operation: operation.into(),
            reason: reason.into(),
            kind: AgentErrorKind::Conflict,
        }
    }

    /// Create an agent "forbidden" error (maps to 403): this server's policy
    /// refuses the operation.
    pub fn agent_forbidden(operation: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Agent {
            operation: operation.into(),
            reason: reason.into(),
            kind: AgentErrorKind::Forbidden,
        }
    }

    // ========================================================================
    // KVM Error Constructors
    // ========================================================================

    /// Create a KVM unavailable error.
    pub fn kvm_unavailable(reason: impl Into<String>) -> Self {
        Self::KvmUnavailable(reason.into())
    }

    /// Create a KVM permission error.
    pub fn kvm_permission(reason: impl Into<String>) -> Self {
        Self::KvmPermission(reason.into())
    }

    /// Returns true if this is an `Io` variant.
    pub fn is_io(&self) -> bool {
        matches!(self, Self::Io(_))
    }

    /// If this is an `Io` variant, return the inner `ErrorKind`.
    pub fn source_io_error_kind(&self) -> Option<std::io::ErrorKind> {
        match self {
            Self::Io(e) => Some(e.kind()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_name_the_kind_of_failure() {
        assert_eq!(Error::vm_not_found("m").code(), "NOT_FOUND");
        assert_eq!(
            Error::agent_not_found("read file", "no such file").code(),
            "NOT_FOUND"
        );
        assert_eq!(Error::agent_conflict("stop", "busy").code(), "CONFLICT");
        assert_eq!(Error::config("x", "y").code(), "CONFIG_ERROR");
        assert_eq!(Error::agent("x", "y").code(), "SMOLVM_ERROR");
        let cut = Error::Interrupted {
            name: "m".into(),
            operation: "exec".into(),
            by: "stopped".into(),
            reason: "closed".into(),
        };
        assert_eq!(cut.code(), "INTERRUPTED");
    }

    /// Each message says what was attempted and why it failed.
    #[test]
    fn test_messages_name_the_subject_and_the_reason() {
        let path = || PathBuf::from("/my/path");
        for (name, err, parts) in [
            (
                "vm_not_found",
                Error::vm_not_found("my-test-vm"),
                &["my-test-vm", "not found"][..],
            ),
            (
                "vm_creation",
                Error::vm_creation("insufficient memory"),
                &["creation failed", "insufficient memory"],
            ),
            (
                "InvalidState",
                Error::InvalidState {
                    expected: "running".to_string(),
                    actual: "stopped".to_string(),
                },
                &["running", "stopped"],
            ),
            (
                "storage",
                Error::storage("create directory", "permission denied"),
                &["create directory", "operation failed", "permission denied"],
            ),
            (
                "MountSourceNotFound",
                Error::MountSourceNotFound { path: path() },
                &["/my/path", "not found"],
            ),
            (
                "mount",
                Error::mount("validate source", "path does not exist"),
                &["validate source", "failed", "path does not exist"],
            ),
            (
                "invalid_mount_path",
                Error::invalid_mount_path("source must be absolute"),
                &["invalid mount path", "absolute"],
            ),
            (
                "RootfsNotFound",
                Error::RootfsNotFound { path: path() },
                &["/my/path", "not found"],
            ),
            (
                "DiskNotFound",
                Error::DiskNotFound { path: path() },
                &["not found"],
            ),
            (
                "database",
                Error::database("open", "file locked by another process"),
                &["open", "operation failed", "file locked"],
            ),
            (
                "database_unavailable",
                Error::database_unavailable("database is closed"),
                &["not available", "closed"],
            ),
            (
                "command_failed",
                Error::command_failed("crane", "image not found"),
                &["crane", "failed", "image not found"],
            ),
            (
                "agent",
                Error::agent("pull image", "registry unavailable"),
                &["pull image", "operation failed", "registry unavailable"],
            ),
            (
                "config",
                Error::config("load", "file not found"),
                &["load", "file not found"],
            ),
        ] {
            let msg = err.to_string();
            for part in parts {
                assert!(msg.contains(part), "{name}: no {part:?} in {msg:?}");
            }
        }
    }

    #[test]
    fn test_all_errors_are_lowercase() {
        // Verify error messages don't start with capital letters (Rust convention)
        let errors: Vec<Error> = vec![
            Error::vm_creation("test"),
            Error::vm_not_found("test"),
            Error::rootfs("test"),
            Error::storage("op", "reason"),
            Error::mount("op", "reason"),
            Error::invalid_mount_path("reason"),
            Error::config("op", "reason"),
            Error::database("op", "reason"),
            Error::database_unavailable("reason"),
            Error::command_failed("cmd", "reason"),
            Error::agent("op", "reason"),
            Error::kvm_unavailable("reason"),
            Error::kvm_permission("reason"),
        ];

        for err in errors {
            let msg = err.to_string();
            let first_char = msg.chars().next().unwrap();
            assert!(
                first_char.is_lowercase(),
                "Error message should start lowercase: {}",
                msg
            );
        }
    }
}
