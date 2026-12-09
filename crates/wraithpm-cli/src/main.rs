use clap::{Parser, Subcommand, ValueEnum};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use wraithpm_core::{InstallPlan, Provider};
use wraithpm_providers::{
    default_providers, probe_providers_concurrent_with_resolver, resolve_package_alias,
    ProviderProbeFailure,
};
use wraithpm_router::{best_plan, rank_plans};
use wraithpm_scan::{
    dir_size, filter_duplicates_by_ecosystem, filter_duplicates_by_name, find_duplicates,
    format_human_bytes, partition_duplicates, scan_roots, PackageInstance, ScanRoot,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum CompletionShell {
    Bash,
    Zsh,
    Fish,
    #[value(name = "powershell")]
    PowerShell,
}

#[derive(Subcommand, Debug, PartialEq, Eq)]
enum ConfigAction {
    /// Initialize default config file
    Init {
        #[arg(long = "force")]
        force: bool,
    },
    /// Print effective configuration as JSON
    Show,
    /// Print the configuration file path
    Path,
}

#[derive(Subcommand, Debug, PartialEq, Eq)]
enum Commands {
    /// Install one or more packages
    Install {
        #[arg(required = true)]
        packages: Vec<String>,

        #[arg(long = "dry-run")]
        dry_run: bool,

        #[arg(short = 'y', long = "yes")]
        yes: bool,
    },

    /// Probe providers and show ranked candidates without installing
    #[command(visible_alias = "info")]
    Search { package: String },

    /// List packages recorded in the local wpm ledger
    #[command(visible_alias = "ls")]
    List,

    /// Manage wpm configuration
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },

    /// Generate shell completion scripts
    Completions {
        #[arg(value_enum)]
        shell: CompletionShell,
    },

    /// Export tracked packages to a JSON manifest
    Export {
        #[arg(short = 'o', long = "output")]
        output: Option<PathBuf>,
    },

    /// Install packages from a JSON manifest
    Sync {
        file: PathBuf,

        #[arg(long = "dry-run")]
        dry_run: bool,

        #[arg(short = 'y', long = "yes")]
        yes: bool,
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

        /// Filter duplicate groups by ecosystem (e.g. cargo, pip, uv, npm, go)
        #[arg(long = "ecosystem")]
        ecosystem: Option<String>,

        /// Sort duplicate groups by reclaimable bytes descending
        #[arg(long = "sort-by-size")]
        sort_by_size: bool,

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
    let ok = trimmed.chars().all(|c| {
        c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '@' | '+' | ':' | '#')
    });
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
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return (Some(p), pkg.to_string());
        }
    }
    (None, raw.trim().to_string())
}

fn user_home_dir() -> Option<PathBuf> {
    if let Some(home) = env::var_os("HOME").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(home));
    }
    if let Some(profile) = env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(profile));
    }
    match (env::var_os("HOMEDRIVE"), env::var_os("HOMEPATH")) {
        (Some(drive), Some(path)) if !drive.is_empty() && !path.is_empty() => {
            let mut combined = PathBuf::from(drive);
            combined.push(path);
            Some(combined)
        }
        _ => None,
    }
}

fn is_shared_protected_cache(path: &Path) -> bool {
    let normalized = path
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let markers = [
        "/.cargo",
        "/go/pkg/mod",
        "/.cache/uv",
        "/library/caches/uv",
        "/appdata/local/uv/cache",
    ];
    markers.iter().any(|m| normalized.contains(m))
}

fn ledger_path() -> Option<PathBuf> {
    if let Ok(state_home) = env::var("XDG_STATE_HOME") {
        if !state_home.trim().is_empty() {
            return Some(PathBuf::from(state_home.trim()).join("wraithpm/installed.json"));
        }
    }
    if cfg!(windows) {
        if let Some(local_app_data) = env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(local_app_data).join("wraithpm/installed.json"));
        }
    }
    user_home_dir().map(|h| h.join(".local/state/wraithpm/installed.json"))
}

fn write_file_atomic(path: &Path, content: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_name = format!(
        ".{}.tmp.{}",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("wpm"),
        unique_suffix()
    );
    let tmp_path = path.with_file_name(tmp_name);
    fs::write(&tmp_path, content)?;
    match fs::rename(&tmp_path, path) {
        Ok(()) => Ok(()),
        Err(err) => {
            if cfg!(windows) && path.exists() {
                let _ = fs::remove_file(path);
                fs::rename(&tmp_path, path)
            } else {
                let _ = fs::remove_file(&tmp_path);
                Err(err)
            }
        }
    }
}

fn load_installed_ledger_at(path: &Path) -> BTreeMap<String, String> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn load_installed_ledger() -> BTreeMap<String, String> {
    ledger_path()
        .map(|p| load_installed_ledger_at(&p))
        .unwrap_or_default()
}

fn record_installed_package_at(path: &Path, package: &str, provider_id: &str) {
    let mut map = load_installed_ledger_at(path);
    map.insert(package.to_string(), provider_id.to_string());
    if let Ok(serialized) = serde_json::to_string_pretty(&map) {
        let _ = write_file_atomic(path, &serialized);
    }
}

fn record_installed_package(package: &str, provider_id: &str) {
    if let Some(path) = ledger_path() {
        record_installed_package_at(&path, package, provider_id);
    }
}

fn lookup_installed_provider_at(path: &Path, package: &str) -> Option<String> {
    load_installed_ledger_at(path).get(package).cloned()
}

fn lookup_installed_provider(package: &str) -> Option<String> {
    let path = ledger_path()?;
    lookup_installed_provider_at(&path, package)
}

fn remove_installed_package_record_at(path: &Path, package: &str) {
    let mut map = load_installed_ledger_at(path);
    if map.remove(package).is_some() {
        if let Ok(serialized) = serde_json::to_string_pretty(&map) {
            let _ = write_file_atomic(path, &serialized);
        }
    }
}

fn remove_installed_package_record(package: &str) {
    if let Some(path) = ledger_path() {
        remove_installed_package_record_at(&path, package);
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
        eprintln!("[warn] WRAITHPM_REPO override detected: '{repo}' (default is '{DEFAULT_REPO}')");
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct UserConfig {
    disabled_providers: HashSet<String>,
    provider_bonus: HashMap<String, i64>,
    probe_timeout_secs: u64,
    aliases: HashMap<String, HashMap<String, String>>,
    extra_scan_roots: Vec<PathBuf>,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            disabled_providers: HashSet::new(),
            provider_bonus: HashMap::new(),
            probe_timeout_secs: 10,
            aliases: HashMap::new(),
            extra_scan_roots: Vec::new(),
        }
    }
}

impl UserConfig {
    fn config_path() -> Option<PathBuf> {
        if let Ok(cfg_home) = env::var("XDG_CONFIG_HOME") {
            if !cfg_home.trim().is_empty() {
                return Some(PathBuf::from(cfg_home.trim()).join("wraithpm/config.json"));
            }
        }
        if cfg!(windows) {
            if let Some(app_data) = env::var_os("APPDATA").filter(|v| !v.is_empty()) {
                return Some(PathBuf::from(app_data).join("wraithpm/config.json"));
            }
        }
        user_home_dir().map(|h| h.join(".config/wraithpm/config.json"))
    }

    fn from_json_str(raw: &str) -> Self {
        let Ok(val) = serde_json::from_str::<Value>(raw) else {
            eprintln!("[warn] failed to parse wraithpm config.json; using defaults.");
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

        let probe_timeout_secs = val
            .get("probe_timeout_secs")
            .and_then(|v| v.as_u64())
            .map(|secs| secs.clamp(1, 120))
            .unwrap_or(10);

        let aliases = val
            .get("aliases")
            .and_then(|v| v.as_object())
            .into_iter()
            .flatten()
            .filter_map(|(pkg, map_val)| {
                let pkg_key = pkg.trim();
                if pkg_key.is_empty() {
                    return None;
                }
                let inner: HashMap<String, String> = map_val
                    .as_object()?
                    .iter()
                    .filter_map(|(prov, target)| {
                        let p = prov.trim();
                        let t = target.as_str()?.trim();
                        (!p.is_empty() && !t.is_empty()).then(|| (p.to_string(), t.to_string()))
                    })
                    .collect();
                (!inner.is_empty()).then(|| (pkg_key.to_string(), inner))
            })
            .collect();

        let extra_scan_roots = val
            .get("extra_scan_roots")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect();

        Self {
            disabled_providers,
            provider_bonus,
            probe_timeout_secs,
            aliases,
            extra_scan_roots,
        }
    }

    fn load_default() -> Self {
        let Some(cfg_path) = Self::config_path() else {
            return Self::default();
        };
        if !cfg_path.exists() {
            return Self::default();
        }
        fs::read_to_string(cfg_path)
            .map(|content| Self::from_json_str(&content))
            .unwrap_or_default()
    }

    fn bonus_for(&self, provider_id: &str) -> i64 {
        self.provider_bonus.get(provider_id).copied().unwrap_or(0)
    }

    fn to_pretty_json(&self) -> String {
        let mut disabled: Vec<&String> = self.disabled_providers.iter().collect();
        disabled.sort();
        let bonus: BTreeMap<&String, &i64> = self.provider_bonus.iter().collect();
        let extra: Vec<String> = self
            .extra_scan_roots
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        let val = serde_json::json!({
            "disabled_providers": disabled,
            "provider_bonus": bonus,
            "probe_timeout_secs": self.probe_timeout_secs,
            "aliases": self.aliases,
            "extra_scan_roots": extra,
        });
        serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string())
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
        if !cli.json {
            auto_check_update_quiet();
        }
        return cmd_install(&[pkg], cli.dry_run, cli.yes, cli.json, &filter, &config);
    }

    if let Some(raw_pkg) = cli.update_pkg {
        let Ok(pkg) = checked_package_name(&raw_pkg) else {
            return ExitCode::FAILURE;
        };
        return cmd_update(&pkg, cli.dry_run, cli.json, &filter);
    }

    match cli.command {
        Some(Commands::Install {
            packages,
            dry_run,
            yes,
        }) => {
            let mut validated = Vec::with_capacity(packages.len());
            for raw in &packages {
                let Ok(pkg) = checked_package_name(raw) else {
                    return ExitCode::FAILURE;
                };
                validated.push(pkg);
            }
            if !cli.json {
                auto_check_update_quiet();
            }
            cmd_install(
                &validated,
                cli.dry_run || dry_run,
                cli.yes || yes,
                cli.json,
                &filter,
                &config,
            )
        }
        Some(Commands::Search { package }) => {
            let Ok(pkg) = checked_package_name(&package) else {
                return ExitCode::FAILURE;
            };
            cmd_search(&pkg, cli.json, &filter, &config)
        }
        Some(Commands::List) => cmd_list(cli.json),
        Some(Commands::Config { action }) => cmd_config(action, &config),
        Some(Commands::Completions { shell }) => cmd_completions(shell),
        Some(Commands::Export { output }) => cmd_export(output.as_deref()),
        Some(Commands::Sync { file, dry_run, yes }) => cmd_sync(
            &file,
            cli.dry_run || dry_run,
            cli.yes || yes,
            cli.json,
            &filter,
            &config,
        ),
        Some(Commands::Update { package, dry_run }) => {
            let Ok(pkg) = checked_package_name(&package) else {
                return ExitCode::FAILURE;
            };
            cmd_update(&pkg, cli.dry_run || dry_run, cli.json, &filter)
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
            cmd_rm(&pkg, dry_run, yes, cli.json, &filter)
        }
        Some(Commands::Health {
            clean,
            package,
            ecosystem,
            sort_by_size,
            dry_run,
            yes,
        }) => cmd_health(
            clean,
            package,
            ecosystem,
            sort_by_size,
            cli.dry_run || dry_run,
            cli.yes || yes,
            cli.json,
            &config,
        ),
        Some(Commands::Providers) => cmd_providers(cli.json),
        Some(Commands::CheckUpdate) => cmd_check_update(cli.json),
        Some(Commands::SelfUpdate { dry_run, yes }) => {
            cmd_self_update(cli.dry_run || dry_run, cli.yes || yes)
        }
        None => {
            println!(
                "Usage: wpm -I <pkg> | -U <pkg> | search <pkg> | list | rm <pkg> | health | check-update | self-update"
            );
            ExitCode::SUCCESS
        }
    }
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

fn cmd_check_update(json_out: bool) -> ExitCode {
    let Ok(repo) = resolve_repo() else {
        return ExitCode::FAILURE;
    };
    let current = env!("CARGO_PKG_VERSION");
    match fetch_latest_release_tag(&repo) {
        Some(latest) if is_newer_version(&latest, current) => {
            if json_out {
                let payload = serde_json::json!({
                    "repo": repo,
                    "current": format!("v{current}"),
                    "latest": latest,
                    "update_available": true,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
                );
            } else {
                println!(
                    "[update] newer release available: {latest} (current v{current}) -> https://github.com/{repo}/releases/tag/{latest}"
                );
            }
            ExitCode::SUCCESS
        }
        Some(latest) => {
            if json_out {
                let payload = serde_json::json!({
                    "repo": repo,
                    "current": format!("v{current}"),
                    "latest": latest,
                    "update_available": false,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
                );
            } else {
                println!("[update] wpm is up to date (current v{current}, latest {latest}).");
            }
            ExitCode::SUCCESS
        }
        None => {
            if json_out {
                let payload = serde_json::json!({
                    "repo": repo,
                    "current": format!("v{current}"),
                    "error": "unable to reach GitHub Releases",
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
                );
            } else {
                eprintln!("[warn] unable to reach GitHub Releases for '{repo}'.");
            }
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
        ("windows", "x86_64") => Some("x86_64-pc-windows-msvc"),
        ("windows", "aarch64") => Some("aarch64-pc-windows-msvc"),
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
    if cfg!(windows) {
        let output = Command::new("certutil")
            .arg("-hashfile")
            .arg(file_path)
            .arg("SHA256")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        return text.lines().find_map(parse_expected_sha256);
    }

    for (bin, args) in [("shasum", &["-a", "256"][..]), ("sha256sum", &[][..])] {
        let Ok(output) = Command::new(bin)
            .args(args)
            .arg(file_path)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        else {
            continue;
        };
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some(hash) = parse_expected_sha256(&text) {
                return Some(hash);
            }
        }
    }
    None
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

    let is_windows_target = target.contains("windows");
    let archive_ext = if is_windows_target { "zip" } else { "tar.gz" };
    let bin_name = if is_windows_target { "wpm.exe" } else { "wpm" };
    let archive_name = format!("wraithpm-{latest_tag}-{target}.{archive_ext}");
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

    let extracted = if is_windows_target {
        let tar_ok = Command::new("tar")
            .args(["-xf"])
            .arg(&archive_path)
            .arg("-C")
            .arg(&stage_dir)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if tar_ok {
            true
        } else {
            let ps_cmd = format!(
                "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                archive_path.display().to_string().replace('\'', "''"),
                stage_dir.display().to_string().replace('\'', "''")
            );
            Command::new("powershell")
                .args(["-NoProfile", "-Command", &ps_cmd])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        }
    } else {
        Command::new("tar")
            .args(["-xzf"])
            .arg(&archive_path)
            .arg("-C")
            .arg(&stage_dir)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    };
    if !extracted {
        eprintln!("[error] failed to extract release archive.");
        return ExitCode::FAILURE;
    }

    let extracted_bin = stage_dir.join(bin_name);
    if !extracted_bin.exists() {
        eprintln!("[error] extracted archive did not contain '{bin_name}' binary.");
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

    #[cfg(windows)]
    if dest_bin.exists() {
        let backup = dest_bin.with_extension("exe.old");
        let _ = fs::remove_file(&backup);
        if let Err(err) = fs::rename(&dest_bin, &backup) {
            eprintln!("[error] failed to move existing binary aside: {err}");
            let _ = fs::remove_file(&staged_target);
            return ExitCode::FAILURE;
        }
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

struct EvaluationResult {
    providers: Vec<Box<dyn Provider>>,
    plans: Vec<InstallPlan>,
    failures: Vec<ProviderProbeFailure>,
}

fn scope_filter_for_eco(filter: &ProviderFilter, eco_prefix: Option<&str>) -> ProviderFilter {
    let mut scoped = filter.clone();
    if let Some(eco) = eco_prefix {
        if scoped.include.is_empty() || scoped.include.iter().any(|id| id.eq_ignore_ascii_case(eco))
        {
            scoped.include = HashSet::from([eco.to_string()]);
        } else {
            scoped.include = HashSet::from(["__none__".to_string()]);
        }
    }
    scoped
}

fn evaluate_plans(package: &str, filter: &ProviderFilter, config: &UserConfig) -> EvaluationResult {
    let providers = active_providers(filter);
    let timeout = Duration::from_secs(config.probe_timeout_secs);
    let report =
        probe_providers_concurrent_with_resolver(&providers, package, timeout, |pid, pkg| {
            let resolved = resolve_package_alias(pid, pkg, &config.aliases);
            if validate_package_name(resolved).is_ok() {
                resolved.to_string()
            } else {
                pkg.to_string()
            }
        });

    let mut plans = Vec::new();
    for candidate in report.candidates {
        let Some(provider) = providers.iter().find(|p| p.id() == candidate.provider_id) else {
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

    EvaluationResult {
        providers,
        plans: rank_plans(plans),
        failures: report.failures,
    }
}

fn cmd_search(
    package: &str,
    json_out: bool,
    filter: &ProviderFilter,
    config: &UserConfig,
) -> ExitCode {
    let (eco_prefix, clean_pkg) = parse_eco_prefix(package);
    let scoped_filter = scope_filter_for_eco(filter, eco_prefix.as_deref());
    let eval = evaluate_plans(&clean_pkg, &scoped_filter, config);

    if json_out {
        let failures: Vec<Value> = eval
            .failures
            .iter()
            .map(|f| {
                serde_json::json!({
                    "provider_id": f.provider_id,
                    "reason": f.reason,
                })
            })
            .collect();
        let payload = serde_json::json!({
            "package": clean_pkg,
            "candidates": eval.plans,
            "failures": failures,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
        );
        return if eval.plans.is_empty() {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    }

    if eval.plans.is_empty() {
        eprintln!("[error] no available provider found a candidate for '{clean_pkg}'");
        for f in &eval.failures {
            eprintln!("  [probe-fail] {}: {}", f.provider_id, f.reason);
        }
        return ExitCode::FAILURE;
    }

    for p in &eval.plans {
        let ver = p.candidate.version.as_deref().unwrap_or("latest");
        println!(
            "  {:<15} {:<20} {:<12} {:?} score={} | {}",
            p.candidate.provider_id,
            p.candidate.name,
            ver,
            p.candidate.artifact_kind,
            p.score,
            p.command_preview
        );
    }
    for f in &eval.failures {
        eprintln!("  [probe-fail] {}: {}", f.provider_id, f.reason);
    }
    ExitCode::SUCCESS
}

fn cmd_list(json_out: bool) -> ExitCode {
    let ledger = load_installed_ledger();
    if json_out {
        println!(
            "{}",
            serde_json::to_string_pretty(&ledger).unwrap_or_else(|_| "{}".to_string())
        );
        return ExitCode::SUCCESS;
    }

    if ledger.is_empty() {
        println!("No packages recorded in wpm ledger.");
        return ExitCode::SUCCESS;
    }

    for (pkg, provider) in &ledger {
        println!("  {:<24} {}", pkg, provider);
    }
    ExitCode::SUCCESS
}

fn cmd_config(action: ConfigAction, config: &UserConfig) -> ExitCode {
    match action {
        ConfigAction::Path => {
            if let Some(path) = UserConfig::config_path() {
                println!("{}", path.display());
                ExitCode::SUCCESS
            } else {
                eprintln!("[error] unable to determine config path (HOME/XDG_CONFIG_HOME unset)");
                ExitCode::FAILURE
            }
        }
        ConfigAction::Show => {
            println!("{}", config.to_pretty_json());
            ExitCode::SUCCESS
        }
        ConfigAction::Init { force } => {
            let Some(path) = UserConfig::config_path() else {
                eprintln!("[error] unable to determine config path (HOME/XDG_CONFIG_HOME unset)");
                return ExitCode::FAILURE;
            };
            if path.exists() && !force {
                eprintln!(
                    "[error] config already exists at {} (pass --force to overwrite)",
                    path.display()
                );
                return ExitCode::FAILURE;
            }
            let content = UserConfig::default().to_pretty_json();
            match write_file_atomic(&path, &content) {
                Ok(()) => {
                    println!("[ok] wrote default config to {}", path.display());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("[error] failed to write {}: {err}", path.display());
                    ExitCode::FAILURE
                }
            }
        }
    }
}

fn completion_script(shell: CompletionShell) -> &'static str {
    match shell {
        CompletionShell::Bash => {
            r#"_wpm() {
    local cur prev
    cur="${COMP_WORDS[COMP_CWORD]}"
    prev="${COMP_WORDS[COMP_CWORD-1]}"
    if [[ ${COMP_CWORD} -eq 1 ]]; then
        COMPREPLY=( $(compgen -W "install search info list ls config completions export sync update rm health providers check-update self-update help" -- "${cur}") )
        return 0
    fi
    case "${prev}" in
        config)
            COMPREPLY=( $(compgen -W "init show path" -- "${cur}") )
            return 0
            ;;
        completions)
            COMPREPLY=( $(compgen -W "bash zsh fish" -- "${cur}") )
            return 0
            ;;
    esac
}
complete -F _wpm wpm"#
        }
        CompletionShell::Zsh => {
            r#"#compdef wpm
_wpm() {
    local -a commands
    commands=(
        'install:Install one or more packages'
        'search:Probe providers and show ranked candidates'
        'info:Alias for search'
        'list:List packages recorded in the local ledger'
        'ls:Alias for list'
        'config:Manage wpm configuration'
        'completions:Generate shell completion scripts'
        'export:Export tracked packages to a JSON manifest'
        'sync:Install packages from a JSON manifest'
        'update:Update a package'
        'rm:Uninstall a package or wpm itself'
        'health:Scan duplicate cached versions'
        'providers:List registered package providers'
        'check-update:Check GitHub Releases for a newer version'
        'self-update:Download and replace wpm binary'
    )
    if (( CURRENT == 2 )); then
        _describe 'command' commands
    fi
}
_wpm "$@""#
        }
        CompletionShell::Fish => {
            r#"complete -c wpm -f
complete -c wpm -n "__fish_use_subcommand" -a "install search info list ls config completions export sync update rm health providers check-update self-update help"
complete -c wpm -n "__fish_seen_subcommand_from config" -a "init show path"
complete -c wpm -n "__fish_seen_subcommand_from completions" -a "bash zsh fish powershell""#
        }
        CompletionShell::PowerShell => {
            r#"Register-ArgumentCompleter -Native -CommandName wpm -ScriptBlock {
    param($wordToComplete, $commandAst, $cursorPosition)
    $commands = @('install', 'search', 'info', 'list', 'ls', 'config', 'completions', 'export', 'sync', 'update', 'rm', 'health', 'providers', 'check-update', 'self-update', 'help')
    $commands | Where-Object { $_ -like "$wordToComplete*" } | ForEach-Object {
        [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)
    }
}"#
        }
    }
}

fn cmd_completions(shell: CompletionShell) -> ExitCode {
    println!("{}", completion_script(shell));
    ExitCode::SUCCESS
}

fn cmd_export(output: Option<&Path>) -> ExitCode {
    let ledger = load_installed_ledger();
    let packages: Vec<String> = ledger
        .iter()
        .map(|(pkg, prov)| format!("{prov}:{pkg}"))
        .collect();
    let payload = serde_json::json!({
        "version": 1,
        "packages": packages,
    });
    let serialized = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string());
    if let Some(path) = output {
        match write_file_atomic(path, &serialized) {
            Ok(()) => {
                println!(
                    "[ok] exported {} package(s) to {}",
                    packages.len(),
                    path.display()
                );
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("[error] failed to write {}: {err}", path.display());
                ExitCode::FAILURE
            }
        }
    } else {
        println!("{serialized}");
        ExitCode::SUCCESS
    }
}

fn cmd_sync(
    file: &Path,
    dry_run: bool,
    yes: bool,
    json_out: bool,
    filter: &ProviderFilter,
    config: &UserConfig,
) -> ExitCode {
    let raw = match fs::read_to_string(file) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("[error] failed to read {}: {err}", file.display());
            return ExitCode::FAILURE;
        }
    };
    let val: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(err) => {
            eprintln!("[error] invalid manifest JSON in {}: {err}", file.display());
            return ExitCode::FAILURE;
        }
    };
    let Some(items) = val.get("packages").and_then(|v| v.as_array()) else {
        eprintln!("[error] manifest missing 'packages' array");
        return ExitCode::FAILURE;
    };

    let mut packages = Vec::with_capacity(items.len());
    for item in items {
        let Some(raw_pkg) = item.as_str() else {
            eprintln!("[error] manifest 'packages' entries must be strings");
            return ExitCode::FAILURE;
        };
        let Ok(pkg) = checked_package_name(raw_pkg) else {
            return ExitCode::FAILURE;
        };
        packages.push(pkg);
    }

    if packages.is_empty() {
        println!("[ok] manifest contains no packages.");
        return ExitCode::SUCCESS;
    }

    cmd_install(&packages, dry_run, yes, json_out, filter, config)
}

fn cmd_install_one(
    package: &str,
    dry_run: bool,
    yes: bool,
    json_out: bool,
    filter: &ProviderFilter,
    config: &UserConfig,
) -> Result<Value, ExitCode> {
    let (eco_prefix, clean_pkg) = parse_eco_prefix(package);
    let scoped_filter = scope_filter_for_eco(filter, eco_prefix.as_deref());
    let eval = evaluate_plans(&clean_pkg, &scoped_filter, config);

    if !json_out {
        for p in &eval.plans {
            println!(
                "  [candidate] {} -> score={} ({}) | {}",
                p.candidate.provider_id, p.score, p.reason, p.command_preview
            );
        }
    }

    let Some(best) = best_plan(eval.plans.clone()) else {
        eprintln!("[error] no available provider found a candidate for '{clean_pkg}'");
        return Err(ExitCode::FAILURE);
    };

    let Some(cmd) = eval
        .providers
        .iter()
        .find(|p| p.id() == best.candidate.provider_id)
        .and_then(|p| p.install_command(&best.candidate.name))
    else {
        eprintln!(
            "[error] no direct installer command mapping for provider '{}'",
            best.candidate.provider_id
        );
        return Err(ExitCode::FAILURE);
    };

    if eco_prefix.is_none()
        && !dry_run
        && matches!(
            best.candidate.provider_id.as_str(),
            "npm"
                | "pip"
                | "cargo-install"
                | "gem"
                | "luarocks"
                | "snap"
                | "apt"
                | "dnf"
                | "pacman"
        )
        && !confirm_action(
            &format!(
                "Install unqualified package '{}' via '{}'?",
                clean_pkg, best.candidate.provider_id
            ),
            yes,
        )
    {
        if !json_out {
            println!("[aborted] install cancelled.");
        }
        return Ok(serde_json::json!({
            "package": clean_pkg,
            "status": "cancelled",
            "winner": best,
        }));
    }

    if !json_out {
        println!(
            "[winner] {} (score={}): {}",
            best.candidate.provider_id, best.score, best.command_preview
        );
    }

    let code = run_command(cmd, dry_run, json_out);
    if code != ExitCode::SUCCESS {
        return Err(code);
    }
    if !dry_run {
        record_installed_package(&clean_pkg, &best.candidate.provider_id);
    }

    Ok(serde_json::json!({
        "package": clean_pkg,
        "status": if dry_run { "dry_run" } else { "installed" },
        "winner": best,
        "candidates": eval.plans,
    }))
}

fn cmd_install(
    packages: &[String],
    dry_run: bool,
    yes: bool,
    json_out: bool,
    filter: &ProviderFilter,
    config: &UserConfig,
) -> ExitCode {
    let mut results = Vec::new();
    for pkg in packages {
        match cmd_install_one(pkg, dry_run, yes, json_out, filter, config) {
            Ok(val) => results.push(val),
            Err(code) => return code,
        }
    }

    if json_out {
        let out = if results.len() == 1 {
            results.into_iter().next().unwrap_or(Value::Null)
        } else {
            Value::Array(results)
        };
        println!(
            "{}",
            serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{}".to_string())
        );
    }
    ExitCode::SUCCESS
}

fn prioritized_providers_for_package(
    clean_pkg: &str,
    eco_prefix: Option<&str>,
    filter: &ProviderFilter,
) -> Vec<Box<dyn Provider>> {
    let scoped = scope_filter_for_eco(filter, eco_prefix);
    let mut providers = active_providers(&scoped);
    if eco_prefix.is_none() && filter.include.is_empty() {
        if let Some(recorded_id) = lookup_installed_provider(clean_pkg) {
            if let Some(pos) = providers.iter().position(|p| p.id() == recorded_id) {
                let preferred = providers.remove(pos);
                providers.insert(0, preferred);
            }
        }
    }
    providers
}

fn cmd_update(package: &str, dry_run: bool, json_out: bool, filter: &ProviderFilter) -> ExitCode {
    let (eco_prefix, clean_pkg) = parse_eco_prefix(package);
    let providers = prioritized_providers_for_package(&clean_pkg, eco_prefix.as_deref(), filter);

    for provider in providers {
        if !provider.is_available() {
            continue;
        }
        if let Some(cmd) = provider.update_command(&clean_pkg) {
            let code = run_command(cmd, dry_run, json_out);
            if json_out && code == ExitCode::SUCCESS {
                let payload = serde_json::json!({
                    "package": clean_pkg,
                    "provider": provider.id(),
                    "status": if dry_run { "dry_run" } else { "updated" },
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
                );
            }
            return code;
        }
    }

    eprintln!("[error] no available provider supports updating '{clean_pkg}'");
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
    if PROTECTED_PREFIXES
        .iter()
        .any(|prefix| s == *prefix || s.starts_with(&format!("{prefix}/")))
    {
        return true;
    }

    let normalized = s.replace('\\', "/").to_ascii_lowercase();
    let trimmed = normalized.strip_prefix("//?/").unwrap_or(&normalized);
    const WIN_PROTECTED: &[&str] = &[
        "c:/windows",
        "c:/program files",
        "c:/program files (x86)",
        "c:/programdata",
    ];
    if WIN_PROTECTED
        .iter()
        .any(|prefix| trimmed == *prefix || trimmed.starts_with(&format!("{prefix}/")))
    {
        return true;
    }
    if let Ok(sys_root) = env::var("SYSTEMROOT") {
        let norm_root = sys_root.replace('\\', "/").to_ascii_lowercase();
        if !norm_root.is_empty()
            && (trimmed == norm_root || trimmed.starts_with(&format!("{norm_root}/")))
        {
            return true;
        }
    }
    false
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
            #[cfg(windows)]
            {
                let backup = target_path.with_extension("exe.old");
                let _ = fs::remove_file(&backup);
                if fs::rename(&target_path, &backup).is_ok() {
                    println!(
                        "[removed] moved running binary to {} (you can delete it after exit)",
                        backup.display()
                    );
                    return ExitCode::SUCCESS;
                }
            }
            eprintln!("[error] failed to remove {}: {err}", target_path.display());
            ExitCode::FAILURE
        }
    }
}

fn cmd_rm(
    package: &str,
    dry_run: bool,
    yes: bool,
    json_out: bool,
    filter: &ProviderFilter,
) -> ExitCode {
    let (eco_prefix, clean_pkg) = parse_eco_prefix(package);
    let providers = prioritized_providers_for_package(&clean_pkg, eco_prefix.as_deref(), filter);

    for provider in providers {
        if !provider.is_available() {
            continue;
        }
        if let Some(cmd) = provider.uninstall_command(&clean_pkg) {
            if !json_out {
                println!("[plan] {:?}", cmd);
            }
            if dry_run {
                if json_out {
                    let payload = serde_json::json!({
                        "package": clean_pkg,
                        "provider": provider.id(),
                        "status": "dry_run",
                    });
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
                    );
                } else {
                    println!("[dry-run] skipped uninstall for '{clean_pkg}'");
                }
                return ExitCode::SUCCESS;
            }
            if !confirm_action(
                &format!("Remove package '{clean_pkg}' via {}?", provider.id()),
                yes,
            ) {
                if !json_out {
                    println!("[cancelled] '{clean_pkg}' was not removed.");
                }
                return ExitCode::SUCCESS;
            }
            let code = run_command(cmd, false, json_out);
            if code == ExitCode::SUCCESS {
                remove_installed_package_record(&clean_pkg);
                if json_out {
                    let payload = serde_json::json!({
                        "package": clean_pkg,
                        "provider": provider.id(),
                        "status": "removed",
                    });
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
                    );
                }
            }
            return code;
        }
    }

    eprintln!("[error] no available provider supports removing '{clean_pkg}'");
    ExitCode::FAILURE
}

fn is_safe_extra_scan_root(path: &Path) -> bool {
    if !path.is_absolute() || !is_non_symlink_dir(path) {
        return false;
    }
    let Ok(canon) = fs::canonicalize(path) else {
        return false;
    };
    if canon == Path::new("/") || canon.parent().is_none() {
        return false;
    }
    if let Some(home) = user_home_dir() {
        if let Ok(canon_home) = fs::canonicalize(home) {
            if canon == canon_home {
                return false;
            }
        }
    }
    const FORBIDDEN_ROOTS: &[&str] = &[
        "/bin",
        "/sbin",
        "/usr",
        "/etc",
        "/var",
        "/System",
        "/Library",
        "/Applications",
        "/opt",
    ];
    let s = canon.to_string_lossy();
    if FORBIDDEN_ROOTS.iter().any(|p| s == *p) {
        return false;
    }
    let normalized = s.replace('\\', "/").to_ascii_lowercase();
    let trimmed = normalized.strip_prefix("//?/").unwrap_or(&normalized);
    !matches!(
        trimmed,
        "c:/windows" | "c:/program files" | "c:/program files (x86)" | "c:/programdata"
    )
}

fn default_scan_roots(config: &UserConfig) -> Vec<ScanRoot> {
    let mut roots = Vec::new();
    if let Some(home) = user_home_dir() {
        roots.extend([
            ScanRoot {
                ecosystem: "cargo".to_string(),
                path: home.join(".cargo/registry/src"),
            },
            ScanRoot {
                ecosystem: "pip".to_string(),
                path: home.join(".cache/pip"),
            },
            ScanRoot {
                ecosystem: "pip".to_string(),
                path: home.join("Library/Caches/pip"),
            },
            ScanRoot {
                ecosystem: "uv".to_string(),
                path: home.join(".cache/uv"),
            },
            ScanRoot {
                ecosystem: "uv".to_string(),
                path: home.join("Library/Caches/uv"),
            },
            ScanRoot {
                ecosystem: "npm".to_string(),
                path: home.join(".npm/_cacache"),
            },
            ScanRoot {
                ecosystem: "bun".to_string(),
                path: home.join(".bun/install/cache"),
            },
            ScanRoot {
                ecosystem: "brew".to_string(),
                path: home.join("Library/Caches/Homebrew"),
            },
            ScanRoot {
                ecosystem: "brew".to_string(),
                path: home.join(".cache/Homebrew"),
            },
            ScanRoot {
                ecosystem: "conda".to_string(),
                path: home.join(".conda/pkgs"),
            },
            ScanRoot {
                ecosystem: "go".to_string(),
                path: home.join("go/pkg/mod"),
            },
            ScanRoot {
                ecosystem: "scoop".to_string(),
                path: home.join("scoop/cache"),
            },
        ]);
    }
    if let Some(local_app_data) = env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
    {
        roots.extend([
            ScanRoot {
                ecosystem: "pip".to_string(),
                path: local_app_data.join("pip/Cache"),
            },
            ScanRoot {
                ecosystem: "uv".to_string(),
                path: local_app_data.join("uv/cache"),
            },
            ScanRoot {
                ecosystem: "npm".to_string(),
                path: local_app_data.join("npm-cache"),
            },
        ]);
    }
    if let Some(app_data) = env::var_os("APPDATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
    {
        roots.push(ScanRoot {
            ecosystem: "npm".to_string(),
            path: app_data.join("npm-cache"),
        });
    }
    for extra in &config.extra_scan_roots {
        if is_safe_extra_scan_root(extra) {
            roots.push(ScanRoot {
                ecosystem: "custom".to_string(),
                path: extra.clone(),
            });
        } else {
            eprintln!(
                "[warn] ignoring unsafe extra_scan_root: {}",
                extra.display()
            );
        }
    }
    roots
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

#[allow(clippy::too_many_arguments)]
fn cmd_health(
    clean: bool,
    package: Option<String>,
    ecosystem: Option<String>,
    sort_by_size: bool,
    dry_run: bool,
    yes: bool,
    json_out: bool,
    config: &UserConfig,
) -> ExitCode {
    let roots = default_scan_roots(config);
    let allowed_roots: Vec<PathBuf> = roots.iter().map(|r| r.path.clone()).collect();
    let found = scan_roots(&roots);
    let groups = filter_duplicates_by_name(&find_duplicates(&found), package.as_deref());
    let groups = filter_duplicates_by_ecosystem(&groups, ecosystem.as_deref());

    struct GroupReport {
        ecosystem: String,
        name: String,
        keep: Option<PackageInstance>,
        prune: Vec<PackageInstance>,
        protected: Vec<PackageInstance>,
        reclaimable_bytes: u64,
    }

    let mut reports = Vec::new();
    let mut removable_targets: Vec<PackageInstance> = Vec::new();
    let mut total_reclaimable_bytes: u64 = 0;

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
        let mut prune = Vec::new();
        let mut protected = Vec::new();
        let mut group_bytes: u64 = 0;

        for old in removable {
            if is_shared_protected_cache(&old.path) {
                protected.push(old);
            } else {
                group_bytes = group_bytes.saturating_add(old.size_bytes);
                total_reclaimable_bytes = total_reclaimable_bytes.saturating_add(old.size_bytes);
                removable_targets.push(old.clone());
                prune.push(old);
            }
        }

        reports.push(GroupReport {
            ecosystem: group.ecosystem.clone(),
            name: group.name.clone(),
            keep,
            prune,
            protected,
            reclaimable_bytes: group_bytes,
        });
    }

    if sort_by_size {
        reports.sort_by(|a, b| {
            b.reclaimable_bytes
                .cmp(&a.reclaimable_bytes)
                .then_with(|| a.ecosystem.cmp(&b.ecosystem))
                .then_with(|| a.name.cmp(&b.name))
        });
    }

    if !json_out {
        for r in &reports {
            if let Some(k) = &r.keep {
                println!(
                    "  [keep]      {}:{} ({}) -> {}",
                    r.ecosystem,
                    r.name,
                    k.version.as_deref().unwrap_or("unknown"),
                    k.path.display()
                );
            }
            for p in &r.protected {
                println!(
                    "  [protected] {}:{} ({}) -> {} (shared/hardlink cache preserved)",
                    r.ecosystem,
                    r.name,
                    p.version.as_deref().unwrap_or("unknown"),
                    p.path.display()
                );
            }
            for old in &r.prune {
                println!(
                    "  [prune]     {}:{} ({}) [{} bytes] -> {}",
                    r.ecosystem,
                    r.name,
                    old.version.as_deref().unwrap_or("unknown"),
                    old.size_bytes,
                    old.path.display()
                );
            }
        }
        println!(
            "Found {} duplicate group(s), {} older instance(s) (~{} / {} bytes).",
            reports.len(),
            removable_targets.len(),
            format_human_bytes(total_reclaimable_bytes),
            total_reclaimable_bytes
        );
    }

    let mut deleted_count = 0usize;
    let mut reclaimed_bytes = 0u64;
    let mut errors = Vec::new();

    if clean && !removable_targets.is_empty() && !dry_run {
        let proceed = confirm_action(
            &format!(
                "Delete {} older package instance(s) and reclaim ~{} bytes?",
                removable_targets.len(),
                total_reclaimable_bytes
            ),
            yes,
        );
        if !proceed {
            if !json_out {
                println!("[aborted] cleanup cancelled.");
            }
            return ExitCode::SUCCESS;
        }
        for item in &removable_targets {
            if !is_safe_prune_target(&item.path, &allowed_roots) {
                let msg = format!("refused unsafe prune target: {}", item.path.display());
                eprintln!("[warn] {msg}");
                errors.push(msg);
                continue;
            }
            match fs::remove_dir_all(&item.path) {
                Ok(()) => {
                    deleted_count += 1;
                    reclaimed_bytes = reclaimed_bytes.saturating_add(item.size_bytes);
                }
                Err(err) => {
                    let msg = format!("failed to remove {}: {err}", item.path.display());
                    eprintln!("[error] {msg}");
                    errors.push(msg);
                }
            }
        }
        if !json_out {
            println!(
                "[cleaned] removed {} instance(s), reclaimed ~{} ({} bytes).",
                deleted_count,
                format_human_bytes(reclaimed_bytes),
                reclaimed_bytes
            );
        }
    } else if clean && dry_run && !removable_targets.is_empty() && !json_out {
        println!(
            "[dry-run] skipped removing {} older instance(s).",
            removable_targets.len()
        );
    }

    if json_out {
        let json_groups: Vec<Value> = reports
            .iter()
            .map(|r| {
                serde_json::json!({
                    "ecosystem": r.ecosystem,
                    "name": r.name,
                    "reclaimable_bytes": r.reclaimable_bytes,
                    "keep": r.keep.as_ref().map(|k| serde_json::json!({
                        "version": k.version,
                        "path": k.path,
                        "size_bytes": k.size_bytes,
                    })),
                    "prune": r.prune.iter().map(|p| serde_json::json!({
                        "version": p.version,
                        "path": p.path,
                        "size_bytes": p.size_bytes,
                    })).collect::<Vec<Value>>(),
                })
            })
            .collect();
        let payload = serde_json::json!({
            "groups": json_groups,
            "duplicate_groups": reports.len(),
            "removable_instances": removable_targets.len(),
            "reclaimable_bytes": total_reclaimable_bytes,
            "reclaimable_human": format_human_bytes(total_reclaimable_bytes),
            "cleaned": clean && !dry_run,
            "deleted_count": deleted_count,
            "reclaimed_bytes": reclaimed_bytes,
            "errors": errors,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
        );
    }

    if errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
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

fn run_command(mut cmd: Command, dry_run: bool, quiet: bool) -> ExitCode {
    if !quiet {
        println!("[plan] {:?}", cmd);
    }
    if dry_run {
        if !quiet {
            println!("[dry-run] skipped execution");
        }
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
        assert_eq!(parse_eco_prefix("fd"), (None, "fd".to_string()));
    }

    #[test]
    fn shared_caches_are_marked_protected() {
        assert!(is_shared_protected_cache(Path::new(
            "/Users/test/.cargo/registry/cache"
        )));
        assert!(is_shared_protected_cache(Path::new(
            "/Users/test/go/pkg/mod/cache"
        )));
        assert!(!is_shared_protected_cache(Path::new(
            "/Users/test/.cache/wraithpm/tmp"
        )));
    }

    #[test]
    fn validates_package_names_strictly() {
        assert!(validate_package_name("ripgrep").is_ok());
        assert!(validate_package_name("nixpkgs#ripgrep").is_ok());
        assert!(validate_package_name("@biomejs/biome@1.9.4").is_ok());
        assert!(validate_package_name("-rf").is_err());
        assert!(validate_package_name("../evil").is_err());
        assert!(validate_package_name("pkg; rm -rf /").is_err());
        assert!(validate_package_name("pkg$(whoami)").is_err());
    }

    #[test]
    fn parses_extended_user_config_and_clamps_timeout() {
        let raw = r#"{
            "disabled_providers": ["snap", "flatpak"],
            "provider_bonus": {"brew": 50},
            "probe_timeout_secs": 999,
            "aliases": {"rg": {"brew": "ripgrep"}},
            "extra_scan_roots": ["/tmp/custom-cache"]
        }"#;
        let cfg = UserConfig::from_json_str(raw);
        assert!(cfg.disabled_providers.contains("snap"));
        assert_eq!(cfg.bonus_for("brew"), 50);
        assert_eq!(cfg.probe_timeout_secs, 120);
        assert_eq!(
            cfg.aliases
                .get("rg")
                .and_then(|m| m.get("brew"))
                .map(String::as_str),
            Some("ripgrep")
        );
        assert_eq!(
            cfg.extra_scan_roots,
            vec![PathBuf::from("/tmp/custom-cache")]
        );
    }

    #[test]
    fn ledger_crud_and_atomic_write_work() {
        let dir = env::temp_dir().join(format!("wpm_ledger_test_{}", unique_suffix()));
        let _guard = TempDirGuard(dir.clone());
        let ledger = dir.join("installed.json");

        record_installed_package_at(&ledger, "ripgrep", "brew");
        assert_eq!(
            lookup_installed_provider_at(&ledger, "ripgrep").as_deref(),
            Some("brew")
        );
        remove_installed_package_record_at(&ledger, "ripgrep");
        assert!(lookup_installed_provider_at(&ledger, "ripgrep").is_none());
    }

    #[test]
    fn safe_prune_target_and_extra_scan_root_checks() {
        let dir = env::temp_dir().join(format!("wpm_prune_test_{}", unique_suffix()));
        let _guard = TempDirGuard(dir.clone());
        let root = dir.join("cache");
        let child = root.join("pkg-1.0.0");
        let outside = dir.join("outside");
        fs::create_dir_all(&child).unwrap();
        fs::create_dir_all(&outside).unwrap();

        assert!(is_safe_prune_target(&child, std::slice::from_ref(&root)));
        assert!(!is_safe_prune_target(&root, std::slice::from_ref(&root)));
        assert!(!is_safe_prune_target(&outside, std::slice::from_ref(&root)));
        assert!(!is_safe_extra_scan_root(Path::new("/")));
        assert!(!is_safe_extra_scan_root(Path::new("/usr")));
        assert!(is_safe_extra_scan_root(&root));
    }

    #[test]
    fn parses_new_cli_subcommands() {
        let cli = Cli::try_parse_from(["wpm", "search", "ripgrep", "--json"]).unwrap();
        assert!(cli.json);
        assert_eq!(
            cli.command,
            Some(Commands::Search {
                package: "ripgrep".to_string()
            })
        );

        let cli_health = Cli::try_parse_from([
            "wpm",
            "health",
            "--ecosystem",
            "cargo",
            "--sort-by-size",
            "--clean",
            "--dry-run",
        ])
        .unwrap();
        assert!(matches!(
            cli_health.command,
            Some(Commands::Health {
                clean: true,
                ecosystem: Some(_),
                sort_by_size: true,
                dry_run: true,
                ..
            })
        ));

        assert!(completion_script(CompletionShell::Zsh).contains("#compdef wpm"));
        assert!(completion_script(CompletionShell::Bash).contains("_wpm"));
        assert!(completion_script(CompletionShell::Fish).contains("complete -c wpm"));
        assert!(
            completion_script(CompletionShell::PowerShell).contains("Register-ArgumentCompleter")
        );
    }

    #[test]
    fn windows_protected_paths_and_caches_are_detected() {
        assert!(is_protected_system_bin(Path::new(
            r"C:\Windows\System32\wpm.exe"
        )));
        assert!(is_protected_system_bin(Path::new(
            r"C:\Program Files\wraithpm\wpm.exe"
        )));
        assert!(is_shared_protected_cache(Path::new(
            r"C:\Users\dev\.cargo\registry\cache"
        )));
        assert!(is_shared_protected_cache(Path::new(
            r"C:\Users\dev\AppData\Local\uv\cache\wheels"
        )));
    }
}
