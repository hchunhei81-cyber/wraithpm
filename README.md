# WraithPM (`wpm`)

> **A ghost proxy and intelligent router over every package manager.**
> Currently in beta ,bugs may be appear ,we are working on that and adding more features.

WraithPM (`wpm`) is a fast, multi-ecosystem package manager router and disk-health utility built in Rust. Rather than replacing your existing package managers or managing its own isolated directory hierarchy, WraithPM acts as a lightweight proxy layer—probing available package managers concurrently, scoring candidate installation paths by **end-to-end installation time**, and delegating execution directly to the winning tool.

---

## Table of Contents

- [Why WraithPM?](#why-wraithpm)
- [Key Features](#key-features)
- [Architecture & Workspace Layout](#architecture--workspace-layout)
- [How Routing & Scoring Work](#how-routing--scoring-work)
- [Supported Providers](#supported-providers)
- [Installation & Building](#installation--building)
- [Usage](#usage)
  - [Smart-Routed Installation (`wpm install`)](#smart-routed-installation-wpm-install)
  - [Global Health Check (`wpm health`)](#global-health-check-wpm-health)
- [Roadmap](#roadmap)
- [License](#license)

---

## Why WraithPM?

Modern developer environments often have half a dozen package managers installed side by side (`cargo`, `brew`, `npm`, `uv`, `pip`, etc.). Installing a single CLI tool frequently forces a manual tradeoff:

* Should you compile it from source via Cargo, or grab a prebuilt binary?
* Is it packaged as a Homebrew bottle with minimal dependencies, or a global `npm` / `uv` tool?
* Across ecosystems, how many duplicate copies of the same package are sitting in caches?

WraithPM solves this by optimizing for **total wall-clock time** rather than download mirror speed alone. Even on a modest connection, downloading a prebuilt binary is almost always faster than compiling a dependency tree from source.

---

## Key Features

* **Concurrent Multi-Provider Probing**: Probes all available package managers in parallel using scoped OS threads (`std::thread::scope`) and process-cached binary detection (`OnceLock`).
* **Artifact-Aware Routing Engine**: Prioritizes prebuilt binaries first, managed/script installs second, and source builds last, while penalizing heavy dependency graphs.
* **Zero Directory Takeover**: WraithPM never hijacks symlinks, shims, or installation prefixes—it constructs clean `argv` execution plans and delegates directly to native tools.
* **Transparent Decision Output**: Displays every candidate's score, artifact classification, dependency count, final `argv` command, and human-readable selection reason before executing.
* **Parallel Cache & Duplicate Scanner**: Traverses ecosystem cache roots concurrently via `rayon` and `jwalk` to group duplicate package versions and calculate reclaimable disk space.

---

## Architecture & Workspace Layout

WraithPM is organized as a modular Rust workspace with clean separation of concerns:

```text
wraithpm/
├── Cargo.toml                 # Workspace root manifest
├── wraithpm-cli/              # Binary crate (`wpm`): CLI parsing & terminal output
│   └── src/main.rs
├── wraithpm-core/             # Core traits (`Provider`), domain types, and error definitions
│   └── src/lib.rs
├── wraithpm-providers/        # Backend implementations (`cargo-binstall`, `brew`, `npm`, `pip`/`uv`)
│   └── src/lib.rs
├── wraithpm-router/           # Candidate scoring, ranking, and best-plan selection
│   └── src/lib.rs
└── wraithpm-scan/             # Parallel filesystem scanner & duplicate detector
    └── src/lib.rs
```

### Crate Responsibilities

| Crate | Role |
| :--- | :--- |
| **`wraithpm-cli`** | Entry point for the `wpm` binary (`clap` derive CLI). Coordinates concurrent probing, buffered stdout reporting, plan execution, and health checks. |
| **`wraithpm-core`** | Defines `Provider`, `PackageCandidate`, `InstallPlan`, `ArtifactKind`, and `Error`. Enforces `argv`-based command execution without shell interpolation. |
| **`wraithpm-providers`** | Implements concrete `Provider` backends, caching binary availability checks (`OnceLock`) and parsing metadata from native CLIs. |
| **`wraithpm-router`** | Evaluates `PackageCandidate` metadata to compute deterministic scores and rank `InstallPlan` candidates from highest to lowest priority. |
| **`wraithpm-scan`** | Uses `rayon` and `jwalk` to walk ecosystem roots (`~/.cargo/registry/src`, `~/.cache/pip`, etc.) and aggregate duplicate package versions. |

---

## How Routing & Scoring Work

When you run `wpm install <name>`, each available provider probes `<name>` and classifies its resulting artifact into one of four `ArtifactKind` tiers:

| Artifact Kind | Base Score | Description |
| :--- | :---: | :--- |
| `PrebuiltBinary` (`prebuilt`) | `1000` | Precompiled native binary with zero local compilation (e.g., `cargo-binstall`, Homebrew bottles). |
| `ScriptInstall` (`script`) | `500` | Managed runtime or script-based installation (e.g., `npm -g`, `uv tool install`, `pip --user`). |
| `SourceBuild` (`source`) | `100` | Requires compiling source code locally (e.g., Homebrew formula without a bottle). |
| `Unknown` (`unknown`) | `0` | Fallback classification when artifact type cannot be determined. |

### Scoring Formula

Each candidate's final score is calculated using saturating arithmetic:

$$\text{score} = \text{base\_score} - (\text{dependency\_count} \times 10)$$

Plans are sorted in descending order by score, and the highest-scoring plan is executed directly as an `argv` process with inherited standard I/O.

---

## Supported Providers

| Provider ID | CLI Backend(s) | Artifact Classification | Execution Strategy |
| :--- | :--- | :--- | :--- |
| `cargo-binstall` | `cargo`, `cargo-binstall` | `PrebuiltBinary` | `cargo binstall --no-confirm --disable-strategies compile <name> [--version=<ver>]` |
| `brew` | `brew` | `PrebuiltBinary` (if bottle exists) / `SourceBuild` | `brew install <name>` |
| `npm` | `npm` | `ScriptInstall` | `npm install -g <name>` |
| `pip` | `uv` (preferred), `pip3`, or `pip` | `ScriptInstall` | `uv tool install <name>` or `pip[3] install --user <name>` |

---

## Installation & Building

### Prerequisites

* **Rust toolchain** (2021 edition or newer) and Cargo
* One or more supported package managers installed on your `PATH` (`cargo-binstall`, `brew`, `npm`, `uv`, `pip3`, or `pip`)

### Build from Source

```bash
git clone <your-repo-url>
cd wraithpm
cargo build --release --workspace
```

The compiled binary will be located at `target/release/wpm`. You can install it locally onto your `PATH` via:

```bash
cargo install --path wraithpm-cli
```

---

## Usage

### Smart-Routed Installation (`wpm install`)

Probe all available providers for a package, inspect the ranked plans, and install via the highest-scoring backend:

```bash
wpm install ripgrep
```

Example output:

```text
[probe] looking for `ripgrep` across 4 providers
  score= 1000  cargo-binstall  prebuilt    deps=0
  score=  990  brew            prebuilt    deps=1

[plan]   cargo binstall --no-confirm --disable-strategies compile ripgrep --version=14.1.0
[reason] prebuilt binary via cargo-binstall, no source compile

[done] installed `ripgrep` via cargo-binstall
```

### Global Health Check (`wpm health`)

Scan default ecosystem cache directories (`~/.cargo/registry/src` and `~/.cache/pip`) in parallel to identify duplicate package versions and calculate total reclaimable space:

```bash
wpm health
```

By default, `wpm health` runs in `--dry-run true` mode and does not delete any files:

```text
[scan] 2 roots, parallel
  - cargo  /Users/you/.cargo/registry/src
  - pip    /Users/you/.cache/pip
[scan] found 142 package instances
[duplicates] 12 groups

  syn                      (3 instances)
    cargo  2.0.72         /Users/you/.cargo/registry/src/.../syn-2.0.72
    cargo  2.0.77         /Users/you/.cargo/registry/src/.../syn-2.0.77
    cargo  2.0.85         /Users/you/.cargo/registry/src/.../syn-2.0.85

[total] ~48.3 MiB reclaimable
[dry-run] no files removed. (clean mode is next TODO)
```

---

## Roadmap

- [ ] **Interactive & automatic cleanup (`wpm health --dry-run false`)**: Safely prune older duplicate cache entries while preserving active versions.
- [ ] **GitHub Releases verification for `cargo-binstall`**: Verify actual prebuilt asset availability before committing to `--disable-strategies compile`.
- [ ] **Additional ecosystem roots & providers**: Support `pnpm`, `yarn`, `pipx`, `winget`, `scoop`, and `apt`/`dnf` scan roots and install providers.
- [ ] **Configurable scoring weights & provider preferences**: Allow users to customize artifact weights or pin preferred providers via a config file.

---

## License

Licensed under the MIT License or Apache-2.0 License, at your option.
