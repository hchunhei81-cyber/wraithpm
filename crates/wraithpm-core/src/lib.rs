use serde::{Deserialize, Serialize};
use std::process::Command;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("provider '{provider}' is unavailable")]
    ProviderUnavailable { provider: String },

    #[error("package '{package}' not found")]
    PackageNotFound { package: String },

    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("command execution failed: {0}")]
    CommandFailed(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArtifactKind {
    PrebuiltBinary,
    ScriptInstall,
    SourceBuild,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageCandidate {
    pub name: String,
    pub version: Option<String>,
    pub provider_id: String,
    pub artifact_kind: ArtifactKind,
    pub dependency_count: usize,
}

impl PackageCandidate {
    pub fn new(name: impl Into<String>, provider_id: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: None,
            provider_id: provider_id.into(),
            artifact_kind: ArtifactKind::default(),
            dependency_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallPlan {
    pub candidate: PackageCandidate,
    pub score: i64,
    pub reason: String,
    pub command_preview: String,
}

pub trait Provider: Send + Sync {
    /// Short identifier used in CLI flags and config (e.g. `"brew"`, `"cargo-binstall"`).
    fn id(&self) -> &'static str;

    /// Returns `true` if the underlying tool or runtime is present on the system.
    fn is_available(&self) -> bool;

    /// Checks whether `package` exists for this provider.
    /// Return `Ok(None)` when the package simply isn't present in this ecosystem,
    /// and `Err(...)` only when probing itself fails unexpectedly.
    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>>;

    /// Builds a scored installation plan for a previously probed candidate.
    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan>;

    /// Returns a command to install `package` if supported by this provider.
    fn install_command(&self, _package: &str) -> Option<Command> {
        None
    }

    /// Returns a command to update `package` if supported by this provider.
    fn update_command(&self, _package: &str) -> Option<Command> {
        None
    }

    /// Returns a command to uninstall `package` if supported by this provider.
    fn uninstall_command(&self, _package: &str) -> Option<Command> {
        None
    }
}
