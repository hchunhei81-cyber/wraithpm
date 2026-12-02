# WraithPM (`wpm`)

> **AI disclaimer:** This project and its documentation may use AI-assisted tools for drafting and editing. Review commands, scores, and generated output carefully before use.

> **Stop guessing which package manager installed what.**
>
> One CLI to route, update, and remove supported global developer tools across package ecosystems.

WraithPM is a Rust command-line tool that discovers available package-manager providers, ranks installation plans, and scans selected package directories for duplicate versions. It is local and daemon-free. Use `--dry-run` to preview supported actions before they execute.

## Why WraithPM

* **Choose with visible criteria.** WraithPM ranks available plans using artifact type, dependency count, and optional per-provider configuration bonuses.
* **Work across ecosystems.** Use one interface for supported install, update, and remove operations across Rust, Homebrew, Go, Python, JavaScript, and GitHub CLI extension providers.
* **Review before acting.** `--dry-run` previews routing and commands; `wpm health --clean --dry-run` previews duplicate-directory cleanup.
* **Inspect duplicate directories.** `wpm health` scans selected Cargo, pip, uv, npm, and Go directories under your home folder and identifies older duplicate versions.

## Routing in practice

Here is the output of `wpm -I git --dry-run` in the environment where this example was captured:

```text
[candidate] brew -> score=1005 (Homebrew bottle with 2 dependencies (config bonus +25)) | brew install git
[candidate] bun -> score=505 (Global bun CLI package installation) | bun add -g git
[candidate] npm -> score=500 (Global npm CLI package installation) | npm install -g git
[candidate] cargo-install -> score=50 (Compile from crates.io source via cargo install (config bonus -50)) | cargo install git
[winner] brew (score=1005): brew install git
[dry-run] skipped execution
```

Scores are ranking inputs, not universal performance guarantees. This example includes provider bonuses from the captured environment; results vary with available providers, package metadata, and your configuration. Review the selected command, and use `--dry-run` when you want to preview without executing it.

## How it compares

These tools have different primary roles; this is a high-level scope comparison, not a feature-by-feature compatibility matrix.

| Tool | Primary focus | Where WraithPM fits |
| --- | --- | --- |
| **WraithPM** | Route supported package installs across available providers; preview scores and scan selected directories for duplicate versions. | The package-routing and duplicate-inspection interface. |
| **mise** | Manage language runtimes and tool versions across projects and environments. | WraithPM routes package-manager operations; it is not a runtime-version manager. |
| **topgrade** | Orchestrate upgrades for installed system tools and package managers. | WraithPM emphasizes ranked install routing and previewing individual package actions. |
| **Homebrew** | Install and manage packages through the Homebrew ecosystem. | Homebrew is one of WraithPM's providers, alongside providers from other ecosystems. |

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

`wpm health` checks selected directories under the current user's home directory: Cargo registry sources, pip and uv caches, the npm cache, and the Go module cache. It groups directories with matching package names and version-like directory names. `--clean` removes older duplicate directories after confirmation; use `--dry-run` to preview the proposed cleanup.

## Development

```bash
cargo check --workspace
cargo clippy --workspace --all-targets
cargo test --workspace
cargo build --workspace --release
```

## License

WraithPM is licensed under the [BSD 3-Clause License](./LICENSE).
