# WraithPM (`wpm`)

> **跨包管理器的幽灵代理与智能路由器。**

[English](./README.md) | 简体中文

WraithPM (`wpm`) 是一个基于 Rust 构建的高性能多生态包管理器路由与磁盘健康检查工具。它不会取代你现有的包管理器，也不接管独立的目录结构，而是作为一层轻量级代理——并行探测本机可用的包管理器，按**端到端安装时间**对候选方案进行评分，并直接委派给最优工具执行安装。

## 目录

* [为什么选择 WraithPM？](#为什么选择-wraithpm)

* [核心特性](#核心特性)

* [架构与工作区结构](#架构与工作区结构)

* [路由与评分机制](#路由与评分机制)

* [支持的提供者（Providers）](#支持的提供者providers)i

* [安装与构建](#安装与构建)

* [使用指南](#使用指南)

  * [智能路由安装 (`wpm install`)](#智能路由安装-wpm-install)

  * [全局健康检查 (`wpm health`)](#全局健康检查-wpm-health)

* [路线图](#路线图)

* [许可证](#许可证)

## 为什么选择 WraithPM？

现代开发者的机器上往往同时安装了多个包管理器（如 `cargo`、`brew`、`npm`、`uv`、`pip` 等）。安装单个 CLI 工具时，常常需要手动权衡：

* 应该用 Cargo 从源码编译，还是直接下载预编译二进制？

* Homebrew 是否有现成且依赖较少的 bottle，还是通过 `npm` / `uv` 全局安装更快？

* 跨多个生态缓存目录中，究竟堆积了多少同一包名的重复版本副本？

WraithPM 的核心目标不是单纯寻找“最快的下载源”，而是优化**端到端总耗时**。即便在普通网络环境下，直接获取预编译二进制也几乎总是远快于本地从源码编译整棵依赖树。

## 核心特性

* **多提供者并行探测**：使用作用域线程（`std::thread::scope`）并行探测所有可用包管理器，并通过 `OnceLock` 在进程生命周期内缓存工具存在性检测结果。

* **产物形态感知的路由引擎**：优先选择预编译二进制，其次为托管/脚本安装，最后才考虑源码编译，同时对重度依赖树进行扣分惩罚。

* **零目录接管**：不劫持符号链接、shim 或安装前缀——仅生成干净的 `argv` 参数列表，直接交由原生包管理器执行。

* **透明的决策输出**：在执行前清晰打印每个候选方案的得分、产物分类、依赖数量、最终 `argv` 命令以及人类可读的选择理由。

* **并行缓存与重复项扫描**：利用 `rayon` 与 `jwalk` 并行遍历各生态缓存根目录，自动聚合同名多版本实例并估算可回收磁盘空间。

## 架构与工作区结构

WraithPM 采用模块化的 Rust Workspace 架构，职责边界清晰：

```
wraithpm/
├── Cargo.toml                 # Workspace 根配置文件
├── wraithpm-cli/              # 二进制入口 (`wpm`)：CLI 参数解析与终端输出
│   └── src/main.rs
├── wraithpm-core/             # 核心 Trait (`Provider`)、领域模型与错误定义
│   └── src/lib.rs
├── wraithpm-providers/        # 各包管理器后端实现 (`cargo-binstall`、`brew`、`npm`、`pip`/`uv`)
│   └── src/lib.rs
├── wraithpm-router/           # 候选方案评分、排序与最优选择逻辑
│   └── src/lib.rs
└── wraithpm-scan/             # 并行文件系统扫描器与重复包检测器
    └── src/lib.rs

```

### 各 Crate 职责说明

| Crate | 职责 | 
| ----- | ----- | 
| **`wraithpm-cli`** | `wpm` 可执行文件入口（基于 `clap` derive）。负责协调并行探测、带缓冲的标准输出、执行安装计划以及运行健康检查。 | 
| **`wraithpm-core`** | 定义 `Provider`、`PackageCandidate`、`InstallPlan`、`ArtifactKind` 和 `Error`。强制使用 `argv` 数组执行命令，避免 Shell 拼接风险。 | 
| **`wraithpm-providers`** | 实现具体的 `Provider` 后端，缓存二进制可用性探测（`OnceLock`）并解析原生 CLI 的元数据输出。 | 
| **`wraithpm-router`** | 根据 `PackageCandidate` 元数据计算确定性分数，并将 `InstallPlan` 按优先级从高到低排序。 | 
| **`wraithpm-scan`** | 使用 `rayon` 和 `jwalk` 遍历生态缓存目录（如 `~/.cargo/registry/src`、`~/.cache/pip` 等），汇总重复的包版本实例。 | 

## 路由与评分机制

当你运行 `wpm install <name>` 时，每个可用的 Provider 都会探测 `<name>`，并将产物归类为以下四种 `ArtifactKind` 等级之一：

| 产物类型 (`ArtifactKind`) | 基础分 | 说明 | 
| ----- | ----- | ----- | 
| `PrebuiltBinary` (`prebuilt`) | `1000` | 预编译原生二进制，零本地编译（如 `cargo-binstall`、Homebrew bottle）。 | 
| `ScriptInstall` (`script`) | `500` | 托管运行时或脚本式安装（如 `npm -g`、`uv tool install`、`pip --user`）。 | 
| `SourceBuild` (`source`) | `100` | 需要本地从源码编译构建（如无 bottle 的 Homebrew formula）。 | 
| `Unknown` (`unknown`) | `0` | 无法确定产物形态时的兜底分类。 | 

### 评分公式

每个候选方案的最终得分采用饱和算术（Saturating Arithmetic）计算，防止整数溢出：

$$
\text{score} = \text{base\_score} - (\text{dependency\_count} \times 10)
$$

所有方案按分数降序排列，得分最高的方案将作为子进程直接以 `argv` 形式执行，并继承当前终端的标准输入/输出流。

## 支持的提供者（Providers）

| Provider ID | 底层 CLI 工具 | 产物分类 | 执行策略 | 
| ----- | ----- | ----- | ----- | 
| `cargo-binstall` | `cargo`、`cargo-binstall` | `PrebuiltBinary` | `cargo binstall --no-confirm --disable-strategies compile <name> [--version=<ver>]` | 
| `brew` | `brew` | 有 bottle 为 `PrebuiltBinary`，否则为 `SourceBuild` | `brew install <name>` | 
| `npm` | `npm` | `ScriptInstall` | `npm install -g <name>` | 
| `pip` | `uv`（优先）、`pip3` 或 `pip` | `ScriptInstall` | `uv tool install <name>` 或 `pip[3] install --user <name>` | 

## 安装与构建

### 环境要求

* **Rust 工具链**（2021 Edition 或更新版本）与 Cargo

* `PATH` 中至少安装了一个受支持的包管理器（`cargo-binstall`、`brew`、`npm`、`uv`、`pip3` 或 `pip`）

### 从源码构建

```
git clone <your-repo-url>
cd wraithpm
cargo build --release --workspace

```

编译生成的二进制文件位于 `target/release/wpm`。你也可以直接安装到本地 `PATH`：

```
cargo install --path wraithpm-cli

```

## 使用指南

### 智能路由安装 (`wpm install`)

并行探测所有可用提供者，查看评分排序结果，并通过最优后端自动安装：

```
wpm install ripgrep

```

示例输出：

```
[probe] looking for `ripgrep` across 4 providers
  score= 1000  cargo-binstall  prebuilt    deps=0
  score=  990  brew            prebuilt    deps=1

[plan]   cargo binstall --no-confirm --disable-strategies compile ripgrep --version=14.1.0
[reason] prebuilt binary via cargo-binstall, no source compile

[done] installed `ripgrep` via cargo-binstall

```

### 全局健康检查 (`wpm health`)

并行扫描默认的生态缓存目录（`~/.cargo/registry/src` 和 `~/.cache/pip`），识别重复包版本并统计预计可释放的空间：

```
wpm health

```

默认情况下，`wpm health` 以 `--dry-run true` 模式运行，不会删除任何文件：

```
[scan] 2 roots, parallel
  - cargo  /Users/you/.cargo/registry/src
  - pip    /Users/you/.cache/pip
[scan] found 142 package instances
[duplicates] 12 groups

  syn                      (3 instances)
    cargo  2.0.72         /Users/you/.cargo/registry/src/.../syn-2.0.72
    cargo  2.0.77         /Users/you/.cargo/registry/src/.../syn-2.0.77
    cargo  2.0.85         /Users/you/.cargo/registry/src/.../syn-2.0.85

[total] ~48.3 MiB reclaimable
[dry-run] no files removed. (clean mode is next TODO)

```

## 路线图

* \[ \] **交互式与自动清理（`wpm health --dry-run false`）**：在保留当前活跃版本的前提下安全清理旧版重复缓存。

* \[ \] **`cargo-binstall` 的 GitHub Releases 校验**：在锁定 `--disable-strategies compile` 前验证实际是否存在可用的预编译发布资产。

* \[ \] **扩展更多生态扫描根与提供者**：支持 `pnpm`、`yarn`、`pipx`、`winget`、`scoop` 以及 `apt`/`dnf` 的缓存扫描与安装路由。

* \[ \] **可配置的评分权重与提供者偏好**：支持通过配置文件自定义产物权重或固定首选包管理器。

## 许可证

采用 MIT 许可证 或 Apache-2.0 许可证（任选其一）。