use std::fmt;
use std::process::Command;

use serde::{Deserialize, Serialize};

/// Distribution form of a package artifact, serving as the primary routing criterion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArtifactKind {
    /// Prebuilt binary with zero local compilation.
    PrebuiltBinary,
    /// Installation script or package-manager-managed artifact (including Homebrew bottles).
    ScriptInstall,
    /// Requires compiling from source.
    SourceBuild,
    /// Unknown artifact type.
    Unknown,
}

impl ArtifactKind {
    /// Returns the short canonical label for this artifact kind.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PrebuiltBinary => "prebuilt",
            Self::ScriptInstall => "script",
            Self::SourceBuild => "source",
            Self::Unknown => "unknown",
        }
    }
}

impl fmt::Display for ArtifactKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Candidate installation option proposed by a provider for `name`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageCandidate {
    pub name: String,
    pub version: Option<String>,
    /// Provider identifier, such as `"cargo-binstall"`, `"brew"`, `"npm"`, or `"pip"`.
    pub provider_id: String,
    pub artifact: ArtifactKind,
    /// Declared dependency count, used to penalize heavy dependency trees during scoring.
    pub dependency_count: u32,
}

/// Concrete installation plan to execute, storing `command` as an `argv` list rather than a shell string.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallPlan {
    pub provider_id: String,
    pub candidate: PackageCandidate,
    pub command: Vec<String>,
    /// Human-readable rationale for selecting this plan, meant to be printed by the CLI.
    pub reason: String,
}

impl InstallPlan {
    /// Joins `command` into a space-separated display string for logging and CLI output.
    pub fn command_line(&self) -> String {
        self.command.join(" ")
    }
}

/// Errors returned by provider availability checks, planning, and command execution.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("provider `{0}` is unavailable")]
    ProviderUnavailable(String),
    #[error("provider `{0}` could not plan an install")]
    NoPlan(String),
    #[error("execution failed: {0}")]
    Execution(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Crate-wide result alias for provider operations.
pub type Result<T> = std::result::Result<T, Error>;

/// Unified interface across package manager backends.
///
/// Providers do not manage underlying filesystem layouts directly; they only detect availability,
/// probe packages, build `argv` plans, and execute them.
pub trait Provider: Send + Sync {
    /// Stable identifier matching `InstallPlan::provider_id`.
    fn id(&self) -> &'static str;

    /// Returns whether the provider can be invoked on this machine (required binaries, auth state, etc.).
    fn is_available(&self) -> bool;

    /// Probes whether `name` can be installed through this provider and returns candidate metadata.
    fn probe(&self, name: &str) -> Option<PackageCandidate>;

    /// Builds an executable `argv` plan for `candidate`.
    fn plan(&self, candidate: &PackageCandidate) -> Option<InstallPlan>;

    /// Executes `plan` directly via `Command::status`, inheriting standard I/O streams.
    fn execute(&self, plan: &InstallPlan) -> Result<()> {
        let Some((program, args)) = plan.command.split_first() else {
            return Err(Error::Execution("empty command".into()));
        };

        let status = Command::new(program).args(args).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(Error::Execution(format!(
                "`{}` exited with {}",
                plan.command_line(),
                status
            )))
        }
    }
}
