use clap::{Parser, Subcommand};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use wraithpm_core::InstallPlan;
use wraithpm_providers::default_providers;

#[derive(Debug, Clone, PartialEq, Eq)]
struct ScannedPackage {
    name: String,
    version: Option<String>,
    path: PathBuf,
    size_bytes: u64,
}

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
    Install { package: String },

    /// Update a package
    Update { package: String },

    /// Remove / uninstall a package
    Rm { package: String },

    /// Scan duplicate packages and optionally remove older versions
    Health {
        /// Actually remove older duplicate directories
        #[arg(long = "clean")]
        clean: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    dispatch(cli)
}

fn dispatch(cli: Cli) -> ExitCode {
    if let Some(pkg) = cli.install_pkg {
        return cmd_install(&pkg, cli.dry_run);
    }

    if let Some(pkg) = cli.update_pkg {
        return cmd_update(&pkg, cli.dry_run);
    }

    match cli.command {
        Some(Commands::Install { package }) => cmd_install(&package, cli.dry_run),
        Some(Commands::Update { package }) => cmd_update(&package, cli.dry_run),
        Some(Commands::Rm { package }) => cmd_rm(&package, cli.dry_run, cli.yes),
        Some(Commands::Health { clean }) => cmd_health(clean, cli.dry_run, cli.yes),
        None => {
            println!("No action specified. Use -I <pkg>, -U <pkg>, rm <pkg>, health, or -h for help.");
            ExitCode::SUCCESS
        }
    }
}

fn select_best_plan(package: &str) -> Option<InstallPlan> {
    let mut plans: Vec<InstallPlan> = Vec::new();

    for provider in default_providers() {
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

fn cmd_install(package: &str, dry_run: bool) -> ExitCode {
    let Some(best) = select_best_plan(package) else {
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

fn cmd_update(package: &str, dry_run: bool) -> ExitCode {
    for provider in default_providers() {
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

fn cmd_rm(package: &str, dry_run: bool, yes: bool) -> ExitCode {
    for provider in default_providers() {
        if !provider.is_available() {
            continue;
        }
        if let Some(mut cmd) = provider.uninstall_command(package) {
            println!("[plan] {:?}", cmd);
            if dry_run {
                println!("[dry-run] skipped uninstall for '{package}'");
                return ExitCode::SUCCESS;
            }
            if !confirm_action(&format!("Remove package '{package}' via {}?", provider.id()), yes) {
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

fn parse_version_parts(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u64>().ok())
        .collect()
}

fn compare_newest_first(a: &ScannedPackage, b: &ScannedPackage) -> Ordering {
    match (&a.version, &b.version) {
        (Some(va), Some(vb)) => {
            let pa = parse_version_parts(va);
            let pb = parse_version_parts(vb);
            pb.cmp(&pa).then_with(|| vb.cmp(va))
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => {
            let ma = fs::metadata(&a.path).and_then(|m| m.modified()).ok();
            let mb = fs::metadata(&b.path).and_then(|m| m.modified()).ok();
            mb.cmp(&ma).then_with(|| a.path.cmp(&b.path))
        }
    }
}

fn collect_reclaimable_duplicates(entries: Vec<ScannedPackage>) -> Vec<ScannedPackage> {
    let mut grouped: HashMap<String, Vec<ScannedPackage>> = HashMap::new();
    for item in entries {
        grouped.entry(item.name.clone()).or_default().push(item);
    }

    let mut reclaimable = Vec::new();
    for (_name, mut group) in grouped {
        if group.len() <= 1 {
            continue;
        }
        group.sort_by(compare_newest_first);
        // Keep group[0] (newest), mark the rest as reclaimable duplicates.
        reclaimable.extend(group.into_iter().skip(1));
    }

    reclaimable
}

fn scan_installed_packages() -> Vec<ScannedPackage> {
    // Hook wraithpm_scan here when ready; returns empty when no scan entries are wired yet.
    Vec::new()
}

fn cmd_health(clean: bool, dry_run: bool, yes: bool) -> ExitCode {
    let scanned = scan_installed_packages();
    let candidates = collect_reclaimable_duplicates(scanned);
    let total_bytes: u64 = candidates.iter().map(|p| p.size_bytes).sum();

    println!(
        "Found {} reclaimable duplicate directory(ies) (~{} bytes).",
        candidates.len(),
        total_bytes
    );

    if candidates.is_empty() {
        return ExitCode::SUCCESS;
    }

    for item in &candidates {
        println!(
            "  {} (v{}) -> {} ({} bytes)",
            item.name,
            item.version.as_deref().unwrap_or("unknown"),
            item.path.display(),
            item.size_bytes
        );
    }

    if !clean || dry_run {
        println!("[dry-run] no files removed. Pass --clean to remove older duplicates.");
        return ExitCode::SUCCESS;
    }

    if !confirm_action("Delete all listed older duplicate directories?", yes) {
        println!("[cancelled] no files removed.");
        return ExitCode::SUCCESS;
    }

    let mut reclaimed: u64 = 0;
    for item in candidates {
        match remove_dir_safely(&item.path) {
            Ok(()) => {
                reclaimed = reclaimed.saturating_add(item.size_bytes);
                println!("[removed] {}", item.path.display());
            }
            Err(err) => {
                eprintln!("[error] failed to remove {}: {}", item.path.display(), err);
                return ExitCode::FAILURE;
            }
        }
    }

    println!("Reclaimed ~{} bytes.", reclaimed);
    ExitCode::SUCCESS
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

fn confirm_action(prompt: &str, assume_yes: bool) -> bool {
    if assume_yes {
        return true;
    }
    print!("{prompt} [y/N]: ");
    if io::stdout().flush().is_err() {
        return false;
    }
    let mut input = String::new();
    if io::stdin().read_line(&mut input).is_err() {
        return false;
    }
    matches!(input.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn remove_dir_safely(path: &Path) -> io::Result<()> {
    if path.as_os_str().is_empty() || path == Path::new("/") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "refusing to remove unsafe root path",
        ));
    }
    fs::remove_dir_all(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_short_install_and_update_flags() {
        let install_cli = Cli::try_parse_from(["wpm", "-I", "bun", "--dry-run"]).unwrap();
        assert_eq!(
            install_cli,
            Cli {
                install_pkg: Some("bun".to_string()),
                update_pkg: None,
                dry_run: true,
                yes: false,
                command: None,
            }
        );

        let update_cli = Cli::try_parse_from(["wpm", "-U", "ripgrep"]).unwrap();
        assert_eq!(
            update_cli,
            Cli {
                install_pkg: None,
                update_pkg: Some("ripgrep".to_string()),
                dry_run: false,
                yes: false,
                command: None,
            }
        );
    }

    #[test]
    fn parses_rm_and_health_subcommands() {
        let rm_cli = Cli::try_parse_from(["wpm", "-y", "rm", "fd"]).unwrap();
        assert_eq!(
            rm_cli.command,
            Some(Commands::Rm {
                package: "fd".to_string()
            })
        );
        assert!(rm_cli.yes);

        let health_cli = Cli::try_parse_from(["wpm", "-y", "health", "--clean"]).unwrap();
        assert_eq!(
            health_cli.command,
            Some(Commands::Health { clean: true })
        );
        assert!(health_cli.yes);
    }

    #[test]
    fn keeps_newest_duplicate_and_marks_older_reclaimable() {
        let entries = vec![
            ScannedPackage {
                name: "ripgrep".to_string(),
                version: Some("13.0.0".to_string()),
                path: PathBuf::from("/tmp/rg-13"),
                size_bytes: 4_000,
            },
            ScannedPackage {
                name: "ripgrep".to_string(),
                version: Some("14.1.0".to_string()),
                path: PathBuf::from("/tmp/rg-14"),
                size_bytes: 5_000,
            },
            ScannedPackage {
                name: "fd".to_string(),
                version: Some("9.0.0".to_string()),
                path: PathBuf::from("/tmp/fd-9"),
                size_bytes: 2_000,
            },
        ];

        let reclaimable = collect_reclaimable_duplicates(entries);
        assert_eq!(reclaimable.len(), 1);
        assert_eq!(reclaimable[0].version.as_deref(), Some("13.0.0"));
        assert_eq!(reclaimable[0].path, PathBuf::from("/tmp/rg-13"));
    }
}
