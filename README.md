# WraithPM (`wpm`)

Multi-ecosystem package router and health tool written in Rust (`v0.1.1`).

`wpm` probes available package managers across ecosystems (`cargo-binstall`, `brew`, `npm`, and `pip` with `uv` support), scores and ranks candidate plans for installation, updates, and removal, previews actions safely with `--dry-run`, and inspects duplicate package installations via `health`.

## Workspace Layout

* `crates/wraithpm-cli`: Command-line interface (`wpm`) and subcommand dispatch.
* `crates/wraithpm-core`: Core types, scoring/ranking helpers, and duplicate cleanup logic.
* `crates/wraithpm-router`: Candidate routing and provider selection.
* `crates/wraithpm-providers`: Built-in providers (`cargo-binstall`, `brew`, `npm`, `pip` / `uv`).
* `crates/wraithpm-scan`: Filesystem and package cache scanning utilities.
* `install.sh`: Installer script that downloads prebuilt release archives when available and falls back to `cargo build --release`.

## Installation

### Quick Install Script

```bash
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v0.1.1/install.sh | bash
```

Supported environment variables for `install.sh`:

* `WRAITHPM_INSTALL_DIR`: Target installation directory (default: `/usr/local/bin`).
* `WRAITHPM_VERSION`: Release tag or branch to install (default: `v0.1.1`).
* `WRAITHPM_REPO`: GitHub `owner/repo` slug (default: `hchunhei81-cyber/wraithpm`).

### Build from Source

```bash
cargo build --release --manifest-path Cargo.toml -p wraithpm-cli
./target/release/wpm --version
```

## Usage

```text
Usage: wpm [OPTIONS] [COMMAND]

Commands:
  install  Install a package
  update   Update a package
  rm       Remove / uninstall a package
  health   Scan duplicate packages and optionally remove older versions
  help     Print this message or the help of the given subcommand(s)

Options:
  -I, --install <PACKAGE>  Install a package
  -U, --update <PACKAGE>   Update a package
      --dry-run            Preview actions without executing commands or deleting files
  -y, --yes                Skip confirmation prompts
  -h, --help               Print help
  -V, --version            Print version
```

### Examples

```bash
# Preview installation routing and command selection
wpm -I ripgrep --dry-run

# Preview updates and removal (place top-level options before subcommands)
wpm -U fd --dry-run
wpm --dry-run rm fd

# Scan duplicate packages and preview or run cleanup
wpm --dry-run health
wpm health --clean -y
```

## Development & Verification

```bash
cargo clippy --workspace --all-targets
cargo test --workspace
cargo build --workspace --release
```