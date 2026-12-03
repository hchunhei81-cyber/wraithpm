# WraithPM (`wpm`)

> **AI disclaimer:** AI-assisted tools may be used to develop this project and write its documentation. AI-generated content can be incomplete or incorrect. Review commands, package plans, and cleanup targets before relying on them.

WraithPM is a local Rust command-line tool for routing package installation across supported package managers and inspecting duplicate package directories in selected caches. It checks which provider tools are available, compares install candidates, and displays the selected command. It does not run a background service.

## What it does

- **Routes installs across ecosystems.** Probe supported providers for a package, rank candidates, and show why each plan received its score.
- **Lets you control provider selection.** Restrict operations to selected provider IDs, exclude providers, or adjust install-plan scores in a local config file.
- **Previews before acting.** Use `--dry-run` to see an install, update, removal, or self-update plan without executing that action. Cache cleanup also supports a preview.
- **Checks selected cache directories.** Find duplicate version-like directories in configured-by-code paths under your home directory and optionally remove older instances.
- **Checks and updates WraithPM itself.** Query GitHub Releases for a newer version and download a matching release binary with SHA-256 verification.

WraithPM is a routing layer, not a package manager database. It does not maintain a central inventory of which manager originally installed a package.

## Install

### Install a release

The install script downloads a release archive when one is available for your platform. If the archive is unavailable, it falls back to building from source and therefore requires `cargo` and `git`.

```bash
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v1.0.3/install.sh | bash
```

The script currently recognizes macOS on Apple Silicon and Intel, and Linux on x86_64 and aarch64/arm64. The default destination is `/usr/local/bin`.

You can override the install settings with environment variables:

| Variable | Default | Description |
| --- | --- | --- |
| `WRAITHPM_INSTALL_DIR` | `/usr/local/bin` | Directory where the `wpm` executable is installed. |
| `WRAITHPM_VERSION` | `v1.0.3` | Release tag to install. |
| `WRAITHPM_REPO` | `hchunhei81-cyber/wraithpm` | GitHub repository in `owner/repo` form. |

For example, to install a different release into a user-owned directory:

```bash
export WRAITHPM_VERSION=v1.0.3
export WRAITHPM_INSTALL_DIR="$HOME/.local/bin"
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v1.0.3/install.sh | bash
```

If you prefer to inspect the script before running it, download it first and review its contents.

### Build from source

Install the Rust toolchain, then build the CLI:

```bash
cargo build --release -p wraithpm-cli
./target/release/wpm --version
```

## Quick start

```bash
# See candidate providers and the winning install plan without installing
wpm -I ripgrep --dry-run

# Use only the selected providers for this install
wpm --provider brew,cargo-binstall install ripgrep --dry-run

# Update or remove a package (preview first)
wpm update fd --dry-run
wpm rm fd --dry-run
wpm rm --self --dry-run

# Report duplicate cache directories, then preview cleanup
wpm health
wpm health --clean --dry-run

# Check for and install a newer WraithPM release
wpm check-update
wpm self-update --dry-run
```

## Commands and options

| Command | Purpose |
| --- | --- |
| `wpm install <PACKAGE>` or `wpm -I <PACKAGE>` | Probe available providers, rank install plans, and run the winning provider command. |
| `wpm update <PACKAGE>` or `wpm -U <PACKAGE>` | Run the first available provider's supported update command. |
| `wpm rm <PACKAGE>` | Run the first available provider's supported uninstall command; asks for confirmation unless `--yes` is supplied. |
| `wpm health` | Scan the selected cache directories and report duplicate package directories without deleting anything. |
| `wpm health --clean` | Offer to remove older duplicate directories after showing the targets and estimated space to reclaim. |
| `wpm check-update` | Check GitHub Releases for a newer WraithPM release. |
| `wpm self-update` | Download and replace the WraithPM binary for a supported platform; the release binary is SHA-256 verified. |

Common options:

| Option | Applies to | Description |
| --- | --- | --- |
| `--provider ID[,ID...]` | Package operations | Allow only the listed provider IDs. |
| `--exclude ID[,ID...]` | Package operations | Skip the listed provider IDs. |
| `--dry-run` | Install, update, remove, health cleanup, self-update | Show or resolve the proposed action without executing it or deleting files. |
| `-y`, `--yes` | Remove, health cleanup, self-update | Skip the confirmation prompt. |
| `-h`, `--help` | All commands | Show command help. |
| `-V`, `--version` | CLI | Print the installed WraithPM version. |

The top-level `--dry-run` can be used with a subcommand; `install`, `update`, `rm`, `health`, and `self-update` also accept it directly. See `wpm --help` and `wpm <command> --help` for the exact options available in your installed version.

### Important routing behavior

Install routing probes available providers for the requested package, prints the candidates it can plan, and selects the highest-scoring plan. Ties are resolved by provider ID. Scores are ranking inputs, not guarantees of speed, quality, compatibility, or suitability; available providers and package metadata affect the results.

Update and removal are different: WraithPM does not first identify which package manager owns the installed package. It selects the first available provider in its built-in order that supports the requested operation. Use `--provider` to narrow that selection, and review the command before approving a removal.

## Supported providers

Only providers whose required command-line tools are available can participate.

| Ecosystem | Provider IDs |
| --- | --- |
| Rust | `cargo-binstall`, `cargo-install` |
| Homebrew | `brew` |
| Go | `go` |
| Python | `uv`, `pip`, `pipx` |
| JavaScript | `npm`, `pnpm`, `bun` |
| GitHub CLI extensions | `gh-ext` |

Provider IDs are the names to use with `--provider`, `--exclude`, and `provider_bonus`.

## Provider configuration

WraithPM optionally reads `~/.config/wraithpm/config.json`. For example:

```json
{
  "disabled_providers": ["pip"],
  "provider_bonus": {
    "brew": 25,
    "cargo-install": -50
  }
}
```

- `disabled_providers` excludes providers and is combined with IDs passed to `--exclude`.
- `provider_bonus` adds a signed integer to a provider's install-plan score before ranking. A positive value raises its ranking; a negative value lowers it.
- `--provider` further restricts the allowed set when selecting providers.

Configuration bonuses affect install-plan ranking only; they do not change provider availability or guarantee that a provider supports update or removal.

## Cache health scan and cleanup

`wpm health` scans these paths below the current user's home directory:

| Ecosystem label | Path |
| --- | --- |
| Cargo | `~/.cargo/registry/src` |
| pip | `~/.cache/pip` |
| uv | `~/.cache/uv` |
| npm | `~/.npm/_cacache` |
| Go | `~/go/pkg/mod` |

The scanner recursively looks for directories whose names resemble a package name followed by a version. It groups matching names and reports duplicates. Directories with version information are ordered by parsed version components; when version information is unavailable, modification time is used as a fallback.

By default, the command only reports findings. `--clean` proposes deleting older instances and asks for confirmation; `--yes` skips that prompt. Use `--dry-run` with `--clean` to inspect the targets without deleting them. Cleanup is limited to eligible directories under the scan roots, and symlink targets are not pruned.

Review the listed paths before cleanup. This scan is based on directory-name patterns rather than package-manager ownership records, and it is not a general-purpose disk cleaner.

## Development

Build, test, and lint the workspace with:

```bash
cargo build --release --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
```

The workspace is organized into these crates:

| Crate | Responsibility |
| --- | --- |
| `wraithpm-core` | Shared provider, candidate, plan, and error types. |
| `wraithpm-providers` | Built-in package-manager provider implementations. |
| `wraithpm-router` | Install-plan ranking and selection. |
| `wraithpm-scan` | Cache-directory scanning, duplicate grouping, and size calculation. |
| `wraithpm-cli` | The `wpm` command-line application. |

## License

WraithPM is licensed under the [BSD 3-Clause License](./LICENSE).
