use clap::{Parser, Subcommand};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use wraithpm_core::{InstallPlan, Provider};
use wraithpm_providers::default_providers;
use wraithpm_router::{best_plan, rank_plans};
use wraithpm_scan::{
    dir_size, filter_duplicates_by_name, find_duplicates, format_human_bytes, partition_duplicates,
    scan_roots, PackageInstance, ScanRoot,
};

const DEFAULT_REPO: &str = "hchunhei81-cyber/wraithpm";
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Parser, Debug, PartialEq, Eq)]
#[command(
    name = "wpm",
    version,
    about = "Multi-ecosystem package router and cache health tool"
)]
struct Cli {
    /// Install a package
    #[arg(short = 'I', long = "install", value_name = "PACKAGE")]
    install_pkg: Option<String>,

    /// Update a package
    #[arg(short = 'U', long = "update", value_name = "PACKAGE")]
    update_pkg: Option<String>,

    /// Restrict routing to comma-separated provider IDs
    #[arg(long = "provider", value_delimiter = ',')]
    providers: Vec<String>,

    /// Exclude comma-separated provider IDs
    #[arg(long = "exclude", value_delimiter = ',')]
    exclude: Vec<String>,

    /// Preview actions without executing commands or deleting files
    #[arg(long = "dry-run")]
    dry_run: bool,

    /// Skip confirmation prompts
    #[arg(short = 'y', long = "yes")]
    yes: bool,

    /// Emit machine-readable JSON output where supported
    #[arg(long = "json", global = true)]
    json: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug, PartialEq, Eq)]
enum Commands {
    /// Install a package
    Install {
        package: String,

        #[arg(long = "dry-run")]
        dry_run: bool,
    },

    /// Update a package
    Update {
        package: String,

        #[arg(long = "dry-run")]
        dry_run: bool,
    },

    /// Uninstall a package, or pass --self to uninstall wpm itself
    Rm {
        package: Option<String>,

        /// Uninstall the wpm binary itself
        #[arg(long = "self", alias = "Self")]
        self_pkg: bool,

        #[arg(long = "dry-run")]
        dry_run: bool,

        #[arg(short = 'y', long = "yes")]
        yes: bool,
    },

    /// Scan duplicate cached versions and optionally prune older ones
    Health {
        #[arg(long = "clean")]
        clean: bool,

        /// Filter duplicate groups by package name (case-insensitive substring)
        #[arg(long = "package")]
        package: Option<String>,

        #[arg(long = "dry-run")]
        dry_run: bool,

        #[arg(short = 'y', long = "yes")]
        yes: bool,
    },

    /// List registered package providers and availability
    Providers,

    /// Check GitHub Releases for a newer wpm version
    CheckUpdate,

    /// Download and replace wpm binary with SHA-256 verification
    SelfUpdate {
        #[arg(long = "dry-run")]
        dry_run: bool,

        #[arg(short = 'y', long = "yes")]
        yes: bool,
    },
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn validate_package_name(name: &str) -> Result<&str, &'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Err("invalid package name length");
    }
    if trimmed.starts_with('-') || trimmed.starts_with('/') || trimmed.ends_with('/') {
        return Err("package name has an invalid leading or trailing character");
    }
    if trimmed.contains('\\') || trimmed.split('/').any(|seg| seg == "..") {
        return Err("package name contains unsafe path segments");
    }
    let ok = trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '@' | '+' | ':'));
    if !ok {
        return Err("package name contains disallowed characters");
    }
    Ok(trimmed)
}

fn checked_package_name(name: &str) -> Result<String, ExitCode> {
    validate_package_name(name)
        .map(str::to_string)
        .map_err(|msg| {
            eprintln!("[error] {msg}: '{name}'");
            ExitCode::FAILURE
        })
}

fn parse_eco_prefix(raw: &str) -> (Option<String>, String) {
    if let Some((prefix, rest)) = raw.split_once(':') {
        let p = prefix.trim().to_ascii_lowercase();
        let pkg = rest.trim();
        if !p.is_empty()
            && !pkg.is_empty()
            && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return (Some(p), pkg.to_string());
        }
    }
    (None, raw.trim().to_string())
}

fn is_shared_protected_cache(path: &Path) -> bool {
    let s = path.to_string_lossy();
    let markers = [
        "/.cargo",
        "/go/pkg/mod",
        "/.cache/uv",
        "/Library/Caches/uv",
    ];
    markers.iter().any(|m| s.contains(m))
}

fn ledger_path() -> Option<PathBuf> {
    if let Ok(state_home) = env::var("XDG_STATE_HOME") {
        if !state_home.trim().is_empty() {
            return Some(PathBuf::from(state_home.trim()).join("wraithpm/installed.json"));
        }
    }
    env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state/wraithpm/installed.json"))
}

fn record_installed_package(package: &str, provider_id: &str) {
    let Some(path) = ledger_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut map: std::collections::BTreeMap<String, String> = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    map.insert(package.to_string(), provider_id.to_string());
    if let Ok(serialized) = serde_json::to_string_pretty(&map) {
        let _ = fs::write(path, serialized);
    }
}

fn lookup_installed_provider(package: &str) -> Option<String> {
    let path = ledger_path()?;
    let raw = fs::read_to_string(path).ok()?;
    let map: std::collections::BTreeMap<String, String> = serde_json::from_str(&raw).ok()?;
    map.get(package).cloned()
}

fn remove_installed_package_record(package: &str) {
    let Some(path) = ledger_path() else {
        return;
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return;
    };
    let Ok(mut map) = serde_json::from_str::<std::collections::BTreeMap<String, String>>(&raw) else {
        return;
    };
    if map.remove(package).is_some() {
        if let Ok(serialized) = serde_json::to_string_pretty(&map) {
            let _ = fs::write(path, serialized);
        }
    }
}

fn resolve_repo() -> Result<String, ExitCode> {
    let repo = match env::var("WRAITHPM_REPO") {
        Ok(val) if !val.trim().is_empty() => val.trim().to_string(),
        _ => DEFAULT_REPO.to_string(),
    };

    let valid = !repo.contains("..")
        && !repo.contains("://")
        && repo.split('/').count() == 2
        && repo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'));

    if !valid {
        eprintln!("[error] invalid WRAITHPM_REPO format: '{repo}'");
        return Err(ExitCode::FAILURE);
    }

    if repo != DEFAULT_REPO {
        let allowed = env::var("WRAITHPM_ALLOW_CUSTOM_REPO")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);
        eprintln!(
            "[warn] WRAITHPM_REPO override detected: '{repo}' (default is '{DEFAULT_REPO}')"
        );
        if !allowed {
            eprintln!(
                "[error] custom WRAITHPM_REPO blocked; set WRAITHPM_ALLOW_CUSTOM_REPO=1 to allow."
            );
            return Err(ExitCode::FAILURE);
        }
    }

    Ok(repo)
}

fn unique_suffix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{}_{}_{}", std::process::id(), nanos, seq)
}

fn collect_non_empty(items: Vec<String>) -> HashSet<String> {
    items
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct UserConfig {
    disabled_providers: HashSet<String>,
    provider_bonus: HashMap<String, i64>,
}

impl UserConfig {
    fn from_json_str(raw: &str) -> Self {
        let Ok(val) = serde_json::from_str::<Value>(raw) else {
            return Self::default();
        };

        let disabled_providers = val
            .get("disabled_providers")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();

        let provider_bonus = val
            .get("provider_bonus")
            .and_then(|v| v.as_object())
            .into_iter()
            .flatten()
            .filter_map(|(k, v)| {
                let key = k.trim();
                let delta = v.as_i64()?;
                (!key.is_empty()).then(|| (key.to_string(), delta))
            })
            .collect();

        Self {
            disabled_providers,
            provider_bonus,
        }
    }

    fn load_default() -> Self {
        let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
            return Self::default();
        };
        let cfg_path = home.join(".config/wraithpm/config.json");
        fs::read_to_string(cfg_path)
            .map(|content| Self::from_json_str(&content))
            .unwrap_or_default()
    }

    fn bonus_for(&self, provider_id: &str) -> i64 {
        self.provider_bonus.get(provider_id).copied().unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProviderFilter {
    include: HashSet<String>,
    exclude: HashSet<String>,
}

impl ProviderFilter {
    fn new(include: Vec<String>, exclude: Vec<String>, config: &UserConfig) -> Self {
        let mut merged_exclude = collect_non_empty(exclude);
        merged_exclude.extend(config.disabled_providers.iter().cloned());

        Self {
            include: collect_non_empty(include),
            exclude: merged_exclude,
        }
    }

    fn allows(&self, provider_id: &str) -> bool {
        let allowed = self.include.is_empty() || self.include.contains(provider_id);
        allowed && !self.exclude.contains(provider_id)
    }
}

fn active_providers(filter: &ProviderFilter) -> Vec<Box<dyn Provider>> {
    default_providers()
        .into_iter()
        .filter(|p| filter.allows(p.id()))
        .collect()
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    dispatch(cli)
}

fn dispatch(cli: Cli) -> ExitCode {
    let config = UserConfig::load_default();
    let filter = ProviderFilter::new(cli.providers, cli.exclude, &config);

    if let Some(raw_pkg) = cli.install_pkg {
        let Ok(pkg) = checked_package_name(&raw_pkg) else {
            return ExitCode::FAILURE;
        };
        auto_check_update_quiet();
        return cmd_install(&pkg, cli.dry_run, &filter, &config);
    }

    if let Some(raw_pkg) = cli.update_pkg {
        let Ok(pkg) = checked_package_name(&raw_pkg) else {
            return ExitCode::FAILURE;
        };
        return cmd_update(&pkg, cli.dry_run, &filter);
    }

    match cli.command {
        Some(Commands::Install { package, dry_run }) => {
            let Ok(pkg) = checked_package_name(&package) else {
                return ExitCode::FAILURE;
            };
            auto_check_update_quiet();
            cmd_install(&pkg, cli.dry_run || dry_run, &filter, &config)
        }
        Some(Commands::Update { package, dry_run }) => {
            let Ok(pkg) = checked_package_name(&package) else {
                return ExitCode::FAILURE;
            };
            cmd_update(&pkg, cli.dry_run || dry_run, &filter)
        }
        Some(Commands::Rm {
            package,
            self_pkg,
            dry_run,
            yes,
        }) => {
            let dry_run = cli.dry_run || dry_run;
            let yes = cli.yes || yes;
            let is_self = self_pkg
                || package
                    .as_deref()
                    .map(|p| p.eq_ignore_ascii_case("--self"))
                    .unwrap_or(false);

            if is_self {
                return cmd_rm_self(dry_run, yes);
            }

            let Some(raw_pkg) = package else {
                eprintln!("[error] missing <PACKAGE>; pass a package name or --self");
                return ExitCode::FAILURE;
            };
            let Ok(pkg) = checked_package_name(&raw_pkg) else {
                return ExitCode::FAILURE;
            };
            cmd_rm(&pkg, dry_run, yes, &filter)
        }
        Some(Commands::Health {
            clean,
            package,
            dry_run,
            yes,
        }) => cmd_health(clean, package, cli.dry_run || dry_run, cli.yes || yes),
        Some(Commands::Providers) => cmd_providers(cli.json),
        Some(Commands::CheckUpdate) => cmd_check_update(),
        Some(Commands::SelfUpdate { dry_run, yes }) => {
            cmd_self_update(cli.dry_run || dry_run, cli.yes || yes)
        }
        None => {
            println!(
                "Usage: wpm -I <pkg> | -U <pkg> | rm <pkg> | health | check-update | self-update"
            );
            ExitCode::SUCCESS
        }
    }
}

fn has_command(bin: &str) -> bool {
    Command::new(bin)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn resolve_conda_bin() -> &'static str {
    if has_command("micromamba") {
        "micromamba"
    } else if has_command("mamba") {
        "mamba"
    } else {
        "conda"
    }
}

fn build_install_command(provider_id: &str, package: &str) -> Option<Command> {
    let cmd = match provider_id {
        "cargo-binstall" => {
            let mut c = Command::new("cargo");
            c.args([
                "binstall",
                "--no-confirm",
                "--disable-strategies",
                "compile",
                package,
            ]);
            c
        }
        "brew" => {
            let mut c = Command::new("brew");
            c.args(["install", package]);
            c
        }
        "go" => {
            let target = if package.contains('@') {
                package.to_string()
            } else {
                format!("{package}@latest")
            };
            let mut c = Command::new("go");
            c.args(["install", &target]);
            c
        }
        "uv" => {
            let mut c = Command::new("uv");
            c.args(["tool", "install", package]);
            c
        }
        "npm" => {
            let mut c = Command::new("npm");
            c.args(["install", "-g", package]);
            c
        }
        "pip" => {
            let bin = if has_command("pip3") { "pip3" } else { "pip" };
            let mut c = Command::new(bin);
            c.args(["install", "--user", package]);
            c
        }
        "pnpm" => {
            let mut c = Command::new("pnpm");
            c.args(["add", "-g", package]);
            c
        }
        "pipx" => {
            let mut c = Command::new("pipx");
            c.args(["install", package]);
            c
        }
        "bun" => {
            let mut c = Command::new("bun");
            c.args(["add", "-g", package]);
            c
        }
        "gh-ext" => {
            let mut c = Command::new("gh");
            c.args(["extension", "install", package]);
            c
        }
        "cargo-install" => {
            let mut c = Command::new("cargo");
            c.args(["install", package]);
            c
        }
        "winget" => {
            let mut c = Command::new("winget");
            c.args(["install", "--id", package, "--exact"]);
            c
        }
        "nix" => {
            let install_ref = if package.contains('#') || package.contains('/') {
                package.to_string()
            } else {
                format!("nixpkgs#{package}")
            };
            let mut c = Command::new("nix");
            c.args(["profile", "install", &install_ref]);
            c
        }
        "conda" => {
            let bin = resolve_conda_bin();
            let mut c = Command::new(bin);
            c.args(["install", "-c", "conda-forge", package, "-y"]);
            c
        }
        "flatpak" => {
            let mut c = Command::new("flatpak");
            c.args(["install", "-y", package]);
            c
        }
        "snap" => {
            let mut c = Command::new("sudo");
            c.args(["snap", "install", package]);
            c
        }
        "gem" => {
            let mut c = Command::new("gem");
            c.args(["install", package]);
            c
        }
        "luarocks" => {
            let mut c = Command::new("luarocks");
            c.args(["install", package]);
            c
        }
        _ => return None,
    };
    Some(cmd)
}

fn normalize_version(v: &str) -> Vec<u64> {
    let trimmed = v.trim().strip_prefix('v').unwrap_or(v.trim());
    trimmed
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u64>().ok())
        .collect()
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    let l = normalize_version(latest);
    let c = normalize_version(current);
    !l.is_empty() && l > c
}

fn extract_tag_name(json_body: &str) -> Option<String> {
    let parsed: Value = serde_json::from_str(json_body).ok()?;
    let tag = parsed.get("tag_name")?.as_str()?.trim();
    (!tag.is_empty()).then(|| tag.to_string())
}

fn fetch_latest_release_tag(repo: &str) -> Option<String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let output = Command::new("curl")
        .args([
            "--proto",
            "=https",
            "--tlsv1.2",
            "-fsSL",
            "--max-time",
            "3",
            "-H",
            "Accept: application/vnd.github+json",
            "-A",
            "wraithpm-cli",
            &url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let body = String::from_utf8_lossy(&output.stdout);
    extract_tag_name(&body)
}

fn auto_check_update_quiet() {
    let Ok(repo) = resolve_repo() else {
        return;
    };
    let current = env!("CARGO_PKG_VERSION");
    if let Some(latest) = fetch_latest_release_tag(&repo) {
        if is_newer_version(&latest, current) {
            eprintln!(
                "[update] newer wpm release available: {latest} (current v{current}) -> run `wpm self-update`"
            );
        }
    }
}

fn cmd_check_update() -> ExitCode {
    let Ok(repo) = resolve_repo() else {
        return ExitCode::FAILURE;
    };
    let current = env!("CARGO_PKG_VERSION");
    match fetch_latest_release_tag(&repo) {
        Some(latest) if is_newer_version(&latest, current) => {
            println!(
                "[update] newer release available: {latest} (current v{current}) -> https://github.com/{repo}/releases/tag/{latest}"
            );
            ExitCode::SUCCESS
        }
        Some(latest) => {
            println!("[update] wpm is up to date (current v{current}, latest {latest}).");
            ExitCode::SUCCESS
        }
        None => {
            eprintln!("[warn] unable to reach GitHub Releases for '{repo}'.");
            ExitCode::FAILURE
        }
    }
}

fn release_target_triple() -> Option<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("macos", "aarch64") => Some("aarch64-apple-darwin"),
        ("macos", "x86_64") => Some("x86_64-apple-darwin"),
        ("linux", "x86_64") => Some("x86_64-unknown-linux-gnu"),
        ("linux", "aarch64") => Some("aarch64-unknown-linux-gnu"),
        _ => None,
    }
}

fn parse_expected_sha256(sha_content: &str) -> Option<String> {
    let token = sha_content.split_whitespace().next()?.trim();
    if token.len() == 64 && token.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(token.to_ascii_lowercase())
    } else {
        None
    }
}

fn compute_sha256_hex(file_path: &Path) -> Option<String> {
    let output = Command::new("shasum")
        .args(["-a", "256"])
        .arg(file_path)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_expected_sha256(&text)
}

fn resolve_self_update_dest() -> Option<PathBuf> {
    if let Some(custom) = env::var_os("WRAITHPM_BIN_PATH").map(PathBuf::from) {
        if custom.as_os_str().is_empty() {
            eprintln!("[error] WRAITHPM_BIN_PATH cannot be empty.");
            return None;
        }
        let canonical = fs::canonicalize(&custom).unwrap_or_else(|_| custom.clone());
        if is_protected_system_bin(&canonical) {
            eprintln!(
                "[error] refusing to target protected system path via WRAITHPM_BIN_PATH: {}",
                canonical.display()
            );
            return None;
        }
        return Some(custom);
    }
    env::current_exe().ok()
}

fn download_file(url: &str, dest: &Path, timeout_secs: &str) -> bool {
    Command::new("curl")
        .args([
            "--proto",
            "=https",
            "--tlsv1.2",
            "-fsSL",
            "--max-time",
            timeout_secs,
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn cmd_self_update(dry_run: bool, yes: bool) -> ExitCode {
    let Ok(repo) = resolve_repo() else {
        return ExitCode::FAILURE;
    };
    let current = env!("CARGO_PKG_VERSION");

    let Some(latest_tag) = fetch_latest_release_tag(&repo) else {
        eprintln!("[error] failed to query latest release from GitHub for '{repo}'.");
        return ExitCode::FAILURE;
    };

    if !is_newer_version(&latest_tag, current) {
        println!("[update] already at latest version (current v{current}, latest {latest_tag}).");
        return ExitCode::SUCCESS;
    }

    let Some(target) = release_target_triple() else {
        eprintln!(
            "[error] unsupported platform {}/{} for binary self-update.",
            env::consts::OS,
            env::consts::ARCH
        );
        return ExitCode::FAILURE;
    };

    let Some(dest_bin) = resolve_self_update_dest() else {
        eprintln!("[error] unable to resolve destination binary path.");
        return ExitCode::FAILURE;
    };

    let archive_name = format!("wraithpm-{latest_tag}-{target}.tar.gz");
    let sha_name = format!("{archive_name}.sha256");
    let base_url = format!("https://github.com/{repo}/releases/download/{latest_tag}");
    let archive_url = format!("{base_url}/{archive_name}");
    let sha_url = format!("{base_url}/{sha_name}");

    println!(
        "[plan] update wpm v{current} -> {latest_tag} ({target}) at {}",
        dest_bin.display()
    );
    println!("  archive: {archive_url}");
    println!("  checksum: {sha_url}");

    if dry_run {
        println!("[dry-run] skipped downloading and replacing binary.");
        return ExitCode::SUCCESS;
    }

    if !confirm_action(
        &format!("Install wpm {latest_tag} to {}?", dest_bin.display()),
        yes,
    ) {
        println!("[cancelled] self-update aborted.");
        return ExitCode::SUCCESS;
    }

    let suffix = unique_suffix();
    let stage_dir = env::temp_dir().join(format!("wpm_update_{suffix}"));
    if let Err(err) = fs::create_dir_all(&stage_dir) {
        eprintln!("[error] failed to create staging directory: {err}");
        return ExitCode::FAILURE;
    }
    let _cleanup = TempDirGuard(stage_dir.clone());

    let archive_path = stage_dir.join(&archive_name);
    let sha_path = stage_dir.join(&sha_name);

    if !download_file(&archive_url, &archive_path, "30")
        || !download_file(&sha_url, &sha_path, "15")
    {
        eprintln!("[error] failed to download release archive or checksum.");
        return ExitCode::FAILURE;
    }

    let Ok(sha_raw) = fs::read_to_string(&sha_path) else {
        eprintln!("[error] failed to read downloaded checksum file.");
        return ExitCode::FAILURE;
    };
    let Some(expected_hash) = parse_expected_sha256(&sha_raw) else {
        eprintln!("[error] invalid sha256 checksum file.");
        return ExitCode::FAILURE;
    };
    let Some(actual_hash) = compute_sha256_hex(&archive_path) else {
        eprintln!("[error] failed to compute sha256 for downloaded archive.");
        return ExitCode::FAILURE;
    };
    if actual_hash != expected_hash {
        eprintln!("[error] sha256 mismatch: expected {expected_hash}, got {actual_hash}");
        return ExitCode::FAILURE;
    }

    let extracted = Command::new("tar")
        .args(["-xzf"])
        .arg(&archive_path)
        .arg("-C")
        .arg(&stage_dir)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !extracted {
        eprintln!("[error] failed to extract release archive.");
        return ExitCode::FAILURE;
    }

    let extracted_bin = stage_dir.join("wpm");
    if !extracted_bin.exists() {
        eprintln!("[error] extracted archive did not contain 'wpm' binary.");
        return ExitCode::FAILURE;
    }

    if let Some(parent) = dest_bin.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let staged_target = dest_bin.with_extension(format!("tmp_{suffix}"));
    if let Err(err) = fs::copy(&extracted_bin, &staged_target) {
        eprintln!("[error] failed to stage new binary: {err}");
        return ExitCode::FAILURE;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&staged_target, fs::Permissions::from_mode(0o755));
    }

    if let Err(err) = fs::rename(&staged_target, &dest_bin) {
        eprintln!(
            "[error] failed to replace binary at {}: {err}",
            dest_bin.display()
        );
        let _ = fs::remove_file(&staged_target);
        return ExitCode::FAILURE;
    }

    println!(
        "[updated] wpm {latest_tag} installed to {}",
        dest_bin.display()
    );
    ExitCode::SUCCESS
}

fn select_best_plan(
    package: &str,
    filter: &ProviderFilter,
    config: &UserConfig,
) -> Option<InstallPlan> {
    let mut plans = Vec::new();

    for provider in active_providers(filter) {
        if !provider.is_available() {
            continue;
        }
        let Ok(Some(candidate)) = provider.probe(package) else {
            continue;
        };
        let Ok(mut plan) = provider.plan(&candidate) else {
            continue;
        };
        let bonus = config.bonus_for(provider.id());
        if bonus != 0 {
            plan.score = plan.score.saturating_add(bonus);
            plan.reason = format!("{} (config bonus {bonus:+})", plan.reason);
        }
        plans.push(plan);
    }

    let ranked = rank_plans(plans);
    for p in &ranked {
        println!(
            "  [candidate] {} -> score={} ({}) | {}",
            p.candidate.provider_id, p.score, p.reason, p.command_preview
        );
    }

    best_plan(ranked)
}

fn cmd_install(
    package: &str,
    dry_run: bool,
    filter: &ProviderFilter,
    config: &UserConfig,
) -> ExitCode {
    let (eco_prefix, clean_pkg) = parse_eco_prefix(package);
    let mut scoped_filter = filter.clone();
    if let Some(ref eco) = eco_prefix {
        if scoped_filter.include.is_empty() {
            scoped_filter.include = HashSet::from([eco.clone()]);
        } else if scoped_filter.include.iter().any(|id| id.eq_ignore_ascii_case(eco)) {
            scoped_filter.include = HashSet::from([eco.clone()]);
        } else {
            scoped_filter.include = HashSet::from(["__none__".to_string()]);
        }
    }

    let Some(best) = select_best_plan(&clean_pkg, &scoped_filter, config) else {
        eprintln!("[error] no available provider found a candidate for '{clean_pkg}'");
        return ExitCode::FAILURE;
    };

    let Some(cmd) = build_install_command(&best.candidate.provider_id, &best.candidate.name) else {
        eprintln!(
            "[error] no direct installer command mapping for provider '{}'",
            best.candidate.provider_id
        );
        return ExitCode::FAILURE;
    };

    if eco_prefix.is_none()
        && !dry_run
        && matches!(
            best.candidate.provider_id.as_str(),
            "npm" | "pip" | "cargo-install"
        )
        && !confirm_action(
            &format!(
                "Install unqualified package '{}' via high-risk ecosystem '{}'?",
                clean_pkg, best.candidate.provider_id
            ),
            false,
        )
    {
        println!("[aborted] install cancelled.");
        return ExitCode::SUCCESS;
    }

    println!(
        "[winner] {} (score={}): {}",
        best.candidate.provider_id, best.score, best.command_preview
    );

    let code = run_command(cmd, dry_run);
    if code == ExitCode::SUCCESS && !dry_run {
        record_installed_package(&clean_pkg, &best.candidate.provider_id);
    }
    code
}

fn cmd_update(package: &str, dry_run: bool, filter: &ProviderFilter) -> ExitCode {
    for provider in active_providers(filter) {
        if !provider.is_available() {
            continue;
        }
        if let Some(cmd) = provider.update_command(package) {
            return run_command(cmd, dry_run);
        }
    }

    eprintln!("[error] no available provider supports updating '{package}'");
    ExitCode::FAILURE
}

fn is_protected_system_bin(path: &Path) -> bool {
    const PROTECTED_PREFIXES: &[&str] = &[
        "/bin",
        "/sbin",
        "/usr/bin",
        "/usr/sbin",
        "/System",
        "/Library/Apple",
    ];
    let s = path.to_string_lossy();
    PROTECTED_PREFIXES
        .iter()
        .any(|prefix| s == *prefix || s.starts_with(&format!("{prefix}/")))
}

fn cmd_rm_self(dry_run: bool, yes: bool) -> ExitCode {
    let Ok(exe_path) = env::current_exe() else {
        eprintln!("[error] unable to resolve current wpm executable path.");
        return ExitCode::FAILURE;
    };

    let target_path = fs::canonicalize(&exe_path).unwrap_or(exe_path);
    if is_protected_system_bin(&target_path) {
        eprintln!(
            "[error] refusing to remove binary in protected system path: {}",
            target_path.display()
        );
        return ExitCode::FAILURE;
    }

    println!("[plan] uninstall wpm binary at {}", target_path.display());

    if dry_run {
        println!("[dry-run] skipped removing {}", target_path.display());
        return ExitCode::SUCCESS;
    }

    if !confirm_action(
        &format!("Uninstall wpm and remove {}?", target_path.display()),
        yes,
    ) {
        println!("[cancelled] self-uninstall aborted.");
        return ExitCode::SUCCESS;
    }

    match fs::remove_file(&target_path) {
        Ok(()) => {
            println!("[removed] uninstalled {}", target_path.display());
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("[error] failed to remove {}: {err}", target_path.display());
            ExitCode::FAILURE
        }
    }
}

fn cmd_rm(package: &str, dry_run: bool, yes: bool, filter: &ProviderFilter) -> ExitCode {
    for provider in active_providers(filter) {
        if !provider.is_available() {
            continue;
        }
        if let Some(cmd) = provider.uninstall_command(package) {
            println!("[plan] {:?}", cmd);
            if dry_run {
                println!("[dry-run] skipped uninstall for '{package}'");
                return ExitCode::SUCCESS;
            }
            if !confirm_action(
                &format!("Remove package '{package}' via {}?", provider.id()),
                yes,
            ) {
                println!("[cancelled] '{package}' was not removed.");
                return ExitCode::SUCCESS;
            }
            return run_command(cmd, false);
        }
    }

    eprintln!("[error] no available provider supports removing '{package}'");
    ExitCode::FAILURE
}

fn default_scan_roots() -> Vec<ScanRoot> {
    let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    vec![
        ScanRoot {
            ecosystem: "cargo".to_string(),
            path: home.join(".cargo/registry/src"),
        },
        ScanRoot {
            ecosystem: "pip".to_string(),
            path: home.join(".cache/pip"),
        },
        ScanRoot {
            ecosystem: "uv".to_string(),
            path: home.join(".cache/uv"),
        },
        ScanRoot {
            ecosystem: "npm".to_string(),
            path: home.join(".npm/_cacache"),
        },
        ScanRoot {
            ecosystem: "go".to_string(),
            path: home.join("go/pkg/mod"),
        },
    ]
}

fn is_non_symlink_dir(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|m| !m.file_type().is_symlink() && m.is_dir())
        .unwrap_or(false)
}

fn is_safe_prune_target(target: &Path, allowed_roots: &[PathBuf]) -> bool {
    if !is_non_symlink_dir(target) {
        return false;
    }
    let Ok(canonical_target) = fs::canonicalize(target) else {
        return false;
    };
    allowed_roots.iter().any(|root| {
        fs::canonicalize(root)
            .map(|canon_root| {
                canonical_target.starts_with(&canon_root) && canonical_target != canon_root
            })
            .unwrap_or(false)
    })
}

fn cmd_providers(json_out: bool) -> ExitCode {
    let providers = default_providers();
    let rows: Vec<serde_json::Value> = providers
        .iter()
        .map(|p| {
            serde_json::json!({
                "id": p.id(),
                "available": p.is_available(),
            })
        })
        .collect();

    if json_out {
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).unwrap_or_else(|_| "[]".to_string())
        );
    } else {
        for p in &providers {
            let status = if p.is_available() {
                "available"
            } else {
                "unavailable"
            };
            println!("  {:<16} {}", p.id(), status);
        }
    }
    ExitCode::SUCCESS
}

fn cmd_health(clean: bool, package: Option<String>, dry_run: bool, yes: bool) -> ExitCode {
    let roots = default_scan_roots();
    let found = scan_roots(&roots);
    let groups = filter_duplicates_by_name(&find_duplicates(&found), package.as_deref());

    let mut removable_targets: Vec<PackageInstance> = Vec::new();
    let mut reclaimable_bytes: u64 = 0;

    for group in &groups {
        let instances: Vec<PackageInstance> = group
            .instances
            .iter()
            .filter(|pkg| is_non_symlink_dir(&pkg.path))
            .map(|pkg| PackageInstance {
                version: pkg.version.clone(),
                path: pkg.path.clone(),
                size_bytes: dir_size(&pkg.path),
            })
            .collect();

        let (keep, removable) = partition_duplicates(instances);
        if let Some(k) = keep {
            println!(
                "  [keep]   {} ({}) -> {}",
                group.name,
                k.version.as_deref().unwrap_or("unknown"),
                k.path.display()
            );
        }
        for old in removable {
            if is_shared_protected_cache(&old.path) {
                println!(
                    "  [protected] {} ({}) -> {} (shared/hardlink cache preserved)",
                    group.name,
                    old.version.as_deref().unwrap_or("unknown"),
                    old.path.display()
                );
                continue;
            }
            reclaimable_bytes = reclaimable_bytes.saturating_add(old.size_bytes);
            println!(
                "  [prune]  {} ({}) [{} bytes] -> {}",
                group.name,
                old.version.as_deref().unwrap_or("unknown"),
                old.size_bytes,
                old.path.display()
            );
            removable_targets.push(old);
        }
    }

    println!(
        "Found {} duplicate group(s), {} older instance(s) (~{} / {} bytes).",
        groups.len(),
        removable_targets.len(),
        format_human_bytes(reclaimable_bytes),
        reclaimable_bytes
    );

    if !clean || removable_targets.is_empty() {
        return ExitCode::SUCCESS;
    }

    if dry_run {
        println!(
            "[dry-run] skipped removing {} older instance(s).",
            removable_targets.len()
        );
        return ExitCode::SUCCESS;
    }

    if !confirm_action(
        &format!(
            "Delete {} older package instance(s) and reclaim ~{} bytes?",
            removable_targets.len(),
            reclaimable_bytes
        ),
        yes,
    ) {
        println!("[aborted] cleanup cancelled.");
        return ExitCode::SUCCESS;
    }

    for item in removable_targets {
        let _ = fs::remove_dir_all(&item.path);
    }
    ExitCode::SUCCESS
}

fn confirm_action(prompt: &str, yes: bool) -> bool {
    if yes {
        return true;
    }
    print!("{prompt} [y/N]: ");
    let _ = io::stdout().flush();
    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        return false;
    }
    matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn run_command(mut cmd: Command, dry_run: bool) -> ExitCode {
    println!("[plan] {:?}", cmd);
    if dry_run {
        println!("[dry-run] skipped execution");
        return ExitCode::SUCCESS;
    }

    match cmd.status() {
        Ok(status) if status.success() => ExitCode::SUCCESS,
        Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
        Err(err) => {
            eprintln!("[error] failed to execute command: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod hardening_tests {
    use super::*;

    #[test]
    fn eco_prefix_splits_provider_and_pkg() {
        assert_eq!(
            parse_eco_prefix("npm:ripgrep"),
            (Some("npm".to_string()), "ripgrep".to_string())
        );
        assert_eq!(
            parse_eco_prefix("fd"),
            (None, "fd".to_string())
        );
    }

    #[test]
    fn shared_caches_are_marked_protected() {
        assert!(is_shared_protected_cache(Path::new("/Users/test/.cargo/registry/cache")));
        assert!(is_shared_protected_cache(Path::new("/Users/test/go/pkg/mod/cache")));
        assert!(!is_shared_protected_cache(Path::new("/Users/test/.cache/wraithpm/tmp")));
    }
}
