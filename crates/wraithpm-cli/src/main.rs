use std::collections::HashMap;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::thread;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use wraithpm_scan::{default_roots, dir_size, find_duplicates, scan_roots};

#[derive(Parser)]
#[command(
    name = "wpm",
    version,
    about = "WraithPM — a ghost proxy over every package manager"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Smart-routed package installation
    Install { name: String },
    /// Global package health check
    Health {
        /// Report issues only without removing files
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        dry_run: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Install { name } => cmd_install(&name),
        Commands::Health { dry_run } => cmd_health(dry_run),
    }
}

fn cmd_install(name: &str) -> Result<()> {
    let providers = wraithpm_providers::all();
    let mut out = BufWriter::new(io::stdout().lock());

    writeln!(
        out,
        "[probe] looking for `{name}` across {} providers",
        providers.len()
    )?;
    out.flush()?;

    // Probe and plan across all available providers concurrently using scoped threads
    let mut plans = thread::scope(|s| {
        let handles: Vec<_> = providers
            .iter()
            .filter(|p| p.is_available())
            .map(|p| {
                s.spawn(move || {
                    let cand = p.probe(name)?;
                    p.plan(&cand)
                })
            })
            .collect();

        handles
            .into_iter()
            .filter_map(|h| h.join().ok().flatten())
            .collect::<Vec<_>>()
    });

    if plans.is_empty() {
        anyhow::bail!("no provider could install `{name}`");
    }

    // Pre-compute scores once so they aren't recalculated during ranking/printing
    let mut scored_plans: Vec<_> = plans
        .drain(..)
        .map(|plan| {
            let score = wraithpm_router::score(&plan.candidate);
            (score, plan)
        })
        .collect();

    // Re-rank using the existing router logic while preserving pre-computed scores
    let ranked = wraithpm_router::rank(scored_plans.iter().map(|(_, p)| p.clone()).collect());

    let score_map: HashMap<_, _> = scored_plans
        .drain(..)
        .map(|(score, p)| (p.provider_id, score))
        .collect();

    for plan in &ranked {
        let score = score_map
            .get(&plan.provider_id)
            .copied()
            .unwrap_or_else(|| wraithpm_router::score(&plan.candidate));

        writeln!(
            out,
            "  score={score:>5}  {:<14}  {:<10}  deps={}",
            plan.provider_id, plan.candidate.artifact, plan.candidate.dependency_count,
        )?;
    }

    let best = ranked
        .first()
        .context("ranked plans unexpectedly empty")?;

    writeln!(out, "\n[plan]   {}", best.command_line())?;
    writeln!(out, "[reason] {}", best.reason)?;
    out.flush()?;

    let provider = providers
        .iter()
        .find(|p| p.id() == best.provider_id)
        .with_context(|| format!("provider `{}` disappeared", best.provider_id))?;

    provider.execute(best)?;

    writeln!(out, "\n[done] installed `{name}` via {}", best.provider_id)?;
    out.flush()?;
    Ok(())
}

fn cmd_health(dry_run: bool) -> Result<()> {
    let home = home_dir()?;
    let roots = default_roots(&home);
    let mut out = BufWriter::new(io::stdout().lock());

    writeln!(out, "[scan] {} roots, parallel", roots.len())?;
    for r in &roots {
        writeln!(out, "  - {:<6} {}", r.ecosystem, r.path.display())?;
    }
    out.flush()?;

    let pkgs = scan_roots(&roots);
    writeln!(out, "[scan] found {} package instances", pkgs.len())?;

    let dups = find_duplicates(&pkgs);
    if dups.is_empty() {
        writeln!(out, "[ok] no duplicates")?;
        out.flush()?;
        return Ok(());
    }

    writeln!(out, "[duplicates] {} groups", dups.len())?;

    // Compute directory sizes concurrently across all duplicate instances
    let sizes: Vec<Vec<u64>> = thread::scope(|s| {
        let group_handles: Vec<_> = dups
            .iter()
            .map(|g| {
                s.spawn(move || {
                    g.instances
                        .iter()
                        .map(|inst| dir_size(&inst.path))
                        .collect::<Vec<_>>()
                })
            })
            .collect();

        group_handles
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .collect()
    });

    let mut total: u64 = 0;
    for (g, group_sizes) in dups.iter().zip(sizes.iter()) {
        writeln!(out, "\n  {:<24} ({} instances)", g.name, g.instances.len())?;
        for (inst, &size) in g.instances.iter().zip(group_sizes.iter()) {
            total = total.saturating_add(size);
            writeln!(
                out,
                "    {:<6} {:<14} {}",
                inst.ecosystem,
                inst.version.as_deref().unwrap_or("?"),
                inst.path.display()
            )?;
        }
    }

    writeln!(
        out,
        "\n[total] ~{:.1} MiB reclaimable",
        total as f64 / 1_048_576.0
    )?;

    if dry_run {
        writeln!(out, "[dry-run] no files removed. (clean mode is next TODO)")?;
    }

    out.flush()?;
    Ok(())
}

fn home_dir() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .context("neither HOME nor USERPROFILE environment variable is set")
}
