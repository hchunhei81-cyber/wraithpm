use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use wraithpm_core::{ArtifactKind, Error, InstallPlan, PackageCandidate, Provider, Result};

/// Splits `pkg@version` into `(name, Some(version))`, handling scoped npm names like `@scope/pkg@1.2.3`.
pub fn split_package_version(raw: &str) -> (&str, Option<&str>) {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('@') {
        if let Some(slash_idx) = rest.find('/') {
            let after_slash = &rest[slash_idx + 1..];
            if let Some(at_rel) = after_slash.rfind('@') {
                let split_at = 1 + slash_idx + 1 + at_rel;
                let name = &trimmed[..split_at];
                let ver = &trimmed[split_at + 1..];
                if !name.is_empty() && !ver.is_empty() {
                    return (name, Some(ver));
                }
            }
        }
        return (trimmed, None);
    }
    if let Some((name, ver)) = trimmed.rsplit_once('@') {
        if !name.is_empty() && !ver.is_empty() {
            return (name, Some(ver));
        }
    }
    (trimmed, None)
}

/// Resolves common cross-ecosystem package aliases, checking user-configured aliases first.
pub fn resolve_package_alias<'a>(
    provider_id: &str,
    package: &'a str,
    user_aliases: &'a HashMap<String, HashMap<String, String>>,
) -> &'a str {
    if let Some(custom) = user_aliases
        .get(package)
        .and_then(|by_provider| by_provider.get(provider_id))
    {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            return trimmed;
        }
    }

    match (package, provider_id) {
        (
            "rg",
            "brew" | "cargo-binstall" | "cargo-install" | "apt" | "dnf" | "pacman" | "nix"
            | "winget" | "scoop" | "choco" | "mise",
        ) => "ripgrep",
        ("fd", "cargo-binstall" | "cargo-install" | "apt") => "fd-find",
        ("delta", "brew" | "cargo-binstall" | "cargo-install") => "git-delta",
        ("nvim", "brew" | "apt" | "dnf" | "pacman" | "nix" | "scoop" | "choco" | "mise") => {
            "neovim"
        }
        ("python", "apt" | "dnf") => "python3",
        _ => package,
    }
}

fn command_exists(bin: &str) -> bool {
    Command::new(bin)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn cached_available(lock: &OnceLock<bool>, check: impl FnOnce() -> bool) -> bool {
    *lock.get_or_init(check)
}

fn score_plan(base: i64, dependency_count: usize) -> i64 {
    let penalty = (dependency_count as i64).saturating_mul(10);
    base.saturating_sub(penalty).max(0)
}

fn candidate_for(
    provider_id: &str,
    name: &str,
    version: Option<String>,
    artifact_kind: ArtifactKind,
    dependency_count: usize,
) -> PackageCandidate {
    PackageCandidate {
        name: name.to_string(),
        version,
        provider_id: provider_id.to_string(),
        artifact_kind,
        dependency_count,
    }
}

fn go_install_target(package: &str) -> String {
    if package.contains('@') {
        package.to_string()
    } else {
        format!("{package}@latest")
    }
}

fn go_env_value(key: &str) -> Option<String> {
    let out = Command::new("go")
        .args(["env", key])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!val.is_empty()).then_some(val)
}

fn pip_bin() -> &'static str {
    static BIN: OnceLock<&'static str> = OnceLock::new();
    BIN.get_or_init(|| {
        if command_exists("pip3") {
            "pip3"
        } else {
            "pip"
        }
    })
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
        Box::new(WingetProvider),
        Box::new(NixProvider),
        Box::new(CondaProvider),
        Box::new(FlatpakProvider),
        Box::new(SnapProvider),
        Box::new(GemProvider),
        Box::new(LuaRocksProvider),
        Box::new(AptProvider),
        Box::new(DnfProvider),
        Box::new(PacmanProvider),
        Box::new(ScoopProvider),
        Box::new(ChocoProvider),
        Box::new(MiseProvider),
    ]
}

pub struct CargoBinstallProvider;

impl Provider for CargoBinstallProvider {
    fn id(&self) -> &'static str {
        "cargo-binstall"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || {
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

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(1000, candidate.dependency_count),
            reason: "Prebuilt Rust binary via cargo-binstall without local compilation".to_string(),
            command_preview: format!(
                "cargo binstall --no-confirm --disable-strategies compile {}",
                candidate.name
            ),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("cargo");
        c.args([
            "binstall",
            "--no-confirm",
            "--disable-strategies",
            "compile",
            package,
        ]);
        Some(c)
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
        cached_available(&AVAILABLE, || command_exists("brew"))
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
            .map(str::to_string);

        let has_bottle = formula
            .and_then(|f| f["bottle"]["stable"]["files"].as_object())
            .map(|obj| !obj.is_empty())
            .unwrap_or(false);

        let dependency_count = formula
            .and_then(|f| f["dependencies"].as_array())
            .map(|deps| deps.len())
            .unwrap_or(0);

        let artifact_kind = if has_bottle {
            ArtifactKind::PrebuiltBinary
        } else {
            ArtifactKind::SourceBuild
        };

        Ok(Some(candidate_for(
            self.id(),
            package,
            version,
            artifact_kind,
            dependency_count,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let base = match candidate.artifact_kind {
            ArtifactKind::PrebuiltBinary => 1000,
            ArtifactKind::ScriptInstall => 500,
            ArtifactKind::SourceBuild => 100,
            ArtifactKind::Unknown => 0,
        };
        let reason = match candidate.artifact_kind {
            ArtifactKind::PrebuiltBinary => {
                format!(
                    "Homebrew bottle with {} dependencies",
                    candidate.dependency_count
                )
            }
            ArtifactKind::SourceBuild => {
                format!(
                    "Homebrew source formula with {} dependencies",
                    candidate.dependency_count
                )
            }
            _ => format!(
                "Homebrew package with {} dependencies",
                candidate.dependency_count
            ),
        };

        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(base, candidate.dependency_count),
            reason,
            command_preview: format!("brew install {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("brew");
        c.args(["install", package]);
        Some(c)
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
        cached_available(&AVAILABLE, || {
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
        let version = (!version_str.is_empty()).then_some(version_str);

        Ok(Some(candidate_for(
            self.id(),
            package,
            version,
            ArtifactKind::SourceBuild,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let target = go_install_target(&candidate.name);
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(350, candidate.dependency_count),
            reason: "Go module binary installation via go install".to_string(),
            command_preview: format!("go install {target}"),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let target = go_install_target(package);
        let mut c = Command::new("go");
        c.args(["install", &target]);
        Some(c)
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
        if bin_name.is_empty() {
            return None;
        }

        let bin_dir = go_env_value("GOBIN")
            .map(PathBuf::from)
            .or_else(|| go_env_value("GOPATH").map(|gopath| PathBuf::from(gopath).join("bin")))?;

        let mut cmd = Command::new("rm");
        cmd.arg("-f").arg(bin_dir.join(bin_name));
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
        cached_available(&AVAILABLE, || command_exists("uv"))
    }

    fn probe(&self, _package: &str) -> Result<Option<PackageCandidate>> {
        // Registry probing for uv tools isn't wired up yet; return Ok(None) cleanly.
        Ok(None)
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(520, candidate.dependency_count),
            reason: "Managed Python CLI installation via uv tool".to_string(),
            command_preview: format!("uv tool install {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let spec = match split_package_version(package) {
            (name, Some(ver)) => format!("{name}=={ver}"),
            (name, None) => name.to_string(),
        };
        let mut c = Command::new("uv");
        c.args(["tool", "install", &spec]);
        Some(c)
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
        cached_available(&AVAILABLE, || command_exists("npm"))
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

        Ok(Some(candidate_for(
            self.id(),
            package,
            version,
            ArtifactKind::ScriptInstall,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(500, candidate.dependency_count),
            reason: "Global npm CLI package installation".to_string(),
            command_preview: format!("npm install -g {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("npm");
        c.args(["install", "-g", package]);
        Some(c)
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
        cached_available(&AVAILABLE, || {
            command_exists("pip3") || command_exists("pip")
        })
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new(pip_bin())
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

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::ScriptInstall,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let bin = pip_bin();
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(500, candidate.dependency_count),
            reason: format!("Python package installation via {bin}"),
            command_preview: format!("{bin} install --user {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let spec = match split_package_version(package) {
            (name, Some(ver)) => format!("{name}=={ver}"),
            (name, None) => name.to_string(),
        };
        let mut c = Command::new(pip_bin());
        c.args(["install", "--user", &spec]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new(pip_bin());
        cmd.args(["install", "--user", "--upgrade", package]);
        Some(cmd)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut cmd = Command::new(pip_bin());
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
        cached_available(&AVAILABLE, || command_exists("pnpm"))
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

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::ScriptInstall,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(490, candidate.dependency_count),
            reason: "Global pnpm CLI package installation".to_string(),
            command_preview: format!("pnpm add -g {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("pnpm");
        c.args(["add", "-g", package]);
        Some(c)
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
        cached_available(&AVAILABLE, || command_exists("pipx"))
    }

    fn probe(&self, _package: &str) -> Result<Option<PackageCandidate>> {
        // Avoid executing untrusted entrypoints via `pipx run` during discovery.
        Ok(None)
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(510, candidate.dependency_count),
            reason: "Isolated Python CLI installation via pipx".to_string(),
            command_preview: format!("pipx install {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let spec = match split_package_version(package) {
            (name, Some(ver)) => format!("{name}=={ver}"),
            (name, None) => name.to_string(),
        };
        let mut c = Command::new("pipx");
        c.args(["install", &spec]);
        Some(c)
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
        cached_available(&AVAILABLE, || command_exists("bun"))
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

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::ScriptInstall,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(505, candidate.dependency_count),
            reason: "Global bun CLI package installation".to_string(),
            command_preview: format!("bun add -g {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("bun");
        c.args(["add", "-g", package]);
        Some(c)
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
        cached_available(&AVAILABLE, || command_exists("gh"))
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

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::ScriptInstall,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(480, candidate.dependency_count),
            reason: "GitHub CLI extension installation via gh".to_string(),
            command_preview: format!("gh extension install {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("gh");
        c.args(["extension", "install", package]);
        Some(c)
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
        cached_available(&AVAILABLE, || command_exists("cargo"))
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
        let matched = stdout.lines().any(|line| {
            line.split_once('=')
                .map(|(crate_name, _)| crate_name.trim() == package)
                .unwrap_or(false)
        });
        if !matched {
            return Ok(None);
        }

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::SourceBuild,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(100, candidate.dependency_count),
            reason: "Compile from crates.io source via cargo install".to_string(),
            command_preview: format!("cargo install {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("cargo");
        match split_package_version(package) {
            (name, Some(ver)) => {
                c.args(["install", name, "--version", ver]);
            }
            (name, None) => {
                c.args(["install", name]);
            }
        }
        Some(c)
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

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderProbeFailure {
    pub provider_id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProbeReport {
    pub candidates: Vec<PackageCandidate>,
    pub failures: Vec<ProviderProbeFailure>,
}

/// Probes providers concurrently with per-provider timeout and error isolation.
pub fn probe_providers_concurrent(
    providers: &[Box<dyn Provider>],
    package: &str,
    timeout: Duration,
) -> ProbeReport {
    probe_providers_concurrent_with_resolver(providers, package, timeout, |_, pkg| pkg.to_string())
}

/// Probes providers concurrently, resolving per-provider package aliases before probing.
pub fn probe_providers_concurrent_with_resolver<F>(
    providers: &[Box<dyn Provider>],
    package: &str,
    timeout: Duration,
    resolver: F,
) -> ProbeReport
where
    F: Fn(&str, &str) -> String + Send + Sync,
{
    let mut report = ProbeReport::default();
    let pkg = package.trim();
    if pkg.is_empty() || providers.is_empty() {
        return report;
    }

    let available: Vec<&dyn Provider> = providers
        .iter()
        .map(|p| p.as_ref())
        .filter(|p| p.is_available())
        .collect();

    if available.is_empty() {
        return report;
    }

    let deadline = Instant::now() + timeout;
    let (tx, rx) = mpsc::channel();
    thread::scope(|scope| {
        for provider in available {
            let tx = tx.clone();
            let pid = provider.id();
            let resolved_pkg = resolver(pid, pkg);
            scope.spawn(move || {
                let res = provider.probe(&resolved_pkg);
                let _ = tx.send((pid, res));
            });
        }
        drop(tx);

        let mut pending: std::collections::HashSet<&'static str> = providers
            .iter()
            .filter(|p| p.is_available())
            .map(|p| p.id())
            .collect();

        while !pending.is_empty() {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match rx.recv_timeout(remaining) {
                Ok((pid, Ok(Some(cand)))) => {
                    pending.remove(pid);
                    report.candidates.push(cand);
                }
                Ok((pid, Ok(None))) => {
                    pending.remove(pid);
                }
                Ok((pid, Err(err))) => {
                    pending.remove(pid);
                    report.failures.push(ProviderProbeFailure {
                        provider_id: pid.to_string(),
                        reason: err.to_string(),
                    });
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    for pid in pending.drain() {
                        report.failures.push(ProviderProbeFailure {
                            provider_id: pid.to_string(),
                            reason: format!("probe timed out after {:?}", timeout),
                        });
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    pending.clear();
                }
            }
        }
    });

    report
}

pub struct WingetProvider;

impl Provider for WingetProvider {
    fn id(&self) -> &'static str {
        "winget"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || {
            cfg!(target_os = "windows") && command_exists("winget")
        })
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("winget")
            .args([
                "show",
                "--id",
                package,
                "--exact",
                "--accept-source-agreements",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(860, candidate.dependency_count),
            reason: "Windows package via winget".to_string(),
            command_preview: format!("winget install --id {} --exact", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("winget");
        c.args(["install", "--id", package, "--exact"]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("winget");
        c.args(["upgrade", "--id", package, "--exact"]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("winget");
        c.args(["uninstall", "--id", package, "--exact"]);
        Some(c)
    }
}

pub struct NixProvider;

impl Provider for NixProvider {
    fn id(&self) -> &'static str {
        "nix"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || command_exists("nix"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let target = if package.contains('#') {
            package.to_string()
        } else {
            format!("nixpkgs#{package}")
        };

        let output = Command::new("nix")
            .args(["eval", "--raw", &format!("{target}.pname")])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        let version = Command::new("nix")
            .args(["eval", "--raw", &format!("{target}.version")])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty());

        Ok(Some(candidate_for(
            self.id(),
            package,
            version,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let install_ref = if candidate.name.contains('#') {
            candidate.name.clone()
        } else {
            format!("nixpkgs#{}", candidate.name)
        };
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(840, candidate.dependency_count),
            reason: "Reproducible package via Nix".to_string(),
            command_preview: format!("nix profile install {install_ref}"),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let install_ref = if package.contains('#') || package.contains('/') {
            package.to_string()
        } else {
            format!("nixpkgs#{package}")
        };
        let mut c = Command::new("nix");
        c.args(["profile", "install", &install_ref]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("nix");
        c.args(["profile", "upgrade", package]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("nix");
        c.args(["profile", "remove", package]);
        Some(c)
    }
}

pub struct CondaProvider;

impl CondaProvider {
    fn conda_bin(&self) -> Option<&'static str> {
        static BIN: OnceLock<Option<&'static str>> = OnceLock::new();
        *BIN.get_or_init(|| {
            if command_exists("micromamba") {
                Some("micromamba")
            } else if command_exists("mamba") {
                Some("mamba")
            } else if command_exists("conda") {
                Some("conda")
            } else {
                None
            }
        })
    }
}

impl Provider for CondaProvider {
    fn id(&self) -> &'static str {
        "conda"
    }

    fn is_available(&self) -> bool {
        self.conda_bin().is_some()
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        let Some(bin) = self.conda_bin() else {
            return Ok(None);
        };
        if package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new(bin)
            .args([
                "search",
                "--override-channels",
                "-c",
                "conda-forge",
                package,
                "--json",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        let parsed: serde_json::Value =
            serde_json::from_slice(&output.stdout).unwrap_or(serde_json::Value::Null);
        let found = parsed
            .as_object()
            .is_some_and(|obj| obj.keys().any(|k| k == package));
        if !found {
            return Ok(None);
        }

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        let bin = self.conda_bin().unwrap_or("conda");
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(760, candidate.dependency_count),
            reason: format!("Environment package via {bin}"),
            command_preview: format!("{bin} install -c conda-forge {} -y", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let bin = self.conda_bin().unwrap_or("conda");
        let mut c = Command::new(bin);
        c.args(["install", "-c", "conda-forge", package, "-y"]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let bin = self.conda_bin().unwrap_or("conda");
        let mut c = Command::new(bin);
        c.args(["update", "-c", "conda-forge", package, "-y"]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let bin = self.conda_bin().unwrap_or("conda");
        let mut c = Command::new(bin);
        c.args(["remove", package, "-y"]);
        Some(c)
    }
}

pub struct FlatpakProvider;

impl Provider for FlatpakProvider {
    fn id(&self) -> &'static str {
        "flatpak"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || {
            cfg!(target_os = "linux") && command_exists("flatpak")
        })
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("flatpak")
            .args(["search", "--columns=application", package])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        let needle = package.to_ascii_lowercase();
        let found = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .any(|app_id| app_id.to_ascii_lowercase().contains(&needle));
        if !found {
            return Ok(None);
        }

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(720, candidate.dependency_count),
            reason: "Sandboxed Linux application via Flatpak".to_string(),
            command_preview: format!("flatpak install -y {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("flatpak");
        c.args(["install", "-y", package]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("flatpak");
        c.args(["update", "-y", package]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("flatpak");
        c.args(["uninstall", "-y", package]);
        Some(c)
    }
}

pub struct SnapProvider;

impl Provider for SnapProvider {
    fn id(&self) -> &'static str {
        "snap"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || {
            cfg!(target_os = "linux") && command_exists("snap")
        })
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("snap")
            .args(["find", package])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        let found = String::from_utf8_lossy(&output.stdout)
            .lines()
            .skip(1)
            .filter_map(|line| line.split_whitespace().next())
            .any(|name| name == package);
        if !found {
            return Ok(None);
        }

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(700, candidate.dependency_count),
            reason: "Containerized Linux package via Snap".to_string(),
            command_preview: format!("sudo snap install {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["snap", "install", package]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["snap", "refresh", package]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["snap", "remove", package]);
        Some(c)
    }
}

pub struct GemProvider;

impl Provider for GemProvider {
    fn id(&self) -> &'static str {
        "gem"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || command_exists("gem"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("gem")
            .args(["search", "--remote", &format!("^{package}$")])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        let found = String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line.starts_with(package));
        if !found {
            return Ok(None);
        }

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::ScriptInstall,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(520, candidate.dependency_count),
            reason: "Ruby gem package via RubyGems".to_string(),
            command_preview: format!("gem install {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("gem");
        match split_package_version(package) {
            (name, Some(ver)) => {
                c.args(["install", name, "-v", ver]);
            }
            (name, None) => {
                c.args(["install", name]);
            }
        }
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("gem");
        c.args(["update", package]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("gem");
        c.args(["uninstall", "-x", package]);
        Some(c)
    }
}

pub struct LuaRocksProvider;

impl Provider for LuaRocksProvider {
    fn id(&self) -> &'static str {
        "luarocks"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || command_exists("luarocks"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }

        let output = Command::new("luarocks")
            .args(["search", "--porcelain", package])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;

        if !output.status.success() {
            return Ok(None);
        }

        let found = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .any(|name| name == package);
        if !found {
            return Ok(None);
        }

        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::SourceBuild,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(480, candidate.dependency_count),
            reason: "Lua module via LuaRocks".to_string(),
            command_preview: format!("luarocks install {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("luarocks");
        c.args(["install", package]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("luarocks");
        c.args(["install", package]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("luarocks");
        c.args(["remove", package]);
        Some(c)
    }
}

pub struct AptProvider;

impl Provider for AptProvider {
    fn id(&self) -> &'static str {
        "apt"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || {
            cfg!(target_os = "linux") && command_exists("apt-cache")
        })
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }
        let (name, _) = split_package_version(package);
        let output = Command::new("apt-cache")
            .args(["show", name])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;
        if !output.status.success() {
            return Ok(None);
        }
        let version = String::from_utf8_lossy(&output.stdout)
            .lines()
            .find_map(|l| l.strip_prefix("Version:").map(|v| v.trim().to_string()));
        Ok(Some(candidate_for(
            self.id(),
            package,
            version,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(740, candidate.dependency_count),
            reason: "System package via APT".to_string(),
            command_preview: format!("sudo apt-get install -y {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["apt-get", "install", "-y", package]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["apt-get", "install", "--only-upgrade", "-y", package]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["apt-get", "remove", "-y", package]);
        Some(c)
    }
}

pub struct DnfProvider;

impl Provider for DnfProvider {
    fn id(&self) -> &'static str {
        "dnf"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || {
            cfg!(target_os = "linux") && command_exists("dnf")
        })
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }
        let (name, _) = split_package_version(package);
        let output = Command::new("dnf")
            .args(["info", name])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;
        if !output.status.success() {
            return Ok(None);
        }
        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(740, candidate.dependency_count),
            reason: "System package via DNF".to_string(),
            command_preview: format!("sudo dnf install -y {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["dnf", "install", "-y", package]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["dnf", "upgrade", "-y", package]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["dnf", "remove", "-y", package]);
        Some(c)
    }
}

pub struct PacmanProvider;

impl Provider for PacmanProvider {
    fn id(&self) -> &'static str {
        "pacman"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || {
            cfg!(target_os = "linux") && command_exists("pacman")
        })
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }
        let (name, _) = split_package_version(package);
        let output = Command::new("pacman")
            .args(["-Si", name])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;
        if !output.status.success() {
            return Ok(None);
        }
        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(750, candidate.dependency_count),
            reason: "System package via Pacman".to_string(),
            command_preview: format!("sudo pacman -S --noconfirm {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["pacman", "-S", "--noconfirm", package]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["pacman", "-S", "--noconfirm", package]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("sudo");
        c.args(["pacman", "-R", "--noconfirm", package]);
        Some(c)
    }
}

pub struct ScoopProvider;

impl Provider for ScoopProvider {
    fn id(&self) -> &'static str {
        "scoop"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || {
            cfg!(target_os = "windows") && command_exists("scoop")
        })
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }
        let (name, _) = split_package_version(package);
        let output = Command::new("scoop")
            .args(["info", name])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;
        if !output.status.success() {
            return Ok(None);
        }
        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(880, candidate.dependency_count),
            reason: "Windows package via Scoop".to_string(),
            command_preview: format!("scoop install {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("scoop");
        c.args(["install", package]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("scoop");
        c.args(["update", package]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("scoop");
        c.args(["uninstall", package]);
        Some(c)
    }
}

pub struct ChocoProvider;

impl Provider for ChocoProvider {
    fn id(&self) -> &'static str {
        "choco"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || {
            cfg!(target_os = "windows") && command_exists("choco")
        })
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }
        let (name, _) = split_package_version(package);
        let output = Command::new("choco")
            .args(["search", "--exact", "--limit-output", name])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;
        if !output.status.success() {
            return Ok(None);
        }
        let found = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|l| l.split('|').next())
            .any(|n| n.eq_ignore_ascii_case(name));
        if !found {
            return Ok(None);
        }
        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(850, candidate.dependency_count),
            reason: "Windows package via Chocolatey".to_string(),
            command_preview: format!("choco install {} -y", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("choco");
        c.args(["install", package, "-y"]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("choco");
        c.args(["upgrade", package, "-y"]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("choco");
        c.args(["uninstall", package, "-y"]);
        Some(c)
    }
}

pub struct MiseProvider;

impl Provider for MiseProvider {
    fn id(&self) -> &'static str {
        "mise"
    }

    fn is_available(&self) -> bool {
        static AVAILABLE: OnceLock<bool> = OnceLock::new();
        cached_available(&AVAILABLE, || command_exists("mise"))
    }

    fn probe(&self, package: &str) -> Result<Option<PackageCandidate>> {
        if !self.is_available() || package.trim().is_empty() {
            return Ok(None);
        }
        let (name, _) = split_package_version(package);
        let output = Command::new("mise")
            .args(["registry", name])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .map_err(|e| Error::CommandFailed(e.to_string()))?;
        if !output.status.success() {
            return Ok(None);
        }
        Ok(Some(candidate_for(
            self.id(),
            package,
            None,
            ArtifactKind::PrebuiltBinary,
            0,
        )))
    }

    fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
        Ok(InstallPlan {
            candidate: candidate.clone(),
            score: score_plan(890, candidate.dependency_count),
            reason: "Polyglot tool via mise".to_string(),
            command_preview: format!("mise use -g {}", candidate.name),
        })
    }

    fn install_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("mise");
        c.args(["use", "-g", package]);
        Some(c)
    }

    fn update_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("mise");
        c.args(["upgrade", package]);
        Some(c)
    }

    fn uninstall_command(&self, package: &str) -> Option<Command> {
        let mut c = Command::new("mise");
        c.args(["uninstall", package]);
        Some(c)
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

    #[test]
    fn score_plan_clamps_underflow() {
        assert_eq!(score_plan(100, 50), 0);
        assert_eq!(score_plan(500, 3), 470);
    }

    struct SlowProvider;
    impl Provider for SlowProvider {
        fn id(&self) -> &'static str {
            "slow-mock"
        }
        fn is_available(&self) -> bool {
            true
        }
        fn probe(&self, _package: &str) -> Result<Option<PackageCandidate>> {
            std::thread::sleep(std::time::Duration::from_millis(120));
            Ok(Some(candidate_for(
                self.id(),
                "demo",
                None,
                ArtifactKind::PrebuiltBinary,
                0,
            )))
        }
        fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
            Ok(InstallPlan {
                candidate: candidate.clone(),
                score: 100,
                reason: "slow".to_string(),
                command_preview: "slow".to_string(),
            })
        }
    }

    struct ErrProvider;
    impl Provider for ErrProvider {
        fn id(&self) -> &'static str {
            "err-mock"
        }
        fn is_available(&self) -> bool {
            true
        }
        fn probe(&self, _package: &str) -> Result<Option<PackageCandidate>> {
            Err(Error::CommandFailed("boom".to_string()))
        }
        fn plan(&self, candidate: &PackageCandidate) -> Result<InstallPlan> {
            Ok(InstallPlan {
                candidate: candidate.clone(),
                score: 100,
                reason: "err".to_string(),
                command_preview: "err".to_string(),
            })
        }
    }

    #[test]
    fn concurrent_probe_isolates_errors_and_timeouts() {
        let providers: Vec<Box<dyn Provider>> = vec![Box::new(SlowProvider), Box::new(ErrProvider)];
        let report =
            probe_providers_concurrent(&providers, "demo", std::time::Duration::from_millis(25));
        assert!(report.candidates.is_empty());
        assert_eq!(report.failures.len(), 2);
    }
    #[test]
    fn registers_new_ecosystem_providers_and_plans() {
        let providers = default_providers();
        let ids: Vec<&str> = providers.iter().map(|p| p.id()).collect();
        for expected in [
            "winget", "nix", "conda", "flatpak", "snap", "gem", "luarocks",
        ] {
            assert!(ids.contains(&expected), "missing provider {expected}");
        }

        let nix_cand = candidate_for(
            "nix",
            "ripgrep",
            Some("14.1.0".to_string()),
            ArtifactKind::PrebuiltBinary,
            0,
        );
        let nix_plan = NixProvider.plan(&nix_cand).expect("nix plan");
        assert!(nix_plan.command_preview.contains("nixpkgs#ripgrep"));

        let gem_cand = candidate_for("gem", "rake", None, ArtifactKind::ScriptInstall, 0);
        let gem_plan = GemProvider.plan(&gem_cand).expect("gem plan");
        assert_eq!(gem_plan.command_preview, "gem install rake");

        for expected in ["apt", "dnf", "pacman", "scoop", "choco", "mise"] {
            assert!(ids.contains(&expected), "missing provider {expected}");
        }
        assert_eq!(providers.len(), 24);
    }

    #[test]
    fn all_providers_implement_install_update_and_uninstall_commands() {
        for provider in default_providers() {
            assert!(
                provider.install_command("ripgrep").is_some(),
                "{} missing install_command",
                provider.id()
            );
            assert!(
                provider.update_command("ripgrep").is_some(),
                "{} missing update_command",
                provider.id()
            );
            assert!(
                provider.uninstall_command("ripgrep").is_some(),
                "{} missing uninstall_command",
                provider.id()
            );
        }
    }

    #[test]
    fn splits_package_versions_including_scoped_npm() {
        assert_eq!(split_package_version("ripgrep"), ("ripgrep", None));
        assert_eq!(
            split_package_version("ripgrep@14.1.0"),
            ("ripgrep", Some("14.1.0"))
        );
        assert_eq!(split_package_version("@scope/pkg"), ("@scope/pkg", None));
        assert_eq!(
            split_package_version("@scope/pkg@2.0.0"),
            ("@scope/pkg", Some("2.0.0"))
        );
    }

    #[test]
    fn resolves_builtin_and_user_package_aliases() {
        let mut user = HashMap::new();
        let mut custom = HashMap::new();
        custom.insert("brew".to_string(), "my-custom-rg".to_string());
        user.insert("rg".to_string(), custom);

        assert_eq!(resolve_package_alias("brew", "rg", &user), "my-custom-rg");
        assert_eq!(
            resolve_package_alias("cargo-binstall", "rg", &user),
            "ripgrep"
        );
        assert_eq!(resolve_package_alias("apt", "fd", &user), "fd-find");
        assert_eq!(resolve_package_alias("brew", "bat", &user), "bat");
    }
}
