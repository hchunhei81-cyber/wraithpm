# WraithPM (`wpm`)

WraithPM 是一款以 Rust 编写的多生态包管理器路由与健康检查命令行工具（当前版本：`v0.1.2`）。它会发现系统中可用的包管理器后端、为安装候选方案排序，并扫描常见包缓存中的重复版本。可使用 `--dry-run` 在执行前预览支持的操作。

## 工作区结构

* `crates/wraithpm-cli`：`wpm` 命令行入口。
* `crates/wraithpm-core`：共享 Provider Trait、包候选项、安装计划、产物类型与错误类型。
* `crates/wraithpm-router`：确定性安装计划排序与选择。
* `crates/wraithpm-providers`：内置包管理器 Provider。
* `crates/wraithpm-scan`：包目录扫描与重复版本检测。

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

`wpm health` 会检查当前用户主目录下常见的 Cargo、pip、uv、npm 与 Go 包目录/缓存。使用 `--clean` 可在确认后删除重复项中的旧目录；使用 `--dry-run` 可先预览清理计划。

## 开发

```bash
cargo check --workspace
cargo clippy --workspace --all-targets
cargo test --workspace
cargo build --workspace --release
```

## 许可证

WraithPM 使用 [BSD 3-Clause 许可证](./LICENSE)。
