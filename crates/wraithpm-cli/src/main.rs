use clap::{Parser, Subcommand};
use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use wraithpm_core::{InstallPlan, Provider};
use wraithpm_providers::default_providers;
use wraithpm_scan::{
    dir_size, find_duplicates, partition_duplicates, scan_roots, PackageInstance, ScanRoot,
};

const DEFAULT_REPO: &str = "hchunhei81-cyber/wraithpm";

#[derive(Parser, Debug, PartialEq, Eq)]
#[command(
    name = "wpm",
    version,
    about = "WraithPM multi-ecosystem package router and health tool",
    disable_help_flag = false
)]
struct Cli {
    /// Install a package
    #[arg(short = 'I', long = "install", value_name = "PACKAGE")]
    install_pkg: Option<String>,

    /// Update a package
    #[arg(short = 'U', long = "update", value_name = "PACKAGE")]
    update_pkg: Option<String>,

    /// Restrict routing to comma-separated provider IDs (e.g. brew,cargo-binstall)
    #[arg(long = "provider", value_delimiter = ',')]
    providers: Vec<String>,

    /// Exclude comma-separated provider IDs (e.g. pip)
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

        /// Preview actions without executing commands
        #[arg(long = "dry-run")]
        dry_run: bool,
    },

    /// Update a package
    Update {
        package: String,

        /// Preview actions without executing commands
        #[arg(long = "dry-run")]
        dry_run: bool,
    },

    /// Remove / uninstall a package
    Rm {
        package: String,

        /// Preview actions without executing commands
        #[arg(long = "dry-run")]
        dry_run: bool,

        /// Skip confirmation prompts
        #[arg(short = 'y', long = "yes")]
        yes: bool,
    },

    /// Scan duplicate packages and optionally remove older versions
    Health {
        /// Actually remove older duplicate directories
        #[arg(long = "clean")]
        clean: bool,

        /// Preview actions without deleting files
        #[arg(long = "dry-run")]
        dry_run: bool,

        /// Skip confirmation prompts
        #[arg(short = 'y', long = "yes")]
        yes: bool,
    },

    /// Check GitHub Releases for a newer wpm version
    CheckUpdate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProviderFilter {
    include: HashSet<String>,
    exclude: HashSet<String>,
}

impl ProviderFilter {
    fn new(include: Vec<String>, exclude: Vec<String>) -> Self {
        Self {
            include: include
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            exclude: exclude
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect(),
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
    let filter = ProviderFilter::new(cli.providers, cli.exclude);

    if let Some(pkg) = cli.install_pkg {
        auto_check_update_quiet();
        return cmd_install(&pkg, cli.dry_run, &filter);
    }

    if let Some(pkg) = cli.update_pkg {
        return cmd_update(&pkg, cli.dry_run, &filter);
    }

    match cli.command {
        Some(Commands::Install { package, dry_run }) => {
            auto_check_update_quiet();
            cmd_install(&package, cli.dry_run || dry_run, &filter)
        }
        Some(Commands::Update { package, dry_run }) => {
            cmd_update(&package, cli.dry_run || dry_run, &filter)
        }
        Some(Commands::Rm {
            package,
            dry_run,
            yes,
        }) => cmd_rm(&package, cli.dry_run || dry_run, cli.yes || yes, &filter),
        Some(Commands::Health {
            clean,
            dry_run,
            yes,
        }) => cmd_health(clean, cli.dry_run || dry_run, cli.yes || yes),
        Some(Commands::CheckUpdate) => cmd_check_update(),
        None => {
            println!("No action specified. Use -I <pkg>, -U <pkg>, rm <pkg>, health, check-update, or -h for help.");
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
            "-fsSL",
            "--max-time",
            "4",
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
                "[update] newer wpm release available: {latest} (current v{current}) via https://github.com/{repo}/releases"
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

fn select_best_plan(package: &str, filter: &ProviderFilter) -> Option<InstallPlan> {
    let mut plans: Vec<InstallPlan> = Vec::new();

    for provider in active_providers(filter) {
        if !provider.is_available() {
            continue;
        }
        if let Ok(Some(candidate)) = provider.probe(package) {
            if let Ok(plan) = provider.plan(&candidate) {
                plans.push(plan);
            }
        }
    }

    plans.sort_by_key(|p| std::cmp::Reverse(p.score));
    for p in &plans {
        println!(
            "  [candidate] {} -> score={} ({}) | {}",
            p.candidate.provider_id, p.score, p.reason, p.command_preview
        );
    }

    plans.into_iter().next()
}

fn cmd_install(package: &str, dry_run: bool, filter: &ProviderFilter) -> ExitCode {
    let Some(best) = select_best_plan(package, filter) else {
        eprintln!("[error] no available provider found a candidate for '{package}'");
        return ExitCode::FAILURE;
    };

    println!(
        "[winner] {} (score={}): {}",
        best.candidate.provider_id, best.score, best.command_preview
    );

    if dry_run {
        println!("[dry-run] skipped execution");
        return ExitCode::SUCCESS;
    }

    let mut cmd = Command::new("sh");
    cmd.args(["-c", &best.command_preview]);
    run_command(cmd, false)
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

fn cmd_health(clean: bool, dry_run: bool, yes: bool) -> ExitCode {
    let roots = default_scan_roots();
    let found = scan_roots(&roots);
    let groups = find_duplicates(&found);

    let mut removable_targets: Vec<PackageInstance> = Vec::new();
    let mut reclaimable_bytes: u64 = 0;

    for group in &groups {
        let instances: Vec<PackageInstance> = group
            .instances
            .iter()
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
    fn provider_filter_include_and_exclude() {
        let filter = ProviderFilter::new(
            vec!["brew".to_string(), "pip".to_string()],
            vec!["pip".to_string()],
        );
        assert!(filter.allows("brew"));
        assert!(!filter.allows("pip"));
        assert!(!filter.allows("npm"));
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

        let rm_parsed = Cli::try_parse_from(["wpm", "rm", "fd", "--dry-run", "-y"]).unwrap();
        assert_eq!(
            rm_parsed.command,
            Some(Commands::Rm {
                package: "fd".to_string(),
                dry_run: true,
                yes: true,
            })
        );
    }

    #[test]
    fn compares_semver_and_extracts_tag() {
        assert!(is_newer_version("v0.2.0", "0.1.0"));
        assert!(!is_newer_version("v0.1.0", "0.1.0"));
        assert!(!is_newer_version("v0.0.9", "0.1.0"));

        let sample = r#"{"id":1,"tag_name":"v0.1.0","name":"Release v0.1.0"}"#;
        assert_eq!(extract_tag_name(sample).as_deref(), Some("v0.1.0"));
    }
}
