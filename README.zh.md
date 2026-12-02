# WraithPM (`wpm`)

面向多包管理生态的命令行路由与健康检查工具（当前版本：`v0.1.1`）。

`wpm` 会对多套生态 Provider（`cargo-binstall`、`brew`、`npm` 以及支持 `uv` 的 `pip`）进行探测与打分排序，统一生成安装、更新与卸载计划，支持通过 `--dry-run` 安全预演，并提供 `health` 命令扫描与清理重复安装的旧版本包。

## 工作区结构

* `crates/wraithpm-cli`：命令行入口（`wpm`）与子命令调度。
* `crates/wraithpm-core`：核心数据结构、打分排序逻辑与重复项清理辅助函数。
* `crates/wraithpm-router`：候选路由与最优 Provider 选择。
* `crates/wraithpm-providers`：内置 Provider 实现（`cargo-binstall`、`brew`、`npm`、`pip` / `uv`）。
* `crates/wraithpm-scan`：包与目录扫描相关工具。
* `install.sh`：安装脚本，优先下载对应平台的预编译 Release 压缩包，若无对应资产则自动回退到 `cargo build --release` 从源码构建。

## 安装方式

### 一键安装脚本

```bash
curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v0.1.1/install.sh | bash
```

可设置的环境变量：

* `WRAITHPM_INSTALL_DIR`：二进制安装目录（默认 `/usr/local/bin`）。
* `WRAITHPM_VERSION`：目标版本号或分支标签（默认 `v0.1.1`）。
* `WRAITHPM_REPO`：GitHub 仓库路径（默认 `hchunhei81-cyber/wraithpm`）。

### 从源码构建

```bash
cargo build --release --manifest-path Cargo.toml -p wraithpm-cli
./target/release/wpm --version
```

## 命令行用法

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

### 常用示例

```bash
# 预演安装路由与命令选择
wpm -I ripgrep --dry-run

# 预演更新与卸载（顶层选项需写在子命令之前）
wpm -U fd --dry-run
wpm --dry-run rm fd

# 扫描重复包并预演或执行清理
wpm --dry-run health
wpm health --clean -y
```

## 开发与测试

```bash
cargo clippy --workspace --all-targets
cargo test --workspace
cargo build --workspace --release
```