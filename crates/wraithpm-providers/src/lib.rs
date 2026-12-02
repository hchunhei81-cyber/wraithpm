use std::process::Command;
use wraithpm_core::{ArtifactKind, Error, InstallPlan, PackageCandidate, Provider, Result};

fn command_exists(bin: &str) -> bool {
    Command::new(bin)
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn default_providers() -> Vec<Box<dyn Provider>> {
    vec![
        Box::new(CargoBinstallProvider),
        Box::new(BrewProvider),
        Box::new(NpmProvider),
        Box::new(PipProvider),
    ]
}

pub struct CargoBinstallProvider;

impl Provider for CargoBinstallProvider {
    fn id(&self) -> &'static str {
        "cargo-binstall"
    }

    fn is_available(&self) -> bool {
        command_exists("cargo")
            && Command::new("cargo")
                .args(["binstall", "--version"])
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("cargo")
            .args(["binstall", "--dry-run", "--no-confirm", package])
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        Ok(Some(PackageCandidate {
            name: package.to_string(),
            version: None,
            provider_id: self.id().to_string(),
            artifact_kind: ArtifactKind::PrebuiltBinary,
            dependency_count: 0,
        }))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let preview = format!(
            "cargo binstall --no-confirm --disable-strategies compile {}",
            candidate.name
        );
        let score = 1000_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: "Prebuilt Rust binary via cargo-binstall without local compilation".to_string(),
            command_preview: preview,
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("cargo");
        cmd.args(["binstall", "--no-confirm", package]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("cargo");
        cmd.args(["uninstall", package]);
        Some(cmd)
    }
}

pub struct BrewProvider;

impl Provider for BrewProvider {
    fn id(&self) -> &'static str {
        "brew"
    }

    fn is_available(&self) -> bool {
        command_exists("brew")
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("brew")
            .args(["info", "--json=v2", package])
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        let parsed: serde_json::Value =
            serde_json::from_slice(&output.stdout).unwrap_or(serde_json::Value::Null);
        let formula = parsed["formulae"].as_array().and_then(|arr| arr.first());

        let version = formula
            .and_then(|f| f["versions"]["stable"].as_str())
            .map(|s| s.to_string());

        let has_bottle = formula
            .and_then(|f| f["bottle"]["stable"]["files"].as_object())
            .map(|obj| !obj.is_empty())
            .unwrap_or(false);

        let dep_count_u32 = formula
            .and_then(|f| f["dependencies"].as_array())
            .map(|deps| deps.len() as u32)
            .unwrap_or(0);

        let dependency_count: usize = dep_count_u32.try_into().unwrap_or(0);
        let artifact_kind = if has_bottle {
            ArtifactKind::PrebuiltBinary
        } else {
            ArtifactKind::SourceBuild
        };

        Ok(Some(PackageCandidate {
            name: package.to_string(),
            version,
            provider_id: self.id().to_string(),
            artifact_kind,
            dependency_count,
        }))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let base: i64 = match candidate.artifact_kind {
            ArtifactKind::PrebuiltBinary => 1000,
            ArtifactKind::ScriptInstall => 500,
            ArtifactKind::SourceBuild => 100,
            ArtifactKind::Unknown => 0,
        };
        let score = base.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: format!(
                "Homebrew {:?} with {} dependencies",
                candidate.artifact_kind, candidate.dependency_count
            ),
            command_preview: format!("brew install {}", candidate.name),
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("brew");
        cmd.args(["upgrade", package]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("brew");
        cmd.args(["uninstall", package]);
        Some(cmd)
    }
}

pub struct NpmProvider;

impl Provider for NpmProvider {
    fn id(&self) -> &'static str {
        "npm"
    }

    fn is_available(&self) -> bool {
        command_exists("npm")
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("npm")
            .args(["view", package, "version", "--json"])
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        let version: Option<String> = serde_json::from_slice(&output.stdout).ok();

        Ok(Some(PackageCandidate {
            name: package.to_string(),
            version,
            provider_id: self.id().to_string(),
            artifact_kind: ArtifactKind::ScriptInstall,
            dependency_count: 0,
        }))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let score = 500_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: "Global npm CLI package installation".to_string(),
            command_preview: format!("npm install -g {}", candidate.name),
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("npm");
        cmd.args(["install", "-g", &format!("{package}@latest")]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("npm");
        cmd.args(["uninstall", "-g", package]);
        Some(cmd)
    }
}

pub struct PipProvider;

impl PipProvider {
    fn python_bin(&self) -> Option<&'static str> {
        if command_exists("uv") {
            Some("uv")
        } else if command_exists("pip3") {
            Some("pip3")
        } else if command_exists("pip") {
            Some("pip")
        } else {
            None
        }
    }
}

impl Provider for PipProvider {
    fn id(&self) -> &'static str {
        "pip"
    }

    fn is_available(&self) -> bool {
        self.python_bin().is_some()
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        let Some(bin) = self.python_bin() else {
            return Ok(None);
        };
        if package.trim().is_empty() {
            return Ok(None);
        }

        let status = if bin == "uv" {
            Command::new("uv")
                .args(["pip", "compile", "--dry-run", "-"])
                .status()
        } else {
            Command::new(bin)
                .args(["install", "--dry-run", "--report", "-", package])
                .status()
        };

        let ok = status.map(|s| s.success()).unwrap_or(false);
        if !ok {
            return Ok(None);
        }

        Ok(Some(PackageCandidate {
            name: package.to_string(),
            version: None,
            provider_id: self.id().to_string(),
            artifact_kind: ArtifactKind::ScriptInstall,
            dependency_count: 0,
        }))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let bin = self.python_bin().unwrap_or("pip");
        let preview = if bin == "uv" {
            format!("uv tool install {}", candidate.name)
        } else {
            format!("{bin} install --user {}", candidate.name)
        };
        let score = 500_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: format!("Python package installation via {bin}"),
            command_preview: preview,
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let bin = self.python_bin()?;
        let cmd = if bin == "uv" {
            let mut c = Command::new("uv");
            c.args(["tool", "upgrade", package]);
            c
        } else {
            let mut c = Command::new(bin);
            c.args(["install", "--user", "--upgrade", package]);
            c
        };
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let bin = self.python_bin()?;
        let cmd = if bin == "uv" {
            let mut c = Command::new("uv");
            c.args(["tool", "uninstall", package]);
            c
        } else {
            let mut c = Command::new(bin);
            c.args(["uninstall", "-y", package]);
            c
        };
        Some(cmd)
    }
}
