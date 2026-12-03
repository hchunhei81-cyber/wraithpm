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
    dir_size, find_duplicates, partition_duplicates, scan_roots, PackageInstance, ScanRoot,
};

const DEFAULT_REPO: &str = "hchunhei81-cyber/wraithpm";
static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Parser, Debug, PartialEq, Eq)]
#[command(
    name = "wpm",
    version,
    about = "Multi-ecosystem package router and cache health tool",
    disable_help_flag = false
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

        #[arg(long = "dry-run")]
        dry_run: bool,

        #[arg(short = 'y', long = "yes")]
        yes: bool,
    },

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

fn validate_package_name(name: &str) -> Result<(), &'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Err("invalid package name length");
    }
    if trimmed.starts_with('-') {
        return Err("package name must not start with '-'");
    }
    if trimmed.split('/').any(|seg| seg == "..") {
        return Err("package name must not contain '..' path segments");
    }
    let valid = trimmed.chars().all(|c| {
        c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '@' | '+' | ':')
    });
    if !valid {
        return Err("package name contains disallowed characters");
    }
    Ok(())
}

fn unique_suffix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{}_{}_{}", std::process::id(), nanos, seq)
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

        let mut disabled_providers = HashSet::new();
        if let Some(arr) = val.get("disabled_providers").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(id) = item.as_str() {
                    let trimmed = id.trim();
                    if !trimmed.is_empty() {
                        disabled_providers.insert(trimmed.to_string());
                    }
                }
            }
        }

        let mut provider_bonus = HashMap::new();
        if let Some(obj) = val.get("provider_bonus").and_then(|v| v.as_object()) {
            for (k, v) in obj {
                if let Some(delta) = v.as_i64() {
                    let key = k.trim();
                    if !key.is_empty() {
                        provider_bonus.insert(key.to_string(), delta);
                    }
                }
            }
        }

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
        match fs::read_to_string(cfg_path) {
            Ok(content) => Self::from_json_str(&content),
            Err(_) => Self::default(),
        }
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
        let mut merged_exclude: HashSet<String> = exclude
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        merged_exclude.extend(config.disabled_providers.iter().cloned());

        Self {
            include: include
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            exclude: merged_exclude,
        }
    }

    fn allows(&self, provider_id: &str) -> bool {
        let allowed_by_include = self.include.is_empty() || self.include.contains(provider_id);
        let blocked_by_exclude = self.exclude.contains(provider_id);
        allowed_by_include && !blocked_by_exclude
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

    if let Some(pkg) = cli.install_pkg {
        if let Err(msg) = validate_package_name(&pkg) {
            eprintln!("[error] {msg}: '{pkg}'");
            return ExitCode::FAILURE;
        }
        auto_check_update_quiet();
        return cmd_install(&pkg, cli.dry_run, &filter, &config);
    }

    if let Some(pkg) = cli.update_pkg {
        if let Err(msg) = validate_package_name(&pkg) {
            eprintln!("[error] {msg}: '{pkg}'");
            return ExitCode::FAILURE;
        }
        return cmd_update(&pkg, cli.dry_run, &filter);
    }

    match cli.command {
        Some(Commands::Install { package, dry_run }) => {
            if let Err(msg) = validate_package_name(&package) {
                eprintln!("[error] {msg}: '{package}'");
                return ExitCode::FAILURE;
            }
            auto_check_update_quiet();
            cmd_install(&package, cli.dry_run || dry_run, &filter, &config)
        }
        Some(Commands::Update { package, dry_run }) => {
            if let Err(msg) = validate_package_name(&package) {
                eprintln!("[error] {msg}: '{package}'");
                return ExitCode::FAILURE;
            }
            cmd_update(&package, cli.dry_run || dry_run, &filter)
        }
        Some(Commands::Rm {
            package,
            self_pkg,
            dry_run,
            yes,
        }) => {
            let is_self = self_pkg
                || package
                    .as_deref()
                    .map(|p| p.eq_ignore_ascii_case("--self"))
                    .unwrap_or(false);
            if is_self {
                return cmd_rm_self(cli.dry_run || dry_run, cli.yes || yes);
            }
            let Some(pkg) = package else {
                eprintln!("[error] missing <PACKAGE>; pass a package name or --self");
                return ExitCode::FAILURE;
            };
            if let Err(msg) = validate_package_name(&pkg) {
                eprintln!("[error] {msg}: '{pkg}'");
                return ExitCode::FAILURE;
            }
            cmd_rm(&pkg, cli.dry_run || dry_run, cli.yes || yes, &filter)
        }
        Some(Commands::Health {
            clean,
            dry_run,
            yes,
        }) => cmd_health(clean, cli.dry_run || dry_run, cli.yes || yes),
        Some(Commands::CheckUpdate) => cmd_check_update(),
        Some(Commands::SelfUpdate { dry_run, yes }) => {
            cmd_self_update(cli.dry_run || dry_run, cli.yes || yes)
        }
        None => {
            println!("Usage: wpm -I <pkg> | -U <pkg> | rm <pkg> | health | check-update | self-update");
            ExitCode::SUCCESS
        }
    }
}

fn build_install_command(provider_id: &str, package: &str) -> Option<Command> {
    let cmd = match provider_id {
        "cargo-binstall" => {
            let mut c = Command::new("cargo");
            c.args(["binstall", "--no-confirm", "--disable-strategies", "compile", package]);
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
            let bin = if Command::new("pip3")
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                "pip3"
            } else {
                "pip"
            };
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
    let needle = "\"tag_name\"";
    let pos = json_body.find(needle)?;
    let after_key = &json_body[pos + needle.len()..];
    let colon_pos = after_key.find(':')?;
    let after_colon = after_key[colon_pos + 1..].trim_start();
    let rest = after_colon.strip_prefix('"')?;
    let end_quote = rest.find('"')?;
    let tag = rest[..end_quote].trim();
    if tag.is_empty() {
        None
    } else {
        Some(tag.to_string())
    }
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
    let repo = env::var("WRAITHPM_REPO").unwrap_or_else(|_| DEFAULT_REPO.to_string());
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
    let repo = env::var("WRAITHPM_REPO").unwrap_or_else(|_| DEFAULT_REPO.to_string());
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
        return Some(custom);
    }
    env::current_exe().ok()
}

fn cmd_self_update(dry_run: bool, yes: bool) -> ExitCode {
    let repo = env::var("WRAITHPM_REPO").unwrap_or_else(|_| DEFAULT_REPO.to_string());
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

    let archive_path = stage_dir.join(&archive_name);
    let sha_path = stage_dir.join(&sha_name);

    let dl_archive = Command::new("curl")
        .args(["--proto", "=https", "--tlsv1.2", "-fsSL", "--max-time", "30", "-o"])
        .arg(&archive_path)
        .arg(&archive_url)
        .status();
    let dl_sha = Command::new("curl")
        .args(["--proto", "=https", "--tlsv1.2", "-fsSL", "--max-time", "15", "-o"])
        .arg(&sha_path)
        .arg(&sha_url)
        .status();

    if !matches!(dl_archive, Ok(s) if s.success()) || !matches!(dl_sha, Ok(s) if s.success()) {
        eprintln!("[error] failed to download release archive or checksum.");
        let _ = fs::remove_dir_all(&stage_dir);
        return ExitCode::FAILURE;
    }

    let sha_raw = fs::read_to_string(&sha_path).unwrap_or_default();
    let Some(expected_hash) = parse_expected_sha256(&sha_raw) else {
        eprintln!("[error] invalid sha256 checksum file.");
        let _ = fs::remove_dir_all(&stage_dir);
        return ExitCode::FAILURE;
    };

    let Some(actual_hash) = compute_sha256_hex(&archive_path) else {
        eprintln!("[error] failed to compute sha256 for downloaded archive.");
        let _ = fs::remove_dir_all(&stage_dir);
        return ExitCode::FAILURE;
    };

    if actual_hash != expected_hash {
        eprintln!("[error] sha256 mismatch: expected {expected_hash}, got {actual_hash}");
        let _ = fs::remove_dir_all(&stage_dir);
        return ExitCode::FAILURE;
    }

    let extract_status = Command::new("tar")
        .args(["-xzf"])
        .arg(&archive_path)
        .arg("-C")
        .arg(&stage_dir)
        .status();
    if !matches!(extract_status, Ok(s) if s.success()) {
        eprintln!("[error] failed to extract release archive.");
        let _ = fs::remove_dir_all(&stage_dir);
        return ExitCode::FAILURE;
    }

    let extracted_bin = stage_dir.join("wpm");
    if !extracted_bin.exists() {
        eprintln!("[error] extracted archive did not contain 'wpm' binary.");
        let _ = fs::remove_dir_all(&stage_dir);
        return ExitCode::FAILURE;
    }

    if let Some(parent) = dest_bin.parent() {
        let _ = fs::create_dir_all(parent);
    }

    let staged_target = dest_bin.with_extension(format!("tmp_{suffix}"));
    if let Err(err) = fs::copy(&extracted_bin, &staged_target) {
        eprintln!("[error] failed to stage new binary: {err}");
        let _ = fs::remove_dir_all(&stage_dir);
        return ExitCode::FAILURE;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&staged_target, fs::Permissions::from_mode(0o755));
    }

    if let Err(err) = fs::rename(&staged_target, &dest_bin) {
        eprintln!("[error] failed to replace binary at {}: {err}", dest_bin.display());
        let _ = fs::remove_file(&staged_target);
        let _ = fs::remove_dir_all(&stage_dir);
        return ExitCode::FAILURE;
    }

    let _ = fs::remove_dir_all(&stage_dir);
    println!("[updated] wpm {latest_tag} installed to {}", dest_bin.display());
    ExitCode::SUCCESS
}

fn select_best_plan(
    package: &str,
    filter: &ProviderFilter,
    config: &UserConfig,
) -> Option<InstallPlan> {
    let mut plans: Vec<InstallPlan> = Vec::new();

    for provider in active_providers(filter) {
        if !provider.is_available() {
            continue;
        }
        if let Ok(Some(candidate)) = provider.probe(package) {
            if let Ok(mut plan) = provider.plan(&candidate) {
                let bonus = config.bonus_for(provider.id());
                if bonus != 0 {
                    plan.score = plan.score.saturating_add(bonus);
                    plan.reason = format!("{} (config bonus {bonus:+})", plan.reason);
                }
                plans.push(plan);
            }
        }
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
    let Some(best) = select_best_plan(package, filter, config) else {
        eprintln!("[error] no available provider found a candidate for '{package}'");
        return ExitCode::FAILURE;
    };

    let Some(cmd) = build_install_command(&best.candidate.provider_id, &best.candidate.name) else {
        eprintln!(
            "[error] no direct installer command mapping for provider '{}'",
            best.candidate.provider_id
        );
        return ExitCode::FAILURE;
    };

    println!(
        "[winner] {} (score={}): {}",
        best.candidate.provider_id, best.score, best.command_preview
    );

    run_command(cmd, dry_run)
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
    let Some(exe_path) = env::current_exe().ok() else {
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
            eprintln!(
                "[error] failed to remove {}: {err}",
                target_path.display()
            );
            ExitCode::FAILURE
        }
    }
}

fn cmd_rm(package: &str, dry_run: bool, yes: bool, filter: &ProviderFilter) -> ExitCode {
    for provider in active_providers(filter) {
        if !provider.is_available() {
            continue;
        }
        if let Some(mut cmd) = provider.uninstall_command(package) {
            println!("[plan] {:?}", cmd);
            if dry_run {
                println!("[dry-run] skipped uninstall for '{package}'");
                return ExitCode::SUCCESS;
            }
            if !confirm_action(&format!("Remove package '{package}' via {}?", provider.id()), yes)
            {
                println!("[cancelled] '{package}' was not removed.");
                return ExitCode::SUCCESS;
            }
            return match cmd.status() {
                Ok(status) if status.success() => ExitCode::SUCCESS,
                Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
                Err(err) => {
                    eprintln!("[error] failed to execute uninstall: {err}");
                    ExitCode::FAILURE
                }
            };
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

fn is_safe_prune_target(target: &Path, allowed_roots: &[PathBuf]) -> bool {
    let Ok(meta) = fs::symlink_metadata(target) else {
        return false;
    };
    if meta.file_type().is_symlink() || !meta.is_dir() {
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

fn cmd_health(clean: bool, dry_run: bool, yes: bool) -> ExitCode {
    let roots = default_scan_roots();
    let allowed_roots: Vec<PathBuf> = roots.iter().map(|r| r.path.clone()).collect();
    let found = scan_roots(&roots);
    let groups = find_duplicates(&found);

    let mut removable_targets: Vec<PackageInstance> = Vec::new();
    let mut reclaimable_bytes: u64 = 0;

    for group in &groups {
        let instances: Vec<PackageInstance> = group
            .instances
            .iter()
            .filter(|pkg| {
                fs::symlink_metadata(&pkg.path)
                    .map(|m| !m.file_type().is_symlink())
                    .unwrap_or(false)
            })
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
        "Found {} duplicate group(s), {} older instance(s) (~{} bytes).",
        groups.len(),
        removable_targets.len(),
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
        println!("[cancelled] cleanup aborted.");
        return ExitCode::SUCCESS;
    }

    let mut freed_bytes: u64 = 0;
    let mut failures: usize = 0;

    for target in removable_targets {
        if !is_safe_prune_target(&target.path, &allowed_roots) {
            failures += 1;
            eprintln!(
                "[warn] skipped unsafe prune target outside allowed roots: {}",
                target.path.display()
            );
            continue;
        }
        match fs::remove_dir_all(&target.path) {
            Ok(()) => {
                freed_bytes = freed_bytes.saturating_add(target.size_bytes);
            }
            Err(err) => {
                failures += 1;
                eprintln!("[warn] failed to remove {}: {err}", target.path.display());
            }
        }
    }

    println!("Reclaimed ~{freed_bytes} bytes ({failures} error(s)).");
    if failures > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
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
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_package_names() {
        assert!(validate_package_name("ripgrep").is_ok());
        assert!(validate_package_name("github.com/junegunn/fzf@latest").is_ok());
        assert!(validate_package_name("").is_err());
        assert!(validate_package_name("--help").is_err());
        assert!(validate_package_name("foo;rm -rf /").is_err());
        assert!(validate_package_name("../escape").is_err());
    }

    #[test]
    fn builds_direct_command_without_shell() {
        let cmd = build_install_command("brew", "ripgrep").unwrap();
        assert_eq!(cmd.get_program(), "brew");
        let args: Vec<&str> = cmd.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(args, vec!["install", "ripgrep"]);
    }

    #[test]
    fn provider_filter_merges_config_disabled_providers() {
        let cfg = UserConfig::from_json_str(
            r#"{"disabled_providers":["cargo-install"],"provider_bonus":{"brew":25}}"#,
        );
        let filter = ProviderFilter::new(Vec::new(), vec!["pip".to_string()], &cfg);
        assert!(filter.allows("brew"));
        assert!(!filter.allows("pip"));
        assert!(!filter.allows("cargo-install"));
        assert_eq!(cfg.bonus_for("brew"), 25);
        assert_eq!(cfg.bonus_for("npm"), 0);
    }

    #[test]
    fn parses_trailing_flags_on_subcommands() {
        let parsed = Cli::try_parse_from(["wpm", "health", "--clean", "--dry-run", "-y"]).unwrap();
        assert_eq!(
            parsed.command,
            Some(Commands::Health {
                clean: true,
                dry_run: true,
                yes: true,
            })
        );

        let su_parsed = Cli::try_parse_from(["wpm", "self-update", "--dry-run", "-y"]).unwrap();
        assert_eq!(
            su_parsed.command,
            Some(Commands::SelfUpdate {
                dry_run: true,
                yes: true,
            })
        );

        let rm_self_parsed =
            Cli::try_parse_from(["wpm", "rm", "--self", "--dry-run", "-y"]).unwrap();
        assert_eq!(
            rm_self_parsed.command,
            Some(Commands::Rm {
                package: None,
                self_pkg: true,
                dry_run: true,
                yes: true,
            })
        );
    }

    #[test]
    fn compares_semver_and_parses_sha256() {
        assert!(is_newer_version("v0.2.0", "0.1.2"));
        assert!(!is_newer_version("v0.1.2", "0.1.2"));
        assert!(!is_newer_version("v0.1.1", "0.1.2"));

        let hash = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert_eq!(
            parse_expected_sha256(&format!("{hash}  wraithpm-v0.1.2-aarch64-apple-darwin.tar.gz\n")),
            Some(hash.to_string())
        );
    }
}
