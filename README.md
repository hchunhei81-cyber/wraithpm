# WraithPM

<p>
  <strong>Multi-ecosystem package router and cache health tool</strong><br/>
  <code>wpm</code> helps you find and run package-manager commands across developer ecosystems.
</p>

> **AI disclaimer:** AI-assisted tools may be used to develop this project and write its documentation. AI-generated content can be incomplete or incorrect. Review commands, package plans, and cleanup targets before relying on them.

WraithPM is a local Rust CLI that:

- probes supported package managers,
- ranks installation candidates,
- executes or previews install, update, and remove commands,
- lists provider availability,
- scans selected cache directories for duplicate package versions,
- and can update or uninstall the `wpm` binary itself.

It is a routing tool, not a package-manager database. It does not maintain a record of which manager originally installed a package.

## Contents

- [Why WraithPM](#why-wraithpm)
- [Installation](#installation)
- [Quick start](#quick-start)
- [Command reference](#command-reference)
- [Provider routing](#provider-routing)
- [Provider configuration](#provider-configuration)
- [Cache health](#cache-health)
- [Updating and uninstalling WraithPM](#updating-and-uninstalling-wraithpm)
- [Machine-readable output](#machine-readable-output)
- [Development](#development)
- [Safety notes](#safety-notes)
- [License](#license)

## Why WraithPM

| Capability | What it does |
| --- | --- |
| Cross-ecosystem install routing | Queries available providers and shows each candidate plan with a score and command preview. |
| Deterministic selection | Highest score wins; ties are resolved by provider ID and package name. |
| Provider control | Include or exclude providers for individual commands or disable them globally in configuration. |
| Safe previews | `--dry-run` previews install, update, removal, cache cleanup, and self-update actions. |
| Cache inspection | Reports duplicate version-like directories under known Cargo, pip, uv, npm, and Go cache roots. |
| Release maintenance | Checks GitHub Releases and verifies downloaded self-update archives with SHA-256. |
| Local-first operation | Routing and configuration run locally; provider probes invoke their own tools and registries. |

## Installation

### Install a release

The installer downloads a SHA-256-verified release archive. The default repository is `hchunhei81-cyber/wraithpm`, and the default install directory is `$HOME/.local/bin`.

```bash
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v1.0.7/install.sh | bash
```

Installer settings:

| Environment variable | Default | Purpose |
| --- | --- | --- |
| `WRAITHPM_INSTALL_DIR` | `$HOME/.local/bin` | Destination directory for the `wpm` executable |
| `WRAITHPM_VERSION` | `v1.0.7` | Release tag to download |
| `WRAITHPM_REPO` | `hchunhei81-cyber/wraithpm` | GitHub repository in `owner/repo` format |

Install a different release into a user-owned directory:

```bash
export WRAITHPM_VERSION=v1.0.7
export WRAITHPM_INSTALL_DIR="$HOME/.local/bin"
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v1.0.7/install.sh | bash
```

The install script currently supports:

| Operating system | Architecture |
| --- | --- |
| macOS | Apple Silicon (`arm64`) |
| Linux | `x86_64` |
| Linux | `aarch64` / `arm64` |

It does not publish an installer archive for Intel macOS. On an unsupported platform, build from source.

### Build from source

```bash
git clone https://github.com/hchunhei81-cyber/wraithpm.git
cd wraithpm
cargo build --release --workspace
./target/release/wpm --version
```

Optional: run the built binary directly.

```bash
target/release/wpm providers
```

## Quick start

```bash
# Preview the best installation plan
wpm install ripgrep --dry-run

# Short form
wpm -I ripgrep --dry-run

# Restrict one install to specific providers
wpm --provider brew,cargo-binstall install ripgrep --dry-run

# Exclude providers for one command
wpm --exclude pip,pipx update ripgrep --dry-run

# Preview package update or removal
wpm update fd --dry-run
wpm rm fd --dry-run

# List providers and availability
wpm providers

# Scan cache directories
wpm health

# Preview cache cleanup and filter duplicate groups
wpm health --package ripgrep --clean --dry-run

# Check for and preview a WraithPM update
wpm check-update
wpm self-update --dry-run
```

## Command reference

| Command | Description |
| --- | --- |
| `wpm install <PACKAGE>` | Probe providers and execute the highest-ranked install plan. |
| `wpm -I <PACKAGE>` | Short form of `install`. |
| `wpm update <PACKAGE>` | Use the first available provider that supports updating the package. |
| `wpm -U <PACKAGE>` | Short form of `update`. |
| `wpm rm <PACKAGE>` | Use the first available provider that supports removing the package. |
| `wpm rm --self` | Preview or remove the currently running `wpm` binary. |
| `wpm health` | Scan for duplicate package directories without deleting anything. |
| `wpm providers` | List registered providers and whether their required tools are available. |
| `wpm check-update` | Compare the installed version with the latest GitHub Release. |
| `wpm self-update` | Download and replace the `wpm` binary after SHA-256 verification. |
| `wpm help [COMMAND]` | Show top-level or command-specific help. |

### Options

| Option | Applies to | Description |
| --- | --- | --- |
| `-I`, `--install <PACKAGE>` | CLI | Install a package using the top-level shorthand. |
| `-U`, `--update <PACKAGE>` | CLI | Update a package using the top-level shorthand. |
| `--provider <ID[,ID...]>` | Package operations | Allow only the listed provider IDs. |
| `--exclude <ID[,ID...]>` | Package operations | Skip the listed provider IDs. |
| `--dry-run` | Install, update, remove, health cleanup, self-update | Preview without executing or deleting. |
| `-y`, `--yes` | Remove, health cleanup, self-update | Skip confirmation prompts. |
| `--json` | Providers | Emit machine-readable JSON where supported. |
| `--clean` | `health` | Offer to remove eligible older duplicate directories. |
| `--package <NAME>` | `health` | Filter duplicate groups by case-insensitive package-name substring. |
| `--self` | `rm` | Remove the WraithPM executable instead of a package. |
| `-h`, `--help` | CLI and subcommands | Print help. |
| `-V`, `--version` | CLI | Print the WraithPM version. |

The top-level `--dry-run` and `--yes` flags can also be combined with subcommands. Subcommand help is the final authority for flags supported by the installed binary:

```bash
wpm --help
wpm install --help
wpm health --help
wpm self-update --help
```

## Provider routing

### Install ranking

Install routing:

1. filters providers by `--provider`, `--exclude`, and local configuration,
2. keeps providers whose required tools are available,
3. probes each provider for the requested package,
4. asks the provider to create an install plan,
5. adds any configured provider bonus,
6. ranks plans from highest to lowest score,
7. breaks score ties by provider ID and package name.

The score is only a routing hint. It is not a guarantee of speed, quality, compatibility, or package freshness.

### Update and removal behavior

WraithPM does not maintain an ownership database or check which manager installed a package. For `update` and `rm`, it walks the provider list in built-in order after applying `--provider`, `--exclude`, and configuration filters. Unavailable providers are skipped. The first available provider that can build a command for the requested operation wins; this is command support, not confirmation that the package is installed.

For `update`, WraithPM passes that command to its shared command runner. With `--dry-run`, the command is printed but not executed. If no available provider can build an update command, WraithPM reports an error and exits with failure. It does not try another provider if the selected command fails.

For `rm`, WraithPM prints the planned uninstall command and, unless `--yes` is set, asks for confirmation before executing it. With `--dry-run`, it prints the plan and skips both confirmation and execution. If no available provider can build an uninstall command, it reports an error and exits with failure. Like `update`, it does not rank providers or fall back after selecting one.

This differs from `install`: installation gathers and scores candidates from providers, then uses the highest-ranked candidate to build the install command. Update and removal instead use the first available provider that can construct the relevant command; they do not run installation scoring.

Use `--provider` to narrow the provider set when update or removal behavior matters:

```bash
wpm --provider brew update ripgrep --dry-run
wpm --provider brew rm ripgrep --dry-run
```

### Supported provider IDs

Only providers with the required command-line tools available participate in routing.

| Ecosystem | Provider ID(s) |
| --- | --- |
| Rust | `cargo-binstall`, `cargo-install` |
| macOS Homebrew | `brew` |
| Go | `go` |
| Python | `uv`, `pip`, `pipx` |
| JavaScript | `npm`, `pnpm`, `bun` |
| GitHub CLI extensions | `gh-ext` |
| Windows Package Manager | `winget` |
| Nix | `nix` |
| Conda | `conda` |
| Linux Flatpak | `flatpak` |
| Linux Snap | `snap` |
| RubyGems | `gem` |
| LuaRocks | `luarocks` |

Inspect availability on the current machine:

```bash
wpm providers
wpm providers --json
```

## Provider configuration

WraithPM reads optional user configuration from:

```text
~/.config/wraithpm/config.json
```

Example:

```json
{
  "disabled_providers": ["pip", "pipx"],
  "provider_bonus": {
    "brew": 25,
    "cargo-binstall": 40,
    "cargo-install": -50
  }
}
```

- `disabled_providers` is merged with IDs supplied by `--exclude`.
- `provider_bonus` adds a signed integer to an install-plan score.
- Positive bonuses raise provider ranking; negative bonuses lower provider ranking.
- `--provider` further restricts routing.
- Bonuses affect installation ranking only. They do not change provider availability or guarantee update/removal support.

## Cache health

`wpm health` recursively scans these directories below the current user's home directory:

| Ecosystem | Scan root |
| --- | --- |
| Cargo | `~/.cargo/registry/src` |
| pip | `~/.cache/pip` |
| uv | `~/.cache/uv` |
| npm | `~/.npm/_cacache` |
| Go | `~/go/pkg/mod` |

Each matching directory name is treated as a package-name/version pair. Matching names are grouped together, and the newer-looking or newest-modified instance is kept when cleanup candidates are calculated.

```bash
# Report duplicates
wpm health

# Filter to package names containing "ripgrep"
wpm health --package ripgrep

# Preview cleanup targets
wpm health --clean --dry-run

# Clean without a confirmation prompt
wpm health --clean --yes
```

Cleanup:

- is limited to eligible directories under the known scan roots,
- excludes symlinks,
- reports estimated reclaimable bytes,
- asks for confirmation unless `--yes` is used,
- and can be previewed with `--dry-run`.

This scan uses directory-name patterns rather than package-manager ownership metadata. It is a duplicate-cache inspector, not a general-purpose disk cleaner. Always review the `[keep]` and `[prune]` paths before cleanup.

## Updating and uninstalling WraithPM

### Check updates

```bash
wpm check-update
```

This queries GitHub Releases for the configured repository. Set a custom repository with `WRAITHPM_REPO`:

```bash
WRAITHPM_REPO=hchunhei81-cyber/wraithpm wpm check-update
```

### Preview and apply a self-update

```bash
wpm self-update --dry-run
wpm self-update --yes
```

Self-update supports prebuilt targets for macOS and Linux on supported architectures. It downloads the release archive and `.sha256` checksum, verifies the archive, extracts `wpm`, and replaces the resolved executable.

You can explicitly control the destination used for self-update:

```bash
WRAITHPM_BIN_PATH="$HOME/.local/bin/wpm" wpm self-update --dry-run
```

### Self-uninstall

```bash
wpm rm --self --dry-run
wpm rm --self --yes
```

WraithPM refuses to remove binaries in protected system prefixes such as `/bin`, `/usr/bin`, `/sbin`, `/usr/sbin`, `/System`, and `/Library/Apple`.

## Machine-readable output

At present, provider listing is the supported JSON output surface:

```bash
wpm providers --json
```

Example shape:

```json
[
  {
    "id": "brew",
    "available": true
  },
  {
    "id": "cargo-binstall",
    "available": false
  }
]
```

## Development

Build, test, and lint the workspace:

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Release build:

```bash
cargo build --release --workspace
```

### Workspace structure

| Crate | Responsibility |
| --- | --- |
| `wraithpm-core` | Shared provider, candidate, plan, and error types |
| `wraithpm-providers` | Built-in package-manager provider implementations |
| `wraithpm-router` | Deterministic install-plan ranking and selection |
| `wraithpm-scan` | Cache-root scanning, duplicate grouping, and size calculation |
| `wraithpm-cli` | The `wpm` command-line application |

## Safety notes

- Use `--dry-run` before install, update, remove, cleanup, or self-update actions.
- Review candidate and `[prune]` paths before approving actions.
- Provider and package names are passed to local commands; restrict provider selection when ownership matters.
- Cache cleanup does not infer package ownership from manager databases.
- Self-update verifies a downloaded SHA-256 checksum but still requires network access and permission to replace the binary.
- `WRAITHPM_REPO` must use `owner/repo` format.

## License

WraithPM is licensed under the [BSD 3-Clause License](./LICENSE).
