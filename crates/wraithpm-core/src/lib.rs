use serde::{Deserialize, Serialize};
use std::process::Command;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("provider '{provider}' is unavailable")]
    ProviderUnavailable { provider: String },

    #[error("package '{package}' not found")]
    PackageNotFound { package: String },

    #[error("command execution failed: {0}")]
    CommandFailed(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArtifactKind {
    PrebuiltBinary,
    ScriptInstall,
    SourceBuild,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallPlan {
    pub candidate: PackageCandidate,
    pub score: i64,
    pub reason: String,
    pub command_preview: String,
}

pub trait Provider: Send + Sync {
    fn id(&self) -> &'static str;
    fn is_available(&self) -> bool;
    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>>;
    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan>;

    fn update_command(&self, _package: &str) -> Option<Command> {
        None
    }

    fn uninstall_command(&self, _package: &str) -> Option<Command> {
        None
    }
}