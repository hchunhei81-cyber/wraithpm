# WraithPM (`wpm`)

> **AI 声明：** 本项目的开发和文档编写可能使用 AI 辅助工具。AI 生成的内容可能不完整或有误。请在依赖相关内容前检查命令、软件包方案和清理目标。

WraithPM 是一款本地运行的 Rust 命令行工具，可在受支持的包管理器之间路由安装操作，并检查指定缓存目录中的重复软件包目录。它会检测哪些 Provider 工具可用、比较安装候选方案，并显示选中的命令。WraithPM 不会在后台运行守护进程。

## 功能概览

- **跨生态路由安装。** 探测受支持的 Provider，比较安装候选方案，并显示各方案的评分理由。
- **控制 Provider 选择。** 限定可用 Provider ID、排除 Provider，或在本地配置文件中调整安装方案评分。
- **执行前先预览。** 使用 `--dry-run` 可查看安装、更新、卸载或自更新方案，而不执行相应操作；缓存清理也支持预览。
- **检查指定缓存目录。** 在用户主目录下的指定路径中查找疑似重复版本目录，并可选择删除较旧实例。
- **检查并更新 WraithPM。** 查询 GitHub Releases 是否发布了新版本，并下载通过 SHA-256 校验的对应 Release 二进制文件。

WraithPM 是一个路由层，不是包管理器数据库；它不会维护软件包最初由哪个管理器安装的全局清单。

## 安装

### 安装 Release

安装脚本会在有适用于当前平台的 Release 压缩包时下载该文件。如果没有可用压缩包，脚本会回退到源码构建，因此需要安装 `cargo` 和 `git`。

```bash
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v1.0.3/install.sh | bash
```

脚本目前识别 macOS Apple Silicon 和 Intel，以及 Linux x86_64 和 aarch64/arm64。默认安装目录为 `/usr/local/bin`。

可以通过以下环境变量修改安装设置：

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `WRAITHPM_INSTALL_DIR` | `/usr/local/bin` | 安装 `wpm` 可执行文件的目录。 |
| `WRAITHPM_VERSION` | `v1.0.3` | 要安装的 Release 标签。 |
| `WRAITHPM_REPO` | `hchunhei81-cyber/wraithpm` | `owner/repo` 格式的 GitHub 仓库路径。 |

例如，将程序安装到用户自己的目录：

```bash
export WRAITHPM_VERSION=v1.0.3
export WRAITHPM_INSTALL_DIR="$HOME/.local/bin"
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v1.0.3/install.sh | bash
```

如果想先检查脚本，可以先下载，再阅读脚本内容，然后手动执行。

### 从源码构建

安装 Rust 工具链后，构建 CLI：

```bash
cargo build --release -p wraithpm-cli
./target/release/wpm --version
```

## 快速上手

```bash
# 查看候选 Provider 和最终安装方案，但不实际安装
wpm -I ripgrep --dry-run

# 仅使用指定 Provider 执行此次安装
wpm --provider brew,cargo-binstall install ripgrep --dry-run

# 更新或卸载软件包（先预览）
wpm update fd --dry-run
wpm rm fd --dry-run
wpm rm --self --dry-run

# 查看重复缓存目录，然后预览清理计划
wpm health
wpm health --clean --dry-run

# 检查并安装新版 WraithPM
wpm check-update
wpm self-update --dry-run
```

## 命令与选项

| 命令 | 用途 |
| --- | --- |
| `wpm install <PACKAGE>` 或 `wpm -I <PACKAGE>` | 探测可用 Provider、为安装方案排序，并执行得分最高方案对应的命令。 |
| `wpm update <PACKAGE>` 或 `wpm -U <PACKAGE>` | 使用第一个可用且支持该操作的 Provider 执行更新命令。 |
| `wpm rm <PACKAGE>` | 使用第一个可用且支持该操作的 Provider 卸载软件包；除非指定 `--yes`，否则会请求确认。 |
| `wpm health` | 扫描指定缓存目录并报告重复软件包目录，不删除文件。 |
| `wpm health --clean` | 显示目标和预计可释放空间后，询问是否删除较旧的重复目录。 |
| `wpm check-update` | 检查 GitHub Releases 中是否有新版 WraithPM。 |
| `wpm self-update` | 为受支持的平台下载并替换 WraithPM 二进制文件；Release 二进制文件会经过 SHA-256 校验。 |

常用选项：

| 选项 | 适用范围 | 说明 |
| --- | --- | --- |
| `--provider ID[,ID...]` | 包操作 | 只允许使用列出的 Provider ID。 |
| `--exclude ID[,ID...]` | 包操作 | 跳过列出的 Provider ID。 |
| `--dry-run` | 安装、更新、卸载、健康检查清理、自更新 | 显示或准备操作方案，但不执行命令或删除文件。 |
| `-y`、`--yes` | 卸载、健康检查清理、自更新 | 跳过确认提示。 |
| `-h`、`--help` | 所有命令 | 显示命令帮助。 |
| `-V`、`--version` | CLI | 显示已安装的 WraithPM 版本。 |

顶层的 `--dry-run` 可与子命令一起使用；`install`、`update`、`rm`、`health` 和 `self-update` 也各自支持该选项。请使用 `wpm --help` 和 `wpm <命令> --help` 查看当前安装版本所支持的准确选项。

### 路由行为说明

安装路由会探测请求软件包的可用 Provider，输出可生成安装计划的候选方案，并选择得分最高的方案。分数相同时按 Provider ID 排序。评分仅用于排序，并不保证速度、质量、兼容性或适用性；结果会受到可用 Provider 和软件包元数据影响。

更新和卸载的处理方式不同：WraithPM 不会先确认已安装的软件包归哪个包管理器管理，而是按内置顺序选择第一个可用且支持相应操作的 Provider。可使用 `--provider` 缩小选择范围，并在确认卸载前检查命令。

## 支持的 Provider

只有所需命令行工具已安装的 Provider 才会参与操作。

| 生态 | Provider ID |
| --- | --- |
| Rust | `cargo-binstall`、`cargo-install` |
| Homebrew | `brew` |
| Go | `go` |
| Python | `uv`、`pip`、`pipx` |
| JavaScript | `npm`、`pnpm`、`bun` |
| GitHub CLI 扩展 | `gh-ext` |

`--provider`、`--exclude` 和 `provider_bonus` 使用的都是这些 Provider ID。

## Provider 配置

WraithPM 可选读取 `~/.config/wraithpm/config.json`。例如：

```json
{
  "disabled_providers": ["pip"],
  "provider_bonus": {
    "brew": 25,
    "cargo-install": -50
  }
}
```

- `disabled_providers` 用于排除 Provider，并会与 `--exclude` 指定的 ID 合并。
- `provider_bonus` 会在排序前为 Provider 的安装方案评分加上一个有正负号的整数。正数提高排名，负数降低排名。
- `--provider` 可进一步限制允许参与选择的 Provider。

配置加分只影响安装方案排序；它不会改变 Provider 的可用状态，也不保证 Provider 支持更新或卸载操作。

## 缓存扫描与清理

`wpm health` 会扫描当前用户主目录下的以下路径：

| 生态标签 | 路径 |
| --- | --- |
| Cargo | `~/.cargo/registry/src` |
| pip | `~/.cache/pip` |
| uv | `~/.cache/uv` |
| npm | `~/.npm/_cacache` |
| Go | `~/go/pkg/mod` |

扫描器会递归查找目录名类似“软件包名称加版本号”的目录，并按识别出的名称归组报告重复项。目录名包含版本信息时，按解析出的版本号组成部分排序；无法获得版本信息时，则使用修改时间作为后备排序依据。

默认情况下，该命令只报告扫描结果。`--clean` 会提出删除较旧实例，并在删除前请求确认；`--yes` 可跳过该提示。使用 `--clean --dry-run` 可检查目标，而不实际删除。清理仅限于扫描根目录中的合规目录，不会删除符号链接指向的目标。

清理前请检查列出的路径。扫描结果基于目录名称模式，而非包管理器的所有权记录；它不是通用磁盘清理工具。

## 开发

使用以下命令构建、测试并检查整个工作区：

```bash
cargo build --release --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
```

工作区由以下 Crate 组成：

| Crate | 职责 |
| --- | --- |
| `wraithpm-core` | Provider、候选包、安装方案和错误类型等共享定义。 |
| `wraithpm-providers` | 内置包管理器 Provider 实现。 |
| `wraithpm-router` | 安装方案排序与选择。 |
| `wraithpm-scan` | 缓存目录扫描、重复项归组和大小计算。 |
| `wraithpm-cli` | `wpm` 命令行应用程序。 |

## 许可证

WraithPM 使用 [BSD 3-Clause 许可证](./LICENSE)。
