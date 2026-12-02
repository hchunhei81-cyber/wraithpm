# WraithPM (`wpm`)

> **AI 声明：** 本项目及其文档可能使用 AI 辅助工具进行起草和编辑。使用前请仔细检查命令、评分结果及生成的输出。

> **告别猜测：到底是哪个包管理器安装了它？**
>
> 用一个 CLI 跨生态路由、更新和卸载受支持的全局开发工具。

WraithPM 是一款 Rust 命令行工具，可发现可用的包管理器 Provider、为安装计划排序，并扫描指定包目录中的重复版本。它在本地运行，无需守护进程。使用 `--dry-run` 可在执行受支持的操作前预览计划。

## 为什么选择 WraithPM

* **评分依据清晰可见。** WraithPM 根据产物类型、依赖数量和可选的 Provider 配置加分，为可用计划排序。
* **统一处理多个生态。** 通过一个接口使用 Rust、Homebrew、Go、Python、JavaScript 与 GitHub CLI 扩展 Provider 执行受支持的安装、更新和卸载操作。
* **执行前先预览。** `--dry-run` 可预览路由结果与命令；`wpm health --clean --dry-run` 可预览重复目录清理计划。
* **检查重复目录。** `wpm health` 会扫描用户主目录下指定的 Cargo、pip、uv、npm 与 Go 目录，并识别较旧的重复版本。

## 路由效果

以下是捕获此示例的环境中运行 `wpm -I git --dry-run` 的输出：

```text
[candidate] brew -> score=1005 (Homebrew bottle with 2 dependencies (config bonus +25)) | brew install git
[candidate] bun -> score=505 (Global bun CLI package installation) | bun add -g git
[candidate] npm -> score=500 (Global npm CLI package installation) | npm install -g git
[candidate] cargo-install -> score=50 (Compile from crates.io source via cargo install (config bonus -50)) | cargo install git
[winner] brew (score=1005): brew install git
[dry-run] skipped execution
```

分数是用于排序的依据，并非普遍适用的性能保证。上述结果包含捕获环境中的 Provider 加分；实际结果会随可用 Provider、软件包元数据和用户配置而变化。执行前请检查所选命令；需要仅预览而不执行时，请使用 `--dry-run`。

## 与同类工具的定位

这些工具的主要用途各不相同；下表用于概括定位，并非逐项功能兼容性矩阵。

| 工具 | 主要用途 | WraithPM 的定位 |
| --- | --- | --- |
| **WraithPM** | 在可用 Provider 之间路由受支持的软件包安装；预览评分并扫描指定目录中的重复版本。 | 提供包路由与重复项检查入口。 |
| **mise** | 管理项目和环境中的语言运行时与工具版本。 | WraithPM 路由包管理器操作，并非运行时版本管理器。 |
| **topgrade** | 编排已安装系统工具与包管理器的升级。 | WraithPM 着重于安装计划排序，并支持预览单个软件包操作。 |
| **Homebrew** | 通过 Homebrew 生态安装和管理软件包。 | Homebrew 是 WraithPM 的一个 Provider，与其他生态的 Provider 并列。 |

## 支持的 Provider

CLI 内置以下 Provider：

* Rust：`cargo-binstall`、`cargo-install`
* Homebrew：`brew`
* Go：`go`
* Python：`uv`、`pip`、`pipx`
* JavaScript：`npm`、`pnpm`、`bun`
* GitHub CLI 扩展：`gh-ext`

只有所需命令行工具已安装的 Provider 才会参与操作。可用 `--provider` 仅允许指定 Provider ID，或用 `--exclude` 排除 Provider。

## 安装

### 安装脚本

```bash
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v0.1.2/install.sh | bash
```

安装脚本支持以下环境变量：

* `WRAITHPM_INSTALL_DIR`：目标安装目录（默认：`/usr/local/bin`）。
* `WRAITHPM_VERSION`：要安装的 Release 标签（默认：`v0.1.2`）。
* `WRAITHPM_REPO`：GitHub 仓库路径（默认：`hchunhei81-cyber/wraithpm`）。

### 从源码构建

```bash
cargo build --release -p wraithpm-cli
./target/release/wpm --version
```

## 命令行用法

```text
Usage: wpm [OPTIONS] [COMMAND]

Commands:
  install       安装软件包
  update        更新软件包
  rm            移除 / 卸载软件包
  health        扫描重复包并可选择删除旧版本
  check-update  检查 GitHub Releases 中是否有新版 wpm
  self-update   下载并安装最新的 wpm Release 二进制文件

Options:
  -I, --install <PACKAGE>     安装软件包
  -U, --update <PACKAGE>      更新软件包
      --provider <PROVIDERS>  限定 Provider ID（逗号分隔）
      --exclude <EXCLUDE>     排除 Provider ID（逗号分隔）
      --dry-run               预览操作，不执行命令或删除文件
  -y, --yes                   跳过确认提示
```

### 常用示例

```bash
# 预览自动路由结果
wpm -I ripgrep --dry-run

# 仅使用指定后端安装
wpm --provider brew,cargo-binstall install ripgrep --dry-run

# 更新或卸载软件包
wpm update fd --dry-run
wpm rm fd --dry-run

# 扫描重复包目录；删除前先预览清理计划
wpm health
wpm health --clean --dry-run
wpm health --clean --yes

# 检查并安装更新版 WraithPM
wpm check-update
wpm self-update --dry-run
```

## Provider 配置

WraithPM 可选读取 `~/.config/wraithpm/config.json`。`disabled_providers` 用于禁用 Provider，`provider_bonus` 为相应 Provider 的安装计划增加分数：

```json
{
  "disabled_providers": ["pip"],
  "provider_bonus": {
    "brew": 25
  }
}
```

命令行排除项会与配置中的禁用 Provider 合并。`--provider` 还可进一步限制参与安装路由的 Provider。

## 健康检查扫描

`wpm health` 会检查当前用户主目录下指定的目录：Cargo Registry 源码、pip 与 uv 缓存、npm 缓存以及 Go 模块缓存。它会按目录名和类似版本号的目录名识别重复项。使用 `--clean` 可在确认后删除重复项中的旧目录；使用 `--dry-run` 可先预览清理计划。

## 开发

```bash
cargo check --workspace
cargo clippy --workspace --all-targets
cargo test --workspace
cargo build --workspace --release
```

## 许可证

WraithPM 使用 [BSD 3-Clause 许可证](./LICENSE)。
