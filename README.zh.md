# WraithPM

<p>
  <strong>多生态包管理路由与缓存健康检查工具</strong><br/>
  <code>wpm</code> 可跨多个开发工具生态探测、排序并执行软件包操作。
</p>

> **AI 声明：** 本项目的开发与文档编写可能使用 AI 辅助工具。AI 生成的内容可能不完整或有误。请在依赖命令、软件包方案或清理目标前自行检查。

WraithPM 是一款本地运行的 Rust 命令行工具，可以：

- 探测受支持的包管理器，
- 排序软件包安装候选方案，
- 预览或执行安装、更新和卸载命令，
- 列出 Provider 的可用状态，
- 扫描指定缓存目录中的重复软件包版本，
- 更新或卸载 `wpm` 本身。

WraithPM 是路由工具，不是包管理器数据库；它不会记录软件包最初由哪个管理器安装。

## 目录

- [为什么使用 WraithPM](#为什么使用-wraithpm)
- [安装](#安装)
- [快速上手](#快速上手)
- [命令参考](#命令参考)
- [Provider 路由](#provider-路由)
- [Provider 配置](#provider-配置)
- [缓存健康检查](#缓存健康检查)
- [更新与卸载 WraithPM](#更新与卸载-wraithpm)
- [机器可读输出](#机器可读输出)
- [开发](#开发)
- [安全说明](#安全说明)
- [许可证](#许可证)

## 为什么使用 WraithPM

| 能力 | 功能 |
| --- | --- |
| 跨生态安装路由 | 查询可用 Provider，并为候选方案显示评分与命令预览。 |
| 确定性选择 | 得分最高的方案优先；相同时按 Provider ID 和软件包名称排序。 |
| Provider 控制 | 可在单次命令中包含或排除 Provider，也可在配置中全局禁用。 |
| 安全预览 | `--dry-run` 可预览安装、更新、卸载、缓存清理和自更新操作。 |
| 缓存检查 | 扫描 Cargo、pip、uv、npm 和 Go 缓存中的重复版本目录。 |
| Release 维护 | 检查 GitHub Releases，并通过 SHA-256 校验自更新压缩包。 |
| 本地优先 | 路由与配置在本地运行；Provider 探测会调用各自的工具或注册表。 |

## 安装

### 安装 Release

安装脚本会下载经过 SHA-256 校验的 Release 压缩包。默认仓库是 `hchunhei81-cyber/wraithpm`，默认安装目录是 `$HOME/.local/bin`。

```bash
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v1.0.8/install.sh | bash
```

安装脚本环境变量：

| 环境变量 | 默认值 | 用途 |
| --- | --- | --- |
| `WRAITHPM_INSTALL_DIR` | `$HOME/.local/bin` | `wpm` 可执行文件的目标目录 |
| `WRAITHPM_VERSION` | `v1.0.8` | 要下载的 Release 标签 |
| `WRAITHPM_REPO` | `hchunhei81-cyber/wraithpm` | `owner/repo` 格式的 GitHub 仓库 |

将指定版本安装到用户目录：

```bash
export WRAITHPM_VERSION=v1.0.8
export WRAITHPM_INSTALL_DIR="$HOME/.local/bin"
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v1.0.8/install.sh | bash
```

安装脚本目前支持：

| 操作系统 | 架构 |
| --- | --- |
| macOS | Apple Silicon（`arm64`） |
| Linux | `x86_64` |
| Linux | `aarch64` / `arm64` |

脚本未提供 Intel macOS 安装包；不受支持的平台请从源码构建。

### 从源码构建

```bash
git clone https://github.com/hchunhei81-cyber/wraithpm.git
cd wraithpm
cargo build --release --workspace
./target/release/wpm --version
```

直接运行构建产物：

```bash
target/release/wpm providers
```

## 快速上手

```bash
# 预览最佳安装方案
wpm install ripgrep --dry-run

# 简写形式
wpm -I ripgrep --dry-run

# 一次安装时只允许指定 Provider
wpm --provider brew,cargo-binstall install ripgrep --dry-run

# 一次更新时排除指定 Provider
wpm --exclude pip,pipx update ripgrep --dry-run

# 预览软件包更新或卸载
wpm update fd --dry-run
wpm rm fd --dry-run

# 列出 Provider 与可用状态
wpm providers

# 扫描缓存目录
wpm health

# 筛选重复项并预览清理
wpm health --package ripgrep --clean --dry-run

# 检查并预览 WraithPM 更新
wpm check-update
wpm self-update --dry-run
```

## 命令参考

| 命令 | 说明 |
| --- | --- |
| `wpm install <PACKAGE>` | 探测 Provider 并执行得分最高的安装方案。 |
| `wpm -I <PACKAGE>` | `install` 的简写形式。 |
| `wpm update <PACKAGE>` | 使用第一个可用且支持更新的软件包管理器。 |
| `wpm -U <PACKAGE>` | `update` 的简写形式。 |
| `wpm rm <PACKAGE>` | 使用第一个可用且支持卸载的软件包管理器。 |
| `wpm rm --self` | 预览或卸载当前正在运行的 `wpm` 可执行文件。 |
| `wpm health` | 扫描重复软件包目录，不删除文件。 |
| `wpm providers` | 列出已注册 Provider 及所需工具是否可用。 |
| `wpm check-update` | 比较本地版本与 GitHub Releases 最新版本。 |
| `wpm self-update` | 校验并替换 `wpm` 二进制文件。 |
| `wpm help [COMMAND]` | 显示顶层或子命令帮助。 |

### 选项

| 选项 | 适用范围 | 说明 |
| --- | --- | --- |
| `-I`、`--install <PACKAGE>` | 顶层 | 使用简写方式安装软件包。 |
| `-U`、`--update <PACKAGE>` | 顶层 | 使用简写方式更新软件包。 |
| `--provider <ID[,ID...]>` | 软件包操作 | 仅允许列出的 Provider ID。 |
| `--exclude <ID[,ID...]>` | 软件包操作 | 跳过列出的 Provider ID。 |
| `--dry-run` | 安装、更新、卸载、缓存清理、自更新 | 预览，不执行命令或删除文件。 |
| `-y`、`--yes` | 卸载、缓存清理、自更新 | 跳过确认提示。 |
| `--json` | `providers` | 在支持 JSON 的命令中输出机器可读格式。 |
| `--clean` | `health` | 提议删除符合条件的较旧重复目录。 |
| `--package <NAME>` | `health` | 按软件包名称的不区分大小写子串筛选重复组。 |
| `--self` | `rm` | 卸载 WraithPM 可执行文件，而不是软件包。 |
| `-h`、`--help` | CLI 和子命令 | 显示帮助。 |
| `-V`、`--version` | CLI | 显示 WraithPM 版本。 |

顶层的 `--dry-run` 和 `--yes` 也可与子命令组合使用。请以已安装版本的子命令帮助为准：

```bash
wpm --help
wpm install --help
wpm health --help
wpm self-update --help
```

## Provider 路由

### 安装评分

安装路由会依次执行：

1. 根据 `--provider`、`--exclude` 和本地配置过滤 Provider，
2. 保留所需工具可用的 Provider，
3. 对请求的软件包进行探测，
4. 要求每个 Provider 创建安装方案，
5. 加上本地配置中的 Provider 加分，
6. 按得分从高到低排序，
7. 得分相同时按 Provider ID 和软件包名称排序。

评分只是一种路由提示，不保证速度、质量、兼容性或软件包的新鲜度。

### 更新与卸载行为

WraithPM 不维护软件包归属数据库，也不会检查软件包最初由哪个管理器安装。执行 `update` 或 `rm` 时，它会先应用 `--provider`、`--exclude` 和配置中的筛选条件，再按内置顺序遍历 Provider；不可用的 Provider 会被跳过。第一个可用且能为该操作构造命令的 Provider 会胜出。这里的“支持”表示能生成命令，并不代表 WraithPM 已确认软件包确实安装在该管理器中。

对于 `update`，WraithPM 会把生成的命令交给统一的命令执行器。使用 `--dry-run` 时只打印命令，不会执行。如果没有可用 Provider 能生成更新命令，WraithPM 会报错并以失败状态退出。选定 Provider 的命令执行失败后，不会再尝试其他 Provider。

对于 `rm`，WraithPM 会先打印卸载命令方案；除非指定 `--yes`，否则执行前会要求确认。使用 `--dry-run` 时会打印方案，并跳过确认和实际执行。如果没有可用 Provider 能生成卸载命令，WraithPM 会报错并以失败状态退出。与 `update` 一样，它不会对 Provider 评分，也不会在选定 Provider 后回退尝试其他 Provider。

这与 `install` 不同：安装会收集并评分各 Provider 的候选方案，再根据排名最高的候选方案构造安装命令；更新和卸载则直接使用第一个能构造相应命令的可用 Provider，不会重新进行安装评分。

如果归属管理器很重要，可使用 `--provider` 缩小范围：

```bash
wpm --provider brew update ripgrep --dry-run
wpm --provider brew rm ripgrep --dry-run
```

### 支持的 Provider ID

只有所需命令行工具可用的 Provider 才会参与路由。

| 生态 | Provider ID |
| --- | --- |
| Rust | `cargo-binstall`、`cargo-install` |
| macOS Homebrew | `brew` |
| Go | `go` |
| Python | `uv`、`pip`、`pipx` |
| JavaScript | `npm`、`pnpm`、`bun` |
| GitHub CLI 扩展 | `gh-ext` |
| Windows Package Manager | `winget` |
| Nix | `nix` |
| Conda | `conda` |
| Linux Flatpak | `flatpak` |
| Linux Snap | `snap` |
| RubyGems | `gem` |
| LuaRocks | `luarocks` |

查看当前机器上的可用状态：

```bash
wpm providers
wpm providers --json
```

## Provider 配置

WraithPM 可读取以下用户配置：

```text
~/.config/wraithpm/config.json
```

示例：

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

- `disabled_providers` 会与 `--exclude` 指定的 ID 合并。
- `provider_bonus` 会为安装方案评分添加一个有符号整数。
- 正数提高 Provider 排名，负数降低排名。
- `--provider` 可进一步限制路由范围。
- 加分只影响安装排序，不改变 Provider 可用状态，也不保证 Provider 支持更新或卸载。

## 缓存健康检查

`wpm health` 会递归扫描当前用户主目录下的以下目录：

| 生态 | 扫描根目录 |
| --- | --- |
| Cargo | `~/.cargo/registry/src` |
| pip | `~/.cache/pip` |
| uv | `~/.cache/uv` |
| npm | `~/.npm/_cacache` |
| Go | `~/go/pkg/mod` |

程序会将目录名视为“软件包名 + 版本”并归组。计算清理候选项时，较新的实例会保留，较旧实例会标记为 `[prune]`。

```bash
# 报告重复项
wpm health

# 筛选名称中包含 ripgrep 的重复组
wpm health --package ripgrep

# 预览清理目标
wpm health --clean --dry-run

# 清理且不显示确认提示
wpm health --clean --yes
```

缓存清理会：

- 限制在已知扫描根目录中，
- 排除符号链接，
- 报告预计可释放字节数，
- 在未使用 `--yes` 时请求确认，
- 并可通过 `--dry-run` 预览。

扫描结果基于目录名称模式，不读取包管理器的所有权数据库。它是重复缓存检查工具，不是通用磁盘清理工具。清理前请检查 `[keep]` 和 `[prune]` 路径。

## 更新与卸载 WraithPM

### 检查更新

```bash
wpm check-update
```

该命令会查询 GitHub Releases 中的最新版本。可使用 `WRAITHPM_REPO` 指定仓库：

```bash
WRAITHPM_REPO=hchunhei81-cyber/wraithpm wpm check-update
```

### 预览并执行自更新

```bash
wpm self-update --dry-run
wpm self-update --yes
```

自更新支持 macOS 和 Linux 上的受支持预构建平台。程序会下载 Release 压缩包及 `.sha256` 校验文件，校验压缩包，解压 `wpm`，然后替换已解析的可执行文件。

可显式指定自更新目标：

```bash
WRAITHPM_BIN_PATH="$HOME/.local/bin/wpm" wpm self-update --dry-run
```

### 卸载 WraithPM 本身

```bash
wpm rm --self --dry-run
wpm rm --self --yes
```

WraithPM 会拒绝删除受保护系统前缀中的二进制文件，包括 `/bin`、`/usr/bin`、`/sbin`、`/usr/sbin`、`/System` 和 `/Library/Apple`。

## 机器可读输出

目前受支持的 JSON 输出为 Provider 列表：

```bash
wpm providers --json
```

示例结构：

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

## 开发

构建、测试并检查整个工作区：

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

构建 Release：

```bash
cargo build --release --workspace
```

### 工作区结构

| Crate | 职责 |
| --- | --- |
| `wraithpm-core` | Provider、候选包、方案与错误等共享类型 |
| `wraithpm-providers` | 内置包管理器 Provider 实现 |
| `wraithpm-router` | 确定性安装方案排序与选择 |
| `wraithpm-scan` | 缓存根目录扫描、重复项归组与大小计算 |
| `wraithpm-cli` | `wpm` 命令行应用 |

## 安全说明

- 安装、更新、卸载、清理或自更新前请使用 `--dry-run`。
- 批准操作前检查候选方案和 `[prune]` 路径。
- Provider 与软件包名称会传递给本地命令；归属管理器很重要时请限制 Provider。
- 缓存清理不会通过管理器数据库推断软件包归属。
- 自更新会校验下载文件的 SHA-256，但仍需网络访问及替换二进制文件的权限。
- `WRAITHPM_REPO` 必须使用 `owner/repo` 格式。

## 许可证

WraithPM 使用 [BSD 3-Clause 许可证](./LICENSE)。
