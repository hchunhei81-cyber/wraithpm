# WraithPM (`wpm`)

WraithPM is a Rust command-line package router and health tool (`v0.1.2`). It discovers installed package-manager backends, ranks available installation plans, and scans common package caches for duplicate versions. Use `--dry-run` to preview supported actions before they run.

## Workspace

* `crates/wraithpm-cli`: `wpm` command-line interface.
* `crates/wraithpm-core`: shared provider trait, package candidates, install plans, artifact types, and errors.
* `crates/wraithpm-router`: deterministic plan ranking and selection.
* `crates/wraithpm-providers`: built-in package-manager providers.
* `crates/wraithpm-scan`: package-directory scanning and duplicate detection.

## Supported providers

The CLI includes providers for:

* Rust: `cargo-binstall`, `cargo-install`
* Homebrew: `brew`
* Go: `go`
* Python: `uv`, `pip`, `pipx`
* JavaScript: `npm`, `pnpm`, `bun`
* GitHub CLI extensions: `gh-ext`

Only providers whose required command-line tools are available are used. Use `--provider` to allow only selected provider IDs, or `--exclude` to omit providers.

## Installation

### Install script

```bash
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v0.1.2/install.sh | bash
```

The installer accepts these environment variables:

* `WRAITHPM_INSTALL_DIR`: destination directory (default: `/usr/local/bin`).
* `WRAITHPM_VERSION`: release tag to install (default: `v0.1.2`).
* `WRAITHPM_REPO`: GitHub repository slug (default: `hchunhei81-cyber/wraithpm`).

### Build from source

```bash
cargo build --release -p wraithpm-cli
./target/release/wpm --version
```

## Usage

```text
Usage: wpm [OPTIONS] [COMMAND]

Commands:
  install       Install a package
  update        Update a package
  rm            Remove / uninstall a package
  health        Scan duplicate packages and optionally remove older versions
  check-update  Check GitHub Releases for a newer wpm version
  self-update   Download and install the latest wpm release binary

Options:
  -I, --install <PACKAGE>     Install a package
  -U, --update <PACKAGE>     Update a package
      --provider <PROVIDERS> Restrict routing to provider IDs (comma-separated)
      --exclude <EXCLUDE>    Exclude provider IDs (comma-separated)
      --dry-run              Preview actions without executing or deleting
  -y, --yes                  Skip confirmation prompts
```

### Examples

```bash
# Preview automatic provider selection
wpm -I ripgrep --dry-run

# Restrict installation to selected backends
wpm --provider brew,cargo-binstall install ripgrep --dry-run

# Update or uninstall a package
wpm update fd --dry-run
wpm rm fd --dry-run

# Scan duplicate package directories; preview cleanup before deleting
wpm health
wpm health --clean --dry-run
wpm health --clean --yes

# Check for and install a newer WraithPM release
wpm check-update
wpm self-update --dry-run
```

## Provider configuration

WraithPM optionally reads `~/.config/wraithpm/config.json`. `disabled_providers` excludes providers, while `provider_bonus` adds a score adjustment to matching provider plans:

```json
{
  "disabled_providers": ["pip"],
  "provider_bonus": {
    "brew": 25
  }
}
```

CLI exclusions and configured disabled providers are combined. An explicit `--provider` filter can further restrict the providers used for installation.

## Health scan

`wpm health` checks common Cargo, pip, uv, npm, and Go package/cache directories under the current user's home directory. `--clean` removes older duplicate directories after confirmation; use `--dry-run` to preview the proposed cleanup.

## Development

```bash
cargo check --workspace
cargo clippy --workspace --all-targets
cargo test --workspace
cargo build --workspace --release
```

## License

WraithPM is licensed under the [BSD 3-Clause License](./LICENSE).
