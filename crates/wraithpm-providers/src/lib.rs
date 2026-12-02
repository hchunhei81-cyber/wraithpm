use std::process::{Command, Stdio};
use std::sync::OnceLock;
use wraithpm_core::{ArtifactKind, Error, InstallPlan, PackageCandidate, Provider, Result};

fn command_exists(bin: &str) -> bool {
    Command::new(bin)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn cached_bin_available(lock: &OnceLock<bool>, check: impl FnOnce() -> bool) -> bool {
    *lock.get_or_init(check)
}

fn go_install_target(package: &str) -> String {
    if package.contains('@') {
        package.to_string()
    } else {
        format!("{package}@latest")
    }
}

pub fn default_providers() -> Vec<Box<dyn Provider>> {
    vec![
        Box::new(CargoBinstallProvider),
        Box::new(BrewProvider),
        Box::new(GoProvider),
        Box::new(UvProvider),
        Box::new(NpmProvider),
        Box::new(PipProvider),
        Box::new(PnpmProvider),
        Box::new(PipxProvider),
        Box::new(BunProvider),
        Box::new(GhExtensionProvider),
        Box::new(CargoInstallProvider),
    ]
}

pub struct CargoBinstallProvider;

impl Provider for CargoBinstallProvider {
    fn id(&self) -> &'static str {
        "cargo-binstall"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_bin_available(&AVAILABLE, || {
            command_exists("cargo")
                && Command::new("cargo")
                    .args(["binstall", "--version"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false)
        })
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("cargo")
            .args(["binstall", "--dry-run", "--no-confirm", package])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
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
        let score =
            1000_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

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
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_bin_available(&AVAILABLE, || command_exists("brew"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("brew")
            .args(["info", "--json=v2", package])
            .stderr(Stdio::null())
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
        let base = match candidate.artifact_kind {
            ArtifactKind::PrebuiltBinary => 1000_i64,
            ArtifactKind::ScriptInstall => 500_i64,
            ArtifactKind::SourceBuild => 100_i64,
            ArtifactKind::Unknown => 0_i64,
        };
        let score = base.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));
        let reason = match candidate.artifact_kind {
            ArtifactKind::PrebuiltBinary => {
                format!("Homebrew bottle with {} dependencies", candidate.dependency_count)
            }
            ArtifactKind::SourceBuild => {
                format!("Homebrew source formula with {} dependencies", candidate.dependency_count)
            }
            _ => format!("Homebrew package with {} dependencies", candidate.dependency_count),
        };

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason,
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

pub struct GoProvider;

impl Provider for GoProvider {
    fn id(&self) -> &'static str {
        "go"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_bin_available(&AVAILABLE, || {
            Command::new("go")
                .arg("version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        })
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        // Only probe full Go module paths containing '/' and a domain segment.
        let Some((host, _)) = package.split_once('/') else {
            return Ok(None);
        };
        if !host.contains('.') {
            return Ok(None);
        }

        let target = go_install_target(package);
        let output = Command::new("go")
            .args(["list", "-m", "-f", "{{.Version}}", &target])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        let version_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let version = if version_str.is_empty() {
            None
        } else {
            Some(version_str)
        };

        Ok(Some(PackageCandidate {
            name: package.to_string(),
            version,
            provider_id: self.id().to_string(),
            artifact_kind: ArtifactKind::SourceBuild,
            dependency_count: 0,
        }))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let target = go_install_target(&candidate.name);
        let score = 350_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: "Go module binary installation via go install".to_string(),
            command_preview: format!("go install {target}"),
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let target = go_install_target(package);
        let mut cmd = Command::new("go");
        cmd.args(["install", &target]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let bin_name = package
            .split('@')
            .next()
            .unwrap_or(package)
            .rsplit('/')
            .next()
            .unwrap_or(package);
        let mut cmd = Command::new("sh");
        cmd.args([
            "-c",
            "GOBIN_DIR=\"$(go env GOBIN)\"; [ -z \"$GOBIN_DIR\" ] && GOBIN_DIR=\"$(go env GOPATH)/bin\"; rm -f \"$GOBIN_DIR/$1\"",
            "--",
            bin_name,
        ]);
        Some(cmd)
    }
}

pub struct UvProvider;

impl Provider for UvProvider {
    fn id(&self) -> &'static str {
        "uv"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_bin_available(&AVAILABLE, || command_exists("uv"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let check = Command::new("uv")
            .args(["tool", "list"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        if !check {
            return Ok(None);
        }

        Ok(None)
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let score =
            520_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: "Managed Python CLI installation via uv tool".to_string(),
            command_preview: format!("uv tool install {}", candidate.name),
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("uv");
        cmd.args(["tool", "upgrade", package]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("uv");
        cmd.args(["tool", "uninstall", package]);
        Some(cmd)
    }
}

pub struct NpmProvider;

impl Provider for NpmProvider {
    fn id(&self) -> &'static str {
        "npm"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_bin_available(&AVAILABLE, || command_exists("npm"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("npm")
            .args(["view", package, "version", "--json"])
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        let version = serde_json::from_slice::<String>(&output.stdout).ok();

        Ok(Some(PackageCandidate {
            name: package.to_string(),
            version,
            provider_id: self.id().to_string(),
            artifact_kind: ArtifactKind::ScriptInstall,
            dependency_count: 0,
        }))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let score =
            500_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: "Global npm CLI package installation".to_string(),
            command_preview: format!("npm install -g {}", candidate.name),
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("npm");
        cmd.args(["update", "-g", package]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("npm");
        cmd.args(["uninstall", "-g", package]);
        Some(cmd)
    }
}

pub struct PipProvider;

impl Provider for PipProvider {
    fn id(&self) -> &'static str {
        "pip"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_bin_available(&AVAILABLE, || command_exists("pip3") || command_exists("pip"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let bin = if command_exists("pip3") {
            "pip3"
        } else {
            "pip"
        };

        let output = Command::new(bin)
            .args([
                "install",
                "--dry-run",
                "--ignore-installed",
                "--quiet",
                "--report",
                "-",
                package,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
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
        let bin = if command_exists("pip3") { "pip3" } else { "pip" };
        let score =
            500_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: format!("Python package installation via {bin}"),
            command_preview: format!("{bin} install --user {}", candidate.name),
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let bin = if command_exists("pip3") { "pip3" } else { "pip" };
        let mut cmd = Command::new(bin);
        cmd.args(["install", "--user", "--upgrade", package]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let bin = if command_exists("pip3") { "pip3" } else { "pip" };
        let mut cmd = Command::new(bin);
        cmd.args(["uninstall", "-y", package]);
        Some(cmd)
    }
}

pub struct PnpmProvider;

impl Provider for PnpmProvider {
    fn id(&self) -> &'static str {
        "pnpm"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_bin_available(&AVAILABLE, || command_exists("pnpm"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("pnpm")
            .args(["info", package, "version", "--json"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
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
        let score =
            490_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: "Global pnpm CLI package installation".to_string(),
            command_preview: format!("pnpm add -g {}", candidate.name),
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("pnpm");
        cmd.args(["update", "-g", package]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("pnpm");
        cmd.args(["remove", "-g", package]);
        Some(cmd)
    }
}

pub struct PipxProvider;

impl Provider for PipxProvider {
    fn id(&self) -> &'static str {
        "pipx"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_bin_available(&AVAILABLE, || command_exists("pipx"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let _ = Command::new("pipx")
            .args(["run", "--no-cache", "--", package, "--version"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output();

        Ok(None)
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let score =
            510_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: "Isolated Python CLI installation via pipx".to_string(),
            command_preview: format!("pipx install {}", candidate.name),
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("pipx");
        cmd.args(["upgrade", package]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("pipx");
        cmd.args(["uninstall", package]);
        Some(cmd)
    }
}

pub struct BunProvider;

impl Provider for BunProvider {
    fn id(&self) -> &'static str {
        "bun"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_bin_available(&AVAILABLE, || command_exists("bun"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("bun")
            .args(["info", package])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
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
        let score =
            505_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: "Global bun CLI package installation".to_string(),
            command_preview: format!("bun add -g {}", candidate.name),
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("bun");
        cmd.args(["update", "-g", package]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("bun");
        cmd.args(["remove", "-g", package]);
        Some(cmd)
    }
}

pub struct GhExtensionProvider;

impl Provider for GhExtensionProvider {
    fn id(&self) -> &'static str {
        "gh-ext"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_bin_available(&AVAILABLE, || command_exists("gh"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let Some((owner, repo)) = package.split_once('/') else {
            return Ok(None);
        };
        if owner.is_empty() || repo.is_empty() || repo.contains('/') {
            return Ok(None);
        }

        let output = Command::new("gh")
            .args(["api", &format!("repos/{owner}/{repo}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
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
        let score =
            480_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: "GitHub CLI extension installation via gh".to_string(),
            command_preview: format!("gh extension install {}", candidate.name),
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let ext_name = package.rsplit('/').next().unwrap_or(package);
        let mut cmd = Command::new("gh");
        cmd.args(["extension", "upgrade", ext_name]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let ext_name = package.rsplit('/').next().unwrap_or(package);
        let mut cmd = Command::new("gh");
        cmd.args(["extension", "remove", ext_name]);
        Some(cmd)
    }
}

pub struct CargoInstallProvider;

impl Provider for CargoInstallProvider {
    fn id(&self) -> &'static str {
        "cargo-install"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_bin_available(&AVAILABLE, || command_exists("cargo"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("cargo")
            .args(["search", "--limit", "1", package])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let prefix = format!("{package} = \"");
        let matched = stdout.lines().any(|line| line.trim_start().starts_with(&prefix));
        if !matched {
            return Ok(None);
        }

        Ok(Some(PackageCandidate {
            name: package.to_string(),
            version: None,
            provider_id: self.id().to_string(),
            artifact_kind: ArtifactKind::SourceBuild,
            dependency_count: 0,
        }))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let score =
            100_i64.saturating_sub((candidate.dependency_count as i64).saturating_mul(10));

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score,
            reason: "Compile from crates.io source via cargo install".to_string(),
            command_preview: format!("cargo install {}", candidate.name),
        })
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("cargo");
        cmd.args(["install", "--locked", package]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new("cargo");
        cmd.args(["uninstall", package]);
        Some(cmd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_go_install_target_properly() {
        assert_eq!(
            go_install_target("github.com/junegunn/fzf"),
            "github.com/junegunn/fzf@latest"
        );
        assert_eq!(
            go_install_target("github.com/junegunn/fzf@v0.56.0"),
            "github.com/junegunn/fzf@v0.56.0"
        );
    }

    #[test]
    fn registers_expected_providers() {
        let ids: Vec<&'static str> = default_providers().into_iter().map(|p| p.id()).collect();
        assert!(ids.contains(&"go"));
        assert!(ids.contains(&"bun"));
        assert!(ids.contains(&"gh-ext"));
        assert!(ids.contains(&"cargo-install"));
    }
}
