(function () {
  "use strict";

  const SITE_DATA = {
    en: {
      langBtn: "中文",
      pageTitle: "WraithPM (wpm): Multi-ecosystem package router",
      aiDisclaimer: "AI-assisted project and documentation: review commands and generated output before use.",
      title: "Multi-ecosystem package router",
      desc: "Route global developer-tool installs, rank plans, and audit duplicate caches.",
      ctaInstall: "Install v1.0.8",
      ctaReplay: "Interactive dry-run",
      ctaRelease: "GitHub release",
      tags: [
        { k: "Target", v: "aarch64-apple-darwin" },
        { k: "Modes", v: "install / update / rm / health" },
        { k: "Filters", v: "--provider / --exclude" }
      ],
      termTitle: "wpm v1.0.8 routing preview",
      termBadge: "Score 1005",
      heroLines: [
        { cls: "term-accent", text: "$ wpm -I git --dry-run" },
        { cls: "term-ink", text: "[candidate] brew -> score=1005 (Homebrew bottle with 2 dependencies (config bonus +25)) | brew install git" },
        { cls: "term-ink", text: "[candidate] bun -> score=505 (Global bun CLI package installation) | bun add -g git" },
        { cls: "term-ink", text: "[candidate] npm -> score=500 (Global npm CLI package installation) | npm install -g git" },
        { cls: "term-ink", text: "[candidate] cargo-install -> score=50 (Compile from crates.io source via cargo install (config bonus -50)) | cargo install git" },
        { cls: "term-accent", text: "[winner] brew (score=1005): brew install git" },
        { cls: "term-muted", text: "[dry-run] skipped execution" }
      ],
      nav: {
        navWorkflow: "Workflow",
        navComparison: "Compare",
        navFeatures: "Features",
        navArchitecture: "Architecture",
        navReplay: "Dry-Run",
        navRoadmap: "Roadmap",
        navDocs: "Docs"
      },
      metrics: [
        { val: "11", label: "Built-in providers" },
        { val: "1000", label: "Prebuilt base score" },
        { val: "5", label: "Workspace crates" },
        { val: "v1.0.8", label: "Current release" }
      ],
      workflow: {
        title: "From package query to clean cleanup in four steps",
        desc: "Provider discovery, deterministic plan ranking, dry-run command preview, and duplicate cleanup.",
        steps: [
          { num: "01", stage: "Probe", title: "Probe providers", desc: "Checks installed backends and builds plans for providers that can handle the package.", cmd: "wpm -I ripgrep --dry-run" },
          { num: "02", stage: "Score", title: "Rank and select", desc: "Ranks plans by provider score and applies any configured provider bonus.", cmd: "score + provider bonus" },
          { num: "03", stage: "Plan", title: "Preview or run", desc: "Prints exact argv plans under --dry-run or executes install, update, and rm.", cmd: "wpm -U fd --dry-run" },
          { num: "04", stage: "Health", title: "Audit duplicates", desc: "Keeps newest duplicate entries and marks older copies reclaimable.", cmd: "wpm --dry-run health" }
        ]
      },
      comparison: {
        title: "Different tools, different jobs",
        desc: "A high-level comparison of primary focus, not a feature-by-feature compatibility matrix.",
        headers: ["Tool", "Primary focus", "Where WraithPM fits"],
        rows: [
          ["WraithPM", "Route supported package installs across available providers; preview scores and scan selected directories for duplicate versions.", "The package-routing and duplicate-inspection interface."],
          ["mise", "Manage language runtimes and tool versions across projects and environments.", "WraithPM routes package-manager operations; it is not a runtime-version manager."],
          ["topgrade", "Orchestrate upgrades for installed system tools and package managers.", "WraithPM emphasizes ranked install routing and previewing individual package actions."],
          ["Homebrew", "Install and manage packages through the Homebrew ecosystem.", "Homebrew is one of WraithPM's providers, alongside providers from other ecosystems."]
        ]
      },
      features: {
        title: "Built for speed, predictability, and disk hygiene",
        desc: "Explore provider routing, configuration, self-updates, and duplicate package inspection.",
        searchPlaceholder: "Search capabilities (brew, dry-run, health)",
        items: [
          { id: "01", title: "Multi-provider routing", desc: "Includes 11 providers for Rust, Homebrew, Go, Python, JavaScript, and GitHub CLI extensions.", tag: "Active" },
          { id: "02", title: "Artifact-aware scoring", desc: "Ranks prebuilt binaries highest (1000 base), script installs next (500), and source builds lower, adjusted by dependency count.", tag: "Core" },
          { id: "03", title: "Dry-run preview", desc: "Inspect candidate scores, selected commands, and cleanup targets before execution or deletion.", tag: "Preview" },
          { id: "04", title: "Duplicate health cleanup", desc: "Groups duplicate instances, preserves the newest version, and previews or removes older reclaimable entries.", tag: "Health" },
          { id: "05", title: "Verified self-update", desc: "Checks GitHub Releases and verifies the downloaded archive with SHA-256 before replacing the wpm binary.", tag: "Updated" },
          { id: "06", title: "Provider filters and config", desc: "Use --provider, --exclude, disabled_providers, and provider_bonus to control routing.", tag: "Config" }
        ]
      },
      architecture: {
        title: "Five crates with clear boundaries",
        desc: "Select any layer in the workspace stack to inspect its responsibilities, types, and runtime role.",
        notePrefix: "Workspace path: ",
        nodes: [
          {
            id: "cli",
            layer: "Binary layer",
            name: "wraithpm-cli",
            role: "CLI and subcommands",
            title: "wraithpm-cli (wpm binary)",
            desc: "Parses install, update, rm, health, check-update, and self-update commands, plus provider filters and dry-run options.",
            chips: ["install", "update", "health", "check-update", "self-update"],
            path: "crates/wraithpm-cli/src/main.rs"
          },
          {
            id: "router",
            layer: "Decision layer",
            name: "wraithpm-router",
            role: "Scoring and ranking",
            title: "wraithpm-router",
            desc: "Ranks installation plans deterministically and selects the highest-scoring candidate.",
            chips: ["Candidate Rank", "ArtifactKind", "InstallPlan"],
            path: "crates/wraithpm-router/src/lib.rs"
          },
          {
            id: "providers",
            layer: "Backend layer",
            name: "wraithpm-providers",
            role: "11 package providers",
            title: "wraithpm-providers",
            desc: "Exposes default_providers() for Rust, Homebrew, Go, Python, JavaScript, and GitHub CLI extension tools.",
            chips: ["cargo", "brew", "go", "Python", "Node.js", "gh-ext"],
            path: "crates/wraithpm-providers/src/lib.rs"
          },
          {
            id: "scan",
            layer: "Inspection layer",
            name: "wraithpm-scan",
            role: "Duplicate scanner",
            title: "wraithpm-scan",
            desc: "Scans package directories and groups duplicate versions so older instances can be surfaced as reclaimable.",
            chips: ["Duplicates", "Reclaimable Bytes", "Version Ordering"],
            path: "crates/wraithpm-scan/src/lib.rs"
          },
          {
            id: "core",
            layer: "Foundation layer",
            name: "wraithpm-core",
            role: "Shared domain types",
            title: "wraithpm-core",
            desc: "Defines the shared Provider trait, package candidates, install plans, artifact kinds, and errors.",
            chips: ["Provider Trait", "PackageCandidate", "InstallPlan", "Error"],
            path: "crates/wraithpm-core/src/lib.rs"
          }
        ]
      },
      replay: {
        title: "Dry-run command and health replay",
        desc: "Step through example wpm v1.0.8 output for installation routing, provider filters, and duplicate health checks.",
        nextBtn: "Next line",
        allBtn: "Show full",
        switchBtn: "Switch scenario",
        resetBtn: "Reset",
        scenarios: [
          {
            cmd: "wpm -I git --dry-run",
            hint: "Scenario 1/3: Captured git routing output (includes local provider bonuses)",
            lines: [
              "[candidate] brew -> score=1005 (Homebrew bottle with 2 dependencies (config bonus +25)) | brew install git",
              "[candidate] bun -> score=505 (Global bun CLI package installation) | bun add -g git",
              "[candidate] npm -> score=500 (Global npm CLI package installation) | npm install -g git",
              "[candidate] cargo-install -> score=50 (Compile from crates.io source via cargo install (config bonus -50)) | cargo install git",
              "[winner] brew (score=1005): brew install git",
              "[dry-run] skipped execution"
            ]
          },
          {
            cmd: "wpm --dry-run rm fd",
            hint: "Scenario 2/3: Preview fd removal",
            lines: [
              "[plan] \"brew\" \"uninstall\" \"fd\"",
              "[dry-run] skipped uninstall for 'fd'"
            ]
          },
          {
            cmd: "wpm --dry-run health",
            hint: "Scenario 3/3: Duplicate health check",
            lines: [
              "Scanning package installations for duplicates...",
              "Keeping newest version per duplicate group; marking older entries reclaimable.",
              "Found 0 duplicate group(s), 0 older instance(s) (~0 bytes)."
            ]
          }
        ]
      },
      roadmap: {
        title: "WraithPM v1.0.8: current capabilities",
        desc: "The current release includes expanded provider coverage, configurable routing, and verified self-updates.",
        items: [
          { phase: "Routing", title: "11 built-in providers", desc: "Route across Rust, Homebrew, Go, Python, JavaScript, and GitHub CLI extension providers.", badge: "Available" },
          { phase: "Control", title: "Provider filters and preferences", desc: "Select or exclude provider IDs at the CLI and adjust provider scores in the user config file.", badge: "Available" },
          { phase: "Updates", title: "Release check and verified self-update", desc: "Check GitHub Releases and install a newer binary after validating its SHA-256 checksum.", badge: "Available" }
        ]
      },
      quickstart: {
        title: "Install wpm v1.0.8",
        desc: "Uses prebuilt release tarballs when available and falls back to cargo build --release automatically.",
        windowsNote: "Windows: Run the PowerShell command below in PowerShell (not Command Prompt). It verifies the release checksum, installs under %LOCALAPPDATA%\\Programs\\wraithpm\\bin, and adds that folder to your user PATH. Open a new terminal afterward.",
        commands: [
          { label: "Copy PowerShell", cmd: '$env:WRAITHPM_VERSION = "v2.0"\nirm https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/main/install.ps1 | iex', multiline: true },
          { label: "Copy install", cmd: "curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v1.0.8/install.sh | bash" },
          { label: "Copy dry-run", cmd: "wpm -I ripgrep --dry-run" },
          { label: "Copy health", cmd: "wpm --dry-run health" }
        ]
      },
      docs: {
        title: "WraithPM (wpm) v1.0.8 manual",
        desc: "Reference for CLI commands, provider filters, user configuration, and self-updates.",
        backBtn: "Back to overview",
        cards: [
          {
            badge: "CLI flags",
            title: "Top-level options and subcommands",
            body: "Install and update accept subcommands or the short top-level flags. Subcommands also accept their own --dry-run and -y options.",
            bullets: [
              "wpm -I <PKG> / wpm install <PKG>",
              "wpm -U <PKG> / wpm update <PKG>",
              "wpm rm <PKG> --dry-run",
              "wpm health --clean --dry-run"
            ]
          },
          {
            badge: "install.sh",
            title: "Installer environment variables",
            body: "The installer detects OS/architecture, downloads a matching release archive when available, and otherwise builds from source.",
            bullets: [
              "WRAITHPM_INSTALL_DIR (default: /usr/local/bin)",
              "WRAITHPM_VERSION (default: v1.0.8)",
              "WRAITHPM_REPO (default: hchunhei81-cyber/wraithpm)"
            ]
          },
          {
            badge: "Windows",
            title: "Install from PowerShell",
            body: "Run the command below in Windows PowerShell (not Command Prompt). The script selects the Windows x64 or ARM64 release, verifies its SHA-256 checksum, and installs wpm.exe.",
            bullets: [
              '$env:WRAITHPM_VERSION = "v2.0"; irm https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/main/install.ps1 | iex',
              "Install location: %LOCALAPPDATA%\\Programs\\wraithpm\\bin",
              "The installer adds its folder to your user PATH; open a new terminal before running wpm."
            ]
          },
          {
            badge: "Providers",
            title: "Supported package backends",
            body: "Available providers are ranked by their installation-plan scores. The provider IDs are:",
            bullets: [
              "cargo-binstall, cargo-install, brew, go",
              "uv, pip, pipx",
              "npm, pnpm, bun",
              "gh-ext (GitHub CLI extensions)"
            ]
          },
          {
            badge: "Routing config",
            title: "Provider filters and user preferences",
            body: "CLI filters control eligible providers; ~/.config/wraithpm/config.json can disable providers or add score bonuses.",
            bullets: [
              "wpm --provider brew,cargo-binstall install ripgrep",
              "wpm --exclude pip,pipx -I black --dry-run",
              "{\"disabled_providers\":[\"pip\"],\"provider_bonus\":{\"brew\":25}}"
            ]
          },
          {
            badge: "Self-update",
            title: "Check and install WraithPM updates",
            body: "Self-update downloads the platform release archive and verifies its SHA-256 checksum before replacing the current binary.",
            bullets: [
              "wpm check-update",
              "wpm self-update --dry-run",
              "WRAITHPM_BIN_PATH can set the destination binary path"
            ]
          },
          {
            badge: "Verification",
            title: "Workspace checks",
            body: "Run lint, unit tests, and release compilation from the workspace root.",
            bullets: [
              "cargo clippy --workspace --all-targets",
              "cargo test --workspace",
              "cargo build --workspace --release"
            ]
          }
        ]
      },
      footerCopy: ": Multi-ecosystem package router and health tool in Rust.",
      footerDocs: "Documentation",
      copiedToast: "Copied to clipboard",
      themeLight: "Light",
      themeDark: "Dark"
    },
    zh: {
      langBtn: "EN",
      pageTitle: "WraithPM (wpm)：跨生态包管理器路由工具",
      aiDisclaimer: "本项目及文档可能使用 AI 辅助生成或编辑：使用前请检查命令及生成的输出。",
      title: "跨生态包管理器路由工具",
      desc: "跨生态路由全局开发工具安装、排序可用计划，并扫描指定目录中的重复包。",
      ctaInstall: "安装 v1.0.8",
      ctaReplay: "交互式 Dry-Run 演示",
      ctaRelease: "GitHub Release",
      tags: [
        { k: "目标平台", v: "aarch64-apple-darwin" },
        { k: "支持操作", v: "install / update / rm / health" },
        { k: "Provider 筛选", v: "--provider / --exclude" }
      ],
      termTitle: "wpm v1.0.8 路由预览",
      termBadge: "得分 1005",
      heroLines: [
        { cls: "term-accent", text: "$ wpm -I git --dry-run" },
        { cls: "term-ink", text: "[candidate] brew -> score=1005 (Homebrew bottle with 2 dependencies (config bonus +25)) | brew install git" },
        { cls: "term-ink", text: "[candidate] bun -> score=505 (Global bun CLI package installation) | bun add -g git" },
        { cls: "term-ink", text: "[candidate] npm -> score=500 (Global npm CLI package installation) | npm install -g git" },
        { cls: "term-ink", text: "[candidate] cargo-install -> score=50 (Compile from crates.io source via cargo install (config bonus -50)) | cargo install git" },
        { cls: "term-accent", text: "[winner] brew (score=1005): brew install git" },
        { cls: "term-muted", text: "[dry-run] skipped execution" }
      ],
      nav: {
        navWorkflow: "执行流程",
        navComparison: "工具对比",
        navFeatures: "核心能力",
        navArchitecture: "工作区架构",
        navReplay: "Dry-Run 演示",
        navRoadmap: "路线图",
        navDocs: "文档"
      },
      metrics: [
        { val: "11", label: "内置 Provider" },
        { val: "1000", label: "预编译基础分" },
        { val: "5", label: "Workspace Crate 数" },
        { val: "v1.0.8", label: "已验证发布版本" }
      ],
      workflow: {
        title: "从包查询到安全清理的四步闭环",
        desc: "发现可用 Provider、按确定性规则排序计划、通过 dry-run 预览命令，并清理重复项。",
        steps: [
          { num: "01", stage: "探测", title: "检查可用 Provider", desc: "检查已安装的后端，并为能够处理该软件包的 Provider 生成计划。", cmd: "wpm -I ripgrep --dry-run" },
          { num: "02", stage: "打分", title: "评分与排序", desc: "按安装计划得分排序，并应用配置文件中的 Provider 分数加成。", cmd: "score + provider bonus" },
          { num: "03", stage: "计划", title: "预演或执行", desc: "在 --dry-run 下仅输出执行计划，也可直接执行安装、更新与卸载。", cmd: "wpm -U fd --dry-run" },
          { num: "04", stage: "健康", title: "排查重复版本", desc: "保留重复组中较新的版本，将旧版本标记为可回收空间。", cmd: "wpm --dry-run health" }
        ]
      },
      comparison: {
        title: "工具不同，职责也不同",
        desc: "此表概括各工具的主要用途，并非逐项功能兼容性矩阵。",
        headers: ["工具", "主要用途", "WraithPM 的定位"],
        rows: [
          ["WraithPM", "在可用 Provider 之间路由受支持的软件包安装；预览评分并扫描指定目录中的重复版本。", "提供包路由与重复项检查入口。"],
          ["mise", "管理项目和环境中的语言运行时与工具版本。", "WraithPM 路由包管理器操作，并非运行时版本管理器。"],
          ["topgrade", "编排已安装系统工具与包管理器的升级。", "WraithPM 着重于安装计划排序，并支持预览单个软件包操作。"],
          ["Homebrew", "通过 Homebrew 生态安装和管理软件包。", "Homebrew 是 WraithPM 的一个 Provider，与其他生态的 Provider 并列。"]
        ]
      },
      features: {
        title: "兼顾执行效率、可预期性与磁盘整洁",
        desc: "了解 Provider 路由、用户配置、自我更新与重复包检查。",
        searchPlaceholder: "搜索能力（brew、dry-run、health）",
        items: [
          { id: "01", title: "多 Provider 路由", desc: "内置 11 个 Provider，覆盖 Rust、Homebrew、Go、Python、JavaScript 与 GitHub CLI 扩展。", tag: "已上线" },
          { id: "02", title: "产物形态打分", desc: "预编译二进制基础分最高（1000），脚本安装次之（500），源码构建较低，并结合依赖数扣分。", tag: "核心规则" },
          { id: "03", title: "Dry-Run 预览", desc: "在执行命令或删除文件前，查看候选得分、选定命令与清理目标。", tag: "预览" },
          { id: "04", title: "重复版本健康清理", desc: "对重复安装实例分组，保留最新版本，支持预览或清理较旧的可回收目录。", tag: "健康检查" },
          { id: "05", title: "校验后自我更新", desc: "检查 GitHub Releases，并在替换 wpm 二进制文件前校验下载压缩包的 SHA-256。", tag: "更新" },
          { id: "06", title: "Provider 筛选与配置", desc: "使用 --provider、--exclude、disabled_providers 与 provider_bonus 控制路由。", tag: "配置" }
        ]
      },
      architecture: {
        title: "五个职责清晰的 Crate 模块",
        desc: "点击左侧任意模块，查看其在工作区中的职责定位、核心能力与源码路径。",
        notePrefix: "源码路径：",
        nodes: [
          {
            id: "cli",
            layer: "命令行入口层",
            name: "wraithpm-cli",
            role: "CLI 参数与子命令",
            title: "wraithpm-cli（wpm 可执行文件）",
            desc: "处理 install、update、rm、health、check-update、self-update 子命令，以及 Provider 筛选和 dry-run 参数。",
            chips: ["install", "update", "health", "check-update", "self-update"],
            path: "crates/wraithpm-cli/src/main.rs"
          },
          {
            id: "router",
            layer: "路由决策层",
            name: "wraithpm-router",
            role: "打分与排序",
            title: "wraithpm-router",
            desc: "汇总各 Provider 候选方案，按打分规则计算优先级并选出最优执行计划。",
            chips: ["候选排序", "ArtifactKind", "InstallPlan"],
            path: "crates/wraithpm-router/src/lib.rs"
          },
          {
            id: "providers",
            layer: "生态后端层",
            name: "wraithpm-providers",
            role: "11 个包管理器 Provider",
            title: "wraithpm-providers",
            desc: "提供 default_providers()，覆盖 Rust、Homebrew、Go、Python、JavaScript 与 GitHub CLI 扩展工具。",
            chips: ["cargo", "brew", "go", "Python", "Node.js", "gh-ext"],
            path: "crates/wraithpm-providers/src/lib.rs"
          },
          {
            id: "scan",
            layer: "扫描分析层",
            name: "wraithpm-scan",
            role: "重复项扫描",
            title: "wraithpm-scan",
            desc: "扫描包目录并聚合同名多版本实例，识别较旧的可回收目录。",
            chips: ["重复分组", "可回收字节数", "版本排序"],
            path: "crates/wraithpm-scan/src/lib.rs"
          },
          {
            id: "core",
            layer: "核心基础层",
            name: "wraithpm-core",
            role: "共享类型与清理逻辑",
            title: "wraithpm-core",
            desc: "定义共享的 Provider Trait、包候选项、安装计划、产物类型与错误类型。",
            chips: ["Provider Trait", "PackageCandidate", "InstallPlan", "Error"],
            path: "crates/wraithpm-core/src/lib.rs"
          }
        ]
      },
      replay: {
        title: "Dry-Run 命令与健康检查回放",
        desc: "逐步查看 wpm v1.0.8 的安装路由、Provider 筛选与重复包检查示例输出。",
        nextBtn: "下一行",
        allBtn: "显示全部",
        switchBtn: "切换场景",
        resetBtn: "重置",
        scenarios: [
          {
            cmd: "wpm -I git --dry-run",
            hint: "场景 1/3：捕获的 git 路由输出（含本机 Provider 加减分）",
            lines: [
              "[candidate] brew -> score=1005 (Homebrew bottle with 2 dependencies (config bonus +25)) | brew install git",
              "[candidate] bun -> score=505 (Global bun CLI package installation) | bun add -g git",
              "[candidate] npm -> score=500 (Global npm CLI package installation) | npm install -g git",
              "[candidate] cargo-install -> score=50 (Compile from crates.io source via cargo install (config bonus -50)) | cargo install git",
              "[winner] brew (score=1005): brew install git",
              "[dry-run] skipped execution"
            ]
          },
          {
            cmd: "wpm --dry-run rm fd",
            hint: "场景 2/3：预览卸载 fd",
            lines: [
              "[plan] \"brew\" \"uninstall\" \"fd\"",
              "[dry-run] skipped uninstall for 'fd'"
            ]
          },
          {
            cmd: "wpm --dry-run health",
            hint: "场景 3/3：重复版本健康检查",
            lines: [
              "Scanning package installations for duplicates...",
              "Keeping newest version per duplicate group; marking older entries reclaimable.",
              "Found 0 duplicate group(s), 0 older instance(s) (~0 bytes)."
            ]
          }
        ]
      },
      roadmap: {
        title: "WraithPM v1.0.8：当前能力",
        desc: "当前版本包含扩展的 Provider 覆盖范围、可配置路由与校验后的自我更新。",
        items: [
          { phase: "路由", title: "11 个内置 Provider", desc: "支持 Rust、Homebrew、Go、Python、JavaScript 与 GitHub CLI 扩展后端。", badge: "可用" },
          { phase: "控制", title: "Provider 筛选与偏好", desc: "可在 CLI 中选择或排除 Provider ID，并在用户配置文件中调整 Provider 得分。", badge: "可用" },
          { phase: "更新", title: "版本检查与校验后自我更新", desc: "检查 GitHub Releases，并在验证 SHA-256 校验和后安装新版二进制文件。", badge: "可用" }
        ]
      },
      quickstart: {
        title: "安装 wpm v1.0.8",
        desc: "优先下载对应平台的预编译 Release 压缩包，未命中时自动回退到 cargo build --release。",
        windowsNote: "Windows：请在 PowerShell（而非命令提示符）中运行下方命令。安装脚本会校验 Release 的 SHA-256，安装到 %LOCALAPPDATA%\\Programs\\wraithpm\\bin，并将该目录添加到当前用户的 PATH。之后请打开新的终端。",
        commands: [
          { label: "复制 PowerShell 命令", cmd: '$env:WRAITHPM_VERSION = "v2.0"\nirm https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/main/install.ps1 | iex', multiline: true },
          { label: "一键安装", cmd: "curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v1.0.8/install.sh | bash" },
          { label: "路由预演", cmd: "wpm -I ripgrep --dry-run" },
          { label: "健康检查", cmd: "wpm --dry-run health" }
        ]
      },
      docs: {
        title: "WraithPM (wpm) v1.0.8 使用手册",
        desc: "介绍 CLI 命令、Provider 筛选、用户配置与自我更新。",
        backBtn: "返回总览",
        cards: [
          {
            badge: "命令行参数",
            title: "顶层选项与子命令用法",
            body: "安装和更新可使用子命令或简写顶层选项；子命令也支持各自的 --dry-run 与 -y 选项。",
            bullets: [
              "wpm -I <PKG> / wpm install <PKG>",
              "wpm -U <PKG> / wpm update <PKG>",
              "wpm rm <PKG> --dry-run",
              "wpm health --clean --dry-run"
            ]
          },
          {
            badge: "install.sh",
            title: "安装脚本环境变量",
            body: "安装脚本会识别系统与架构；有匹配的 Release 压缩包时优先下载，否则从源码构建。",
            bullets: [
              "WRAITHPM_INSTALL_DIR（默认 /usr/local/bin）",
              "WRAITHPM_VERSION（默认 v1.0.8）",
              "WRAITHPM_REPO（默认 hchunhei81-cyber/wraithpm）"
            ]
          },
          {
            badge: "Windows",
            title: "通过 PowerShell 安装",
            body: "请在 Windows PowerShell（而非命令提示符）中运行下方命令。脚本会选择 Windows x64 或 ARM64 Release、校验 SHA-256，并安装 wpm.exe。",
            bullets: [
              '$env:WRAITHPM_VERSION = "v2.0"; irm https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/main/install.ps1 | iex',
              "安装位置：%LOCALAPPDATA%\\Programs\\wraithpm\\bin",
              "安装程序会将目录添加到当前用户的 PATH；运行 wpm 前请打开新的终端。"
            ]
          },
          {
            badge: "生态后端",
            title: "内置 Providers",
            body: "根据安装计划得分对可用 Provider 排序，Provider ID 如下：",
            bullets: [
              "cargo-binstall、cargo-install、brew、go",
              "uv、pip、pipx",
              "npm、pnpm、bun",
              "gh-ext（GitHub CLI 扩展）"
            ]
          },
          {
            badge: "路由配置",
            title: "Provider 筛选与用户偏好",
            body: "CLI 筛选参数控制可用 Provider；~/.config/wraithpm/config.json 可禁用 Provider 或增加计划得分。",
            bullets: [
              "wpm --provider brew,cargo-binstall install ripgrep",
              "wpm --exclude pip,pipx -I black --dry-run",
              "{\"disabled_providers\":[\"pip\"],\"provider_bonus\":{\"brew\":25}}"
            ]
          },
          {
            badge: "自我更新",
            title: "检查并安装 WraithPM 更新",
            body: "自我更新会下载当前平台的 Release 压缩包，并在替换现有二进制文件前验证 SHA-256 校验和。",
            bullets: [
              "wpm check-update",
              "wpm self-update --dry-run",
              "WRAITHPM_BIN_PATH 可指定目标二进制路径"
            ]
          },
          {
            badge: "工程校验",
            title: "Workspace 检查命令",
            body: "在工作区根目录执行静态检查、单元测试与 Release 构建。",
            bullets: [
              "cargo clippy --workspace --all-targets",
              "cargo test --workspace",
              "cargo build --workspace --release"
            ]
          }
        ]
      },
      footerCopy: "：基于 Rust 的多生态包管理器路由与健康检查工具。",
      footerDocs: "参考文档",
      copiedToast: "已复制到剪贴板",
      themeLight: "浅色",
      themeDark: "深色"
    }
  };

  let currentLang = "en";
  let isDark = false;
  let selectedArchId = "cli";
  let scenarioIndex = 0;
  let replayStep = 0;
  let filterQuery = "";
  let redrawAsciiField = null;

  const toastTimer = { id: null };

  function showToast(message) {
    const el = document.getElementById("toast-banner");
    if (!el) return;
    el.textContent = message;
    el.classList.add("is-visible");
    window.clearTimeout(toastTimer.id);
    toastTimer.id = window.setTimeout(function () {
      el.classList.remove("is-visible");
    }, 1800);
  }

  function copyText(text) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).catch(function () {});
    }
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.left = "-9999px";
    document.body.appendChild(area);
    area.select();
    try {
      document.execCommand("copy");
    } catch (_) {}
    document.body.removeChild(area);
    showToast(SITE_DATA[currentLang].copiedToast);
  }

  function setViewMode(showDocs) {
    const landing = document.getElementById("main-content");
    const docs = document.getElementById("docs-view");
    const docsLink = document.getElementById("docs-nav-link");
    if (!landing || !docs) return;
    landing.hidden = showDocs;
    docs.hidden = !showDocs;
    if (docsLink) {
      docsLink.classList.toggle("is-active", showDocs);
    }
    window.scrollTo({ top: 0, behavior: "instant" });
  }

  function renderHeroTerminal(data) {
    const out = document.getElementById("hero-terminal-output");
    if (!out) return;
    out.innerHTML = "";
    data.heroLines.forEach(function (line, idx) {
      const span = document.createElement("span");
      span.className = line.cls;
      span.textContent = line.text + (idx < data.heroLines.length - 1 ? "\n" : "");
      out.appendChild(span);
    });
  }

  function renderMetrics(data) {
    const grid = document.getElementById("metrics-grid");
    if (!grid) return;
    grid.innerHTML = "";
    data.metrics.forEach(function (m) {
      const cell = document.createElement("div");
      cell.className = "metric-cell";
      const strong = document.createElement("strong");
      strong.textContent = m.val;
      const span = document.createElement("span");
      span.textContent = m.label;
      cell.appendChild(strong);
      cell.appendChild(span);
      grid.appendChild(cell);
    });
  }

  function renderWorkflow(data) {
    document.getElementById("workflow-title").textContent = data.workflow.title;
    document.getElementById("workflow-desc").textContent = data.workflow.desc;

    const list = document.getElementById("flow-grid");
    list.innerHTML = "";
    data.workflow.steps.forEach(function (step) {
      const row = document.createElement("li");
      row.className = "flow-row";

      const num = document.createElement("span");
      num.className = "flow-num";
      num.textContent = step.num;

      const heading = document.createElement("div");
      heading.className = "flow-heading";
      const h3 = document.createElement("h3");
      h3.textContent = step.title;
      const stage = document.createElement("span");
      stage.className = "flow-stage";
      stage.textContent = step.stage;
      heading.appendChild(h3);
      heading.appendChild(stage);

      const p = document.createElement("p");
      p.className = "flow-desc";
      p.textContent = step.desc;

      const cmd = document.createElement("code");
      cmd.className = "flow-cmd";
      cmd.textContent = step.cmd;

      row.appendChild(num);
      row.appendChild(heading);
      row.appendChild(p);
      row.appendChild(cmd);
      list.appendChild(row);
    });
  }

  function renderFeatures(data) {
    document.getElementById("features-title").textContent = data.features.title;
    document.getElementById("features-desc").textContent = data.features.desc;
    const searchInput = document.getElementById("feature-search");
    searchInput.placeholder = data.features.searchPlaceholder;

    const needle = filterQuery.trim().toLowerCase();
    const filtered = data.features.items.filter(function (item) {
      if (!needle) return true;
      return (
        item.title.toLowerCase().includes(needle) ||
        item.desc.toLowerCase().includes(needle) ||
        item.tag.toLowerCase().includes(needle)
      );
    });

    document.getElementById("feature-count").textContent =
      filtered.length + " / " + data.features.items.length;

    const grid = document.getElementById("feature-grid");
    grid.innerHTML = "";
    filtered.forEach(function (item) {
      const card = document.createElement("article");
      card.className = "feature-item";

      const head = document.createElement("div");
      head.className = "feature-item-head";

      const titleWrap = document.createElement("div");
      titleWrap.className = "feature-item-title";
      const idx = document.createElement("span");
      idx.className = "feature-index";
      idx.textContent = item.id;
      const h3 = document.createElement("h3");
      h3.textContent = item.title;
      titleWrap.appendChild(idx);
      titleWrap.appendChild(h3);

      const tag = document.createElement("span");
      tag.className = "status-label";
      tag.textContent = item.tag;

      head.appendChild(titleWrap);
      head.appendChild(tag);

      const p = document.createElement("p");
      p.textContent = item.desc;

      card.appendChild(head);
      card.appendChild(p);
      grid.appendChild(card);
    });
  }

  function renderComparison(data) {
    document.getElementById("comparison-title").textContent = data.comparison.title;
    document.getElementById("comparison-desc").textContent = data.comparison.desc;

    const table = document.getElementById("comparison-table");
    table.innerHTML = "";
    const thead = document.createElement("thead");
    const headerRow = document.createElement("tr");
    data.comparison.headers.forEach(function (header) {
      const th = document.createElement("th");
      th.scope = "col";
      th.textContent = header;
      headerRow.appendChild(th);
    });
    thead.appendChild(headerRow);
    table.appendChild(thead);

    const tbody = document.createElement("tbody");
    data.comparison.rows.forEach(function (row) {
      const tr = document.createElement("tr");
      row.forEach(function (value) {
        const td = document.createElement("td");
        td.textContent = value;
        tr.appendChild(td);
      });
      tbody.appendChild(tr);
    });
    table.appendChild(tbody);
  }

  function renderArchitecture(data) {
    document.getElementById("arch-title").textContent = data.architecture.title;
    document.getElementById("arch-desc").textContent = data.architecture.desc;

    const stack = document.getElementById("arch-stack");
    stack.innerHTML = "";

    let currentNode = data.architecture.nodes[0];
    data.architecture.nodes.forEach(function (node) {
      if (node.id === selectedArchId) {
        currentNode = node;
      }
      const btn = document.createElement("button");
      btn.type = "button";
      const selected = node.id === selectedArchId;
      btn.className = "arch-btn" + (selected ? " is-selected" : "");
      btn.setAttribute("aria-pressed", String(selected));

      const left = document.createElement("div");
      left.className = "arch-btn-main";
      const layer = document.createElement("span");
      layer.className = "arch-btn-layer";
      layer.textContent = node.layer;
      const strong = document.createElement("strong");
      strong.textContent = node.name;
      left.appendChild(layer);
      left.appendChild(strong);

      const right = document.createElement("span");
      right.className = "arch-btn-role";
      right.textContent = node.role;

      btn.appendChild(left);
      btn.appendChild(right);
      btn.addEventListener("click", function () {
        selectedArchId = node.id;
        renderArchitecture(SITE_DATA[currentLang]);
      });
      stack.appendChild(btn);
    });

    const detail = document.getElementById("arch-detail");
    detail.innerHTML = "";

    const layer = document.createElement("span");
    layer.className = "arch-detail-layer";
    layer.textContent = currentNode.layer;

    const h3 = document.createElement("h3");
    h3.textContent = currentNode.title;

    const p = document.createElement("p");
    p.textContent = currentNode.desc;

    const chips = document.createElement("div");
    chips.className = "arch-chips";
    currentNode.chips.forEach(function (c) {
      const chip = document.createElement("span");
      chip.className = "arch-chip";
      chip.textContent = c;
      chips.appendChild(chip);
    });

    const note = document.createElement("div");
    note.className = "arch-note";
    note.textContent = data.architecture.notePrefix + currentNode.path;

    detail.appendChild(layer);
    detail.appendChild(h3);
    detail.appendChild(p);
    detail.appendChild(chips);
    detail.appendChild(note);
  }

  function renderReplay(data) {
    const r = data.replay;
    document.getElementById("replay-title").textContent = r.title;
    document.getElementById("replay-desc").textContent = r.desc;
    document.getElementById("replay-next").textContent = r.nextBtn;
    document.getElementById("replay-all").textContent = r.allBtn;
    document.getElementById("replay-switch").textContent = r.switchBtn;
    document.getElementById("replay-reset").textContent = r.resetBtn;

    const sc = r.scenarios[scenarioIndex % r.scenarios.length];
    const total = sc.lines.length;
    const shown = Math.min(replayStep, total);

    document.getElementById("replay-scenario-label").textContent = sc.cmd;
    document.getElementById("replay-step-badge").textContent = shown + " / " + total;
    document.getElementById("replay-hint").textContent = sc.hint;

    const out = document.getElementById("replay-output");
    out.textContent = sc.lines.slice(0, shown).join("\n");
  }

  function renderRoadmap(data) {
    document.getElementById("roadmap-title").textContent = data.roadmap.title;
    document.getElementById("roadmap-desc").textContent = data.roadmap.desc;

    const list = document.getElementById("roadmap-list");
    list.innerHTML = "";
    data.roadmap.items.forEach(function (item) {
      const row = document.createElement("article");
      row.className = "roadmap-row";

      const phase = document.createElement("span");
      phase.className = "roadmap-phase";
      phase.textContent = item.phase;

      const body = document.createElement("div");
      body.className = "roadmap-body";
      const h3 = document.createElement("h3");
      h3.textContent = item.title;
      const p = document.createElement("p");
      p.textContent = item.desc;
      body.appendChild(h3);
      body.appendChild(p);

      const badge = document.createElement("span");
      badge.className = "roadmap-status";
      badge.textContent = item.badge;

      row.appendChild(phase);
      row.appendChild(body);
      row.appendChild(badge);
      list.appendChild(row);
    });
  }

  function renderQuickstart(data) {
    document.getElementById("qs-title").textContent = data.quickstart.title;
    document.getElementById("qs-desc").textContent = data.quickstart.desc;
    document.getElementById("qs-windows-note").textContent = data.quickstart.windowsNote;

    const stack = document.getElementById("cmd-stack");
    stack.innerHTML = "";
    data.quickstart.commands.forEach(function (entry) {
      const row = document.createElement("div");
      row.className = "cmd-row" + (entry.multiline ? " is-multiline" : "");

      const code = document.createElement("code");
      code.textContent = entry.cmd;

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "key key--compact";
      btn.textContent = entry.label;
      btn.addEventListener("click", function () {
        copyText(entry.cmd);
      });

      row.appendChild(code);
      row.appendChild(btn);
      stack.appendChild(row);
    });
  }

  function renderDocs(data) {
    document.getElementById("doc-title").textContent = data.docs.title;
    document.getElementById("doc-desc").textContent = data.docs.desc;
    document.getElementById("back-to-landing").textContent = data.docs.backBtn;

    const container = document.getElementById("doc-cards");
    container.innerHTML = "";
    data.docs.cards.forEach(function (c) {
      const box = document.createElement("article");
      box.className = "doc-box";

      const badge = document.createElement("span");
      badge.className = "doc-box-category";
      badge.textContent = c.badge;

      const h3 = document.createElement("h3");
      h3.textContent = c.title;

      const p = document.createElement("p");
      p.textContent = c.body;

      const ul = document.createElement("ul");
      c.bullets.forEach(function (b) {
        const li = document.createElement("li");
        const code = document.createElement("code");
        code.textContent = b;
        li.appendChild(code);
        ul.appendChild(li);
      });

      box.appendChild(badge);
      box.appendChild(h3);
      box.appendChild(p);
      box.appendChild(ul);
      container.appendChild(box);
    });
  }

  function applyLanguage() {
    const data = SITE_DATA[currentLang];
    document.title = data.pageTitle;
    document.documentElement.lang = currentLang === "zh" ? "zh-CN" : "en";
    document.getElementById("lang-switch").textContent = data.langBtn;

    const themeBtn = document.getElementById("theme-toggle");
    themeBtn.textContent = isDark ? data.themeLight : data.themeDark;

    document.querySelectorAll("[data-i18n]").forEach(function (el) {
      const key = el.getAttribute("data-i18n");
      if (data.nav[key]) {
        el.textContent = data.nav[key];
      }
    });

    document.getElementById("ai-disclaimer").textContent = data.aiDisclaimer;
    document.getElementById("hero-title").textContent = data.title;
    document.getElementById("hero-desc").textContent = data.desc;
    document.getElementById("cta-install").textContent = data.ctaInstall;
    document.getElementById("cta-replay").textContent = data.ctaReplay;
    document.getElementById("cta-release").textContent = data.ctaRelease;
    document.getElementById("hero-term-title").textContent = data.termTitle;
    document.getElementById("hero-term-badge").textContent = data.termBadge;

    const tagsEl = document.getElementById("hero-tags");
    tagsEl.innerHTML = "";
    data.tags.forEach(function (t) {
      const item = document.createElement("div");
      item.className = "hero-meta-item";
      const dt = document.createElement("dt");
      dt.textContent = t.k;
      const dd = document.createElement("dd");
      dd.textContent = t.v;
      item.appendChild(dt);
      item.appendChild(dd);
      tagsEl.appendChild(item);
    });

    renderHeroTerminal(data);
    renderMetrics(data);
    renderWorkflow(data);
    renderComparison(data);
    renderFeatures(data);
    renderArchitecture(data);
    renderReplay(data);
    renderRoadmap(data);
    renderQuickstart(data);
    renderDocs(data);

    document.getElementById("footer-copy").textContent = data.footerCopy;
    document.getElementById("footer-docs-link").textContent = data.footerDocs;
  }

  function initAsciiField() {
    const canvas = document.getElementById("hero-ascii-field");
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const cellW = 8;
    const cellH = 16;
    const ramp = [" ", ".", ":", "-", "+", "="];
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    let width = 0;
    let height = 0;
    let pointerX = -9999;
    let pointerY = -9999;
    let visible = true;
    let tick = 0;
    let lastFrame = 0;

    function palette() {
      const s = getComputedStyle(document.body);
      return [
        s.getPropertyValue("--color-glyph-1").trim(),
        s.getPropertyValue("--color-glyph-2").trim(),
        s.getPropertyValue("--color-glyph-3").trim(),
        s.getPropertyValue("--color-glyph-4").trim(),
        s.getPropertyValue("--color-accent-deep").trim()
      ];
    }

    function resize() {
      const rect = canvas.getBoundingClientRect();
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      width = rect.width;
      height = rect.height;
      canvas.width = Math.max(1, Math.floor(width * dpr));
      canvas.height = Math.max(1, Math.floor(height * dpr));
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      draw(tick);
    }

    function draw(t) {
      if (!width || !height) return;
      ctx.clearRect(0, 0, width, height);
      const colors = palette();
      ctx.font = '11px "JetBrains Mono", ui-monospace, monospace';
      ctx.textBaseline = "top";

      const cols = Math.ceil(width / cellW);
      const rows = Math.ceil(height / cellH);

      for (let r = 0; r < rows; r += 1) {
        const y = r * cellH;
        const lane = Math.sin(r * 0.45 + t * 0.015);
        for (let c = 0; c < cols; c += 2) {
          const x = c * cellW;
          const nx = c / Math.max(1, cols);
          const wave = Math.sin(c * 0.14 - t * 0.02 + lane) * Math.cos(r * 0.22 + nx * 3.1);
          const dx = x - pointerX;
          const dy = y - pointerY;
          const dist = Math.hypot(dx, dy);
          const lens = dist < 140 ? (1 - dist / 140) * 0.75 : 0;
          const density = (wave * 0.5 + 0.5) * (0.28 + nx * 0.48) + lens;

          if (density < 0.36) continue;
          const idx = Math.min(ramp.length - 1, Math.floor(density * ramp.length));
          const colorIdx = Math.min(colors.length - 1, Math.floor(density * colors.length));
          ctx.fillStyle = colors[colorIdx];
          ctx.fillText(ramp[idx], x, y);
        }
      }
    }

    function loop(now) {
      if (!reducedMotion) {
        window.requestAnimationFrame(loop);
      }
      if (!visible || now - lastFrame < 33) return;
      lastFrame = now;
      tick += 1;
      draw(tick);
    }

    redrawAsciiField = function () {
      draw(tick);
    };

    const hero = document.getElementById("top");
    if (hero) {
      hero.addEventListener("pointermove", function (e) {
        const rect = canvas.getBoundingClientRect();
        pointerX = e.clientX - rect.left;
        pointerY = e.clientY - rect.top;
      });
      hero.addEventListener("pointerleave", function () {
        pointerX = -9999;
        pointerY = -9999;
      });
      if ("IntersectionObserver" in window) {
        const io = new IntersectionObserver(function (entries) {
          visible = entries[0].isIntersecting;
        });
        io.observe(hero);
      }
    }

    window.addEventListener("resize", resize);
    resize();
    if (!reducedMotion) {
      window.requestAnimationFrame(loop);
    }
  }

  function bindEvents() {
    document.getElementById("lang-switch").addEventListener("click", function () {
      currentLang = currentLang === "en" ? "zh" : "en";
      applyLanguage();
    });

    document.getElementById("theme-toggle").addEventListener("click", function () {
      isDark = !isDark;
      document.body.classList.toggle("dark-mode", isDark);
      const data = SITE_DATA[currentLang];
      document.getElementById("theme-toggle").textContent = isDark ? data.themeLight : data.themeDark;
      if (redrawAsciiField) redrawAsciiField();
    });

    const header = document.getElementById("site-header");
    const mobileBtn = document.getElementById("mobile-trigger");
    mobileBtn.addEventListener("click", function () {
      const open = header.classList.toggle("is-open");
      mobileBtn.setAttribute("aria-expanded", String(open));
    });

    document.querySelectorAll("#nav-menu a").forEach(function (link) {
      link.addEventListener("click", function (e) {
        header.classList.remove("is-open");
        mobileBtn.setAttribute("aria-expanded", "false");
        if (link.id === "docs-nav-link") {
          e.preventDefault();
          setViewMode(true);
        } else {
          setViewMode(false);
        }
      });
    });

    document.getElementById("brand-link").addEventListener("click", function () {
      setViewMode(false);
    });

    document.getElementById("footer-docs-link").addEventListener("click", function (e) {
      e.preventDefault();
      setViewMode(true);
    });

    document.getElementById("back-to-landing").addEventListener("click", function () {
      setViewMode(false);
    });

    document.getElementById("feature-search").addEventListener("input", function (e) {
      filterQuery = e.target.value || "";
      renderFeatures(SITE_DATA[currentLang]);
    });

    document.getElementById("replay-next").addEventListener("click", function () {
      const sc = SITE_DATA[currentLang].replay.scenarios[scenarioIndex];
      if (replayStep < sc.lines.length) {
        replayStep += 1;
      } else {
        replayStep = 1;
      }
      renderReplay(SITE_DATA[currentLang]);
    });

    document.getElementById("replay-all").addEventListener("click", function () {
      const sc = SITE_DATA[currentLang].replay.scenarios[scenarioIndex];
      replayStep = sc.lines.length;
      renderReplay(SITE_DATA[currentLang]);
    });

    document.getElementById("replay-switch").addEventListener("click", function () {
      const totalScenarios = SITE_DATA[currentLang].replay.scenarios.length;
      scenarioIndex = (scenarioIndex + 1) % totalScenarios;
      replayStep = SITE_DATA[currentLang].replay.scenarios[scenarioIndex].lines.length;
      renderReplay(SITE_DATA[currentLang]);
    });

    document.getElementById("replay-reset").addEventListener("click", function () {
      replayStep = 0;
      renderReplay(SITE_DATA[currentLang]);
    });
  }

  document.addEventListener("DOMContentLoaded", function () {
    const initialScenario = SITE_DATA.en.replay.scenarios[0];
    replayStep = initialScenario.lines.length;
    bindEvents();
    applyLanguage();
    initAsciiField();
  });
})();
