use std::process::{Command, Stdio};
use std::sync::OnceLock;

use wraithpm_core::{ArtifactKind, InstallPlan, PackageCandidate, Provider, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PythonBackend {
    Uv,
    Pip3,
    Pip,
}

static HAS_CARGO: OnceLock<bool> = OnceLock::new();
static HAS_CARGO_BINSTALL: OnceLock<bool> = OnceLock::new();
static HAS_BREW: OnceLock<bool> = OnceLock::new();
static HAS_NPM: OnceLock<bool> = OnceLock::new();
static PYTHON_BACKEND: OnceLock<Option<PythonBackend>> = OnceLock::new();

/// Cheap availability check using `<bin> --version` with output discarded.
fn probe_bin(bin: &str) -> bool {
    Command::new(bin)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn has_cargo() -> bool {
    *HAS_CARGO.get_or_init(|| probe_bin("cargo"))
}

fn has_cargo_binstall() -> bool {
    *HAS_CARGO_BINSTALL.get_or_init(|| probe_bin("cargo-binstall"))
}

fn has_brew() -> bool {
    *HAS_BREW.get_or_init(|| probe_bin("brew"))
}

fn has_npm() -> bool {
    *HAS_NPM.get_or_init(|| probe_bin("npm"))
}

fn python_backend() -> Option<PythonBackend> {
    *PYTHON_BACKEND.get_or_init(|| {
        if probe_bin("uv") {
            Some(PythonBackend::Uv)
        } else if probe_bin("pip3") {
            Some(PythonBackend::Pip3)
        } else if probe_bin("pip") {
            Some(PythonBackend::Pip)
        } else {
            None
        }
    })
}

/// Runs a command with piped stdout and returns UTF-8 output if it succeeds.
fn capture_stdout(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Runs a command with stdio suppressed and returns whether it exited successfully.
fn command_succeeds(bin: &str, args: &[&str]) -> bool {
    Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// cargo-binstall: prefers prebuilt binaries
// ---------------------------------------------------------------------------

pub struct CargoBinstallProvider;

impl Provider for CargoBinstallProvider {
    fn id(&self) -> &'static str {
        "cargo-binstall"
    }

    fn is_available(&self) -> bool {
        has_cargo() && has_cargo_binstall()
    }

    fn probe(&self, name: &str) -> Option<PackageCandidate> {
        // Verify crate existence via `cargo search` using the locally installed CLI.
        let stdout = capture_stdout("cargo", &["search", name, "--limit", "1"])?;
        // Matches lines formatted like: `ripgrep = "14.1.0"    # ripgrep recursively ...`
        let prefix = format!("{name} ");
        let line = stdout.lines().find(|l| l.starts_with(&prefix))?;
        let (_, rhs) = line.split_once('=')?;
        let version = rhs.split('#').next()?.trim().trim_matches('"').to_string();
        if version.is_empty() {
            return None;
        }

        Some(PackageCandidate {
            name: name.to_string(),
            version: Some(version),
            provider_id: self.id().to_string(),
            // MVP assumes a prebuilt binary is available; GitHub Releases check is a later step.
            artifact: ArtifactKind::PrebuiltBinary,
            dependency_count: 0,
        })
    }

    fn plan(&self, candidate: &PackageCandidate) -> Option<InstallPlan> {
        let mut argv = vec![
            "cargo".to_string(),
            "binstall".to_string(),
            "--no-confirm".to_string(),
            "--disable-strategies".to_string(),
            "compile".to_string(), // Restrict to prebuilt strategies only.
            candidate.name.clone(),
        ];
        if let Some(v) = &candidate.version {
            argv.push(format!("--version={v}"));
        }
        Some(InstallPlan {
            provider_id: self.id().to_string(),
            reason: "prebuilt binary via cargo-binstall, no source compile".into(),
            candidate: candidate.clone(),
            command: argv,
        })
    }
}

// ---------------------------------------------------------------------------
// brew: bottles are treated as prebuilt binaries
// ---------------------------------------------------------------------------

pub struct BrewProvider;

impl Provider for BrewProvider {
    fn id(&self) -> &'static str {
        "brew"
    }

    fn is_available(&self) -> bool {
        has_brew()
    }

    fn probe(&self, name: &str) -> Option<PackageCandidate> {
        let stdout = capture_stdout("brew", &["info", "--json=v2", name])?;
        let json: serde_json::Value = serde_json::from_str(&stdout).ok()?;
        let formula = json.get("formulae")?.as_array()?.first()?;
        let version = formula
            .get("versions")?
            .get("stable")?
            .as_str()
            .map(str::to_owned);

        // Presence of bottle files indicates a prebuilt artifact; otherwise treat as source build.
        let has_bottle = formula
            .get("bottle")
            .and_then(|b| b.get("stable"))
            .and_then(|s| s.get("files"))
            .and_then(|f| f.as_object())
            .map(|obj| !obj.is_empty())
            .unwrap_or(false);

        let dependency_count = formula
            .get("dependencies")
            .and_then(|d| d.as_array())
            .map(|a| u32::try_from(a.len()).unwrap_or(u32::MAX))
            .unwrap_or(0);

        Some(PackageCandidate {
            name: name.to_string(),
            version,
            provider_id: self.id().to_string(),
            artifact: if has_bottle {
                ArtifactKind::PrebuiltBinary
            } else {
                ArtifactKind::SourceBuild
            },
            dependency_count,
        })
    }

    fn plan(&self, candidate: &PackageCandidate) -> Option<InstallPlan> {
        Some(InstallPlan {
            provider_id: self.id().to_string(),
            reason: "Homebrew formula (bottle = prebuilt)".into(),
            candidate: candidate.clone(),
            command: vec!["brew".into(), "install".into(), candidate.name.clone()],
        })
    }
}

// ---------------------------------------------------------------------------
// npm: global CLI tool installation
// ---------------------------------------------------------------------------

pub struct NpmProvider;

impl Provider for NpmProvider {
    fn id(&self) -> &'static str {
        "npm"
    }

    fn is_available(&self) -> bool {
        has_npm()
    }

    fn probe(&self, name: &str) -> Option<PackageCandidate> {
        let stdout = capture_stdout("npm", &["view", name, "version", "--json"])?;
        let version: String = serde_json::from_str(stdout.trim()).ok()?;
        if version.is_empty() {
            return None;
        }

        Some(PackageCandidate {
            name: name.to_string(),
            version: Some(version),
            provider_id: self.id().to_string(),
            // npm packages run on JS rather than shipping native binaries, so classify as script install.
            artifact: ArtifactKind::ScriptInstall,
            dependency_count: 0,
        })
    }

    fn plan(&self, candidate: &PackageCandidate) -> Option<InstallPlan> {
        Some(InstallPlan {
            provider_id: self.id().to_string(),
            reason: "npm global install".into(),
            candidate: candidate.clone(),
            command: vec![
                "npm".into(),
                "install".into(),
                "-g".into(),
                candidate.name.clone(),
            ],
        })
    }
}

// ---------------------------------------------------------------------------
// pip / uv: prefer `uv` when available
// ---------------------------------------------------------------------------

pub struct PipProvider;

impl Provider for PipProvider {
    fn id(&self) -> &'static str {
        "pip"
    }

    fn is_available(&self) -> bool {
        python_backend().is_some()
    }

    fn probe(&self, name: &str) -> Option<PackageCandidate> {
        let (bin, args): (&str, &[&str]) = match python_backend()? {
            PythonBackend::Uv => ("uv", &["pip", "install", "--dry-run", "--no-progress", name]),
            PythonBackend::Pip3 => ("pip3", &["index", "versions", name]),
            PythonBackend::Pip => ("pip", &["index", "versions", name]),
        };

        // Only verify package existence; full version resolution is deferred for MVP.
        if !command_succeeds(bin, args) {
            return None;
        }

        Some(PackageCandidate {
            name: name.to_string(),
            version: None,
            provider_id: self.id().to_string(),
            artifact: ArtifactKind::ScriptInstall,
            dependency_count: 0,
        })
    }

    fn plan(&self, candidate: &PackageCandidate) -> Option<InstallPlan> {
        let cmd = match python_backend()? {
            PythonBackend::Uv => vec![
                "uv".into(),
                "tool".into(),
                "install".into(),
                candidate.name.clone(),
            ],
            PythonBackend::Pip3 => vec![
                "pip3".into(),
                "install".into(),
                "--user".into(),
                candidate.name.clone(),
            ],
            PythonBackend::Pip => vec![
                "pip".into(),
                "install".into(),
                "--user".into(),
                candidate.name.clone(),
            ],
        };

        Some(InstallPlan {
            provider_id: self.id().to_string(),
            reason: "Python tool install via uv/pip".into(),
            candidate: candidate.clone(),
            command: cmd,
        })
    }
}

/// Returns all built-in providers in their default probe order.
pub fn all() -> Vec<Box<dyn Provider>> {
    vec![
        Box::new(CargoBinstallProvider),
        Box::new(BrewProvider),
        Box::new(NpmProvider),
        Box::new(PipProvider),
    ]
}

// Keep `Result` referenced in case trait default methods depend on it.
#[allow(dead_code)]
fn _assert_use(_: Result<()>) {}
