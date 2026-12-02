(function () {
  "use strict";

  const SITE_DATA = {
    en: {
      langBtn: "中文",
      pill: "v0.1.0 RELEASED // RUST WORKSPACE",
      kicker: "MULTI-ECOSYSTEM PACKAGE ROUTER",
      titleHtml: "Route every package to the <span>fastest artifact</span>.",
      desc: "WraithPM (wpm) probes cargo-binstall, brew, npm, and pip/uv concurrently, scores plans by end-to-end execution speed, previews actions via --dry-run, and cleans older duplicate package versions.",
      ctaInstall: "Install v0.1.0",
      ctaReplay: "Interactive Dry-Run",
      ctaRelease: "GitHub Release",
      tags: [
        { k: "TARGET", v: "aarch64-apple-darwin" },
        { k: "MODES", v: "-I / -U / rm / health" },
        { k: "SAFETY", v: "argv + --dry-run" }
      ],
      termTitle: "wpm v0.1.0 // routing preview",
      termBadge: "SCORE 990",
      heroLines: [
        { cls: "term-purple", text: "$ wpm -I ripgrep --dry-run" },
        { cls: "term-muted", text: "Collecting ripgrep metadata across providers..." },
        { cls: "term-white", text: "  [candidate] brew -> score=990 (Homebrew PrebuiltBinary, 1 dep)" },
        { cls: "term-white", text: "  [candidate] npm  -> score=500 (Global npm CLI package)" },
        { cls: "term-white", text: "  [candidate] pip  -> score=500 (Python package via pip3)" },
        { cls: "term-purple", text: "[winner] brew (score=990): brew install ripgrep" },
        { cls: "term-muted", text: "[dry-run] skipped execution" }
      ],
      nav: {
        navWorkflow: "Workflow",
        navFeatures: "Features",
        navArchitecture: "Architecture",
        navReplay: "Dry-Run",
        navRoadmap: "Roadmap",
        navDocs: "Docs"
      },
      metrics: [
        { val: "4", label: "Ecosystem Providers" },
        { val: "1000", label: "Prebuilt Base Score" },
        { val: "5", label: "Workspace Crates" },
        { val: "v0.1.0", label: "Verified Release" }
      ],
      workflow: {
        kicker: "EXECUTION FLOW",
        title: "From package query to clean cleanup in four steps",
        desc: "Concurrent provider discovery, deterministic score ranking, dry-run command preview, and safe duplicate cleanup.",
        steps: [
          { num: "01", chip: "PROBE", title: "Probe Providers", desc: "Queries available backends in parallel without shell string interpolation.", cmd: "wpm -I ripgrep --dry-run", active: true },
          { num: "02", chip: "SCORE", title: "Rank & Select", desc: "Scores prebuilt artifacts above script and source builds with dependency penalties.", cmd: "score = base - deps * 10", active: false },
          { num: "03", chip: "PLAN", title: "Preview or Run", desc: "Prints exact argv plans under --dry-run or executes install, update, and rm.", cmd: "wpm -U fd --dry-run", active: false },
          { num: "04", chip: "HEALTH", title: "Audit Duplicates", desc: "Keeps newest duplicate entries and marks older copies reclaimable.", cmd: "wpm --dry-run health", active: true }
        ]
      },
      features: {
        kicker: "CAPABILITIES",
        title: "Built for speed, predictability, and disk hygiene",
        desc: "Filter capabilities across multi-provider routing, CLI flags, release packaging, and duplicate cache inspection.",
        searchPlaceholder: "Search capabilities (e.g. brew, dry-run, health)...",
        items: [
          { id: "01", title: "Multi-Provider Routing", desc: "Coordinates cargo-binstall, brew, npm, and pip (with uv detection) for install, update, and uninstall plans.", tag: "ACTIVE" },
          { id: "02", title: "Artifact-Aware Scoring", desc: "Ranks prebuilt binaries highest (1000 base), script installs next (500), and source builds lower, adjusted by dependency count.", tag: "CORE" },
          { id: "03", title: "Safe Dry-Run Preview", desc: "Inspect candidate scores, winning commands, and cleanup targets without mutating system packages or files.", tag: "SAFE" },
          { id: "04", title: "Duplicate Health Cleanup", desc: "Groups duplicate instances, preserves the newest version, and previews or removes older reclaimable entries.", tag: "HEALTH" },
          { id: "05", title: "Release Archive + Fallback", desc: "install.sh downloads wraithpm-v0.1.0-<target>.tar.gz and falls back cleanly to cargo build --release.", tag: "RELEASED" },
          { id: "06", title: "Zero-Shell Argv Execution", desc: "Constructs explicit argument arrays for child processes to avoid quoting and shell injection pitfalls.", tag: "SECURITY" }
        ]
      },
      architecture: {
        kicker: "WORKSPACE ARCHITECTURE",
        title: "Five crates with clear boundaries",
        desc: "Click any layer in the workspace stack to inspect its responsibilities, types, and runtime role.",
        notePrefix: "Workspace path: ",
        nodes: [
          {
            id: "cli",
            layer: "BINARY LAYER",
            name: "wraithpm-cli",
            role: "CLI & subcommands",
            title: "wraithpm-cli (wpm binary)",
            desc: "Parses -I/--install, -U/--update, rm, health, --dry-run, and -y/--yes flags, dispatches plans, and formats output.",
            chips: ["clap", "install", "update", "rm", "health"],
            path: "crates/wraithpm-cli/src/main.rs"
          },
          {
            id: "router",
            layer: "DECISION LAYER",
            name: "wraithpm-router",
            role: "Scoring & ranking",
            title: "wraithpm-router",
            desc: "Evaluates candidate plans from providers, applies deterministic scoring rules, and selects the highest-ranked execution plan.",
            chips: ["Candidate Rank", "ArtifactKind", "ExecutionPlan"],
            path: "crates/wraithpm-router/src/lib.rs"
          },
          {
            id: "providers",
            layer: "BACKEND LAYER",
            name: "wraithpm-providers",
            role: "4 package ecosystems",
            title: "wraithpm-providers",
            desc: "Exposes default_providers() covering cargo-binstall, brew, npm, and pip/uv with install, update, and uninstall commands.",
            chips: ["cargo-binstall", "brew", "npm", "pip / uv"],
            path: "crates/wraithpm-providers/src/lib.rs"
          },
          {
            id: "scan",
            layer: "INSPECTION LAYER",
            name: "wraithpm-scan",
            role: "Duplicate scanner",
            title: "wraithpm-scan",
            desc: "Scans package directories and groups duplicate versions so older instances can be surfaced as reclaimable.",
            chips: ["Duplicates", "Reclaimable Bytes", "Version Ordering"],
            path: "crates/wraithpm-scan/src/lib.rs"
          },
          {
            id: "core",
            layer: "FOUNDATION LAYER",
            name: "wraithpm-core",
            role: "Shared domain types",
            title: "wraithpm-core",
            desc: "Provides shared traits, package metadata structures, cleanup helpers, and error types across the workspace.",
            chips: ["Provider Trait", "Scoring", "Cleanup Helpers"],
            path: "crates/wraithpm-core/src/lib.rs"
          }
        ]
      },
      replay: {
        kicker: "INTERACTIVE SANDBOX",
        title: "Dry-run command & health replay",
        desc: "Step through realistic wpm v0.1.0 outputs for install routing, package removal, and duplicate health checks.",
        nextBtn: "Next Line",
        allBtn: "Show Full",
        switchBtn: "Switch Scenario",
        resetBtn: "Reset",
        scenarios: [
          {
            cmd: "wpm -I ripgrep --dry-run",
            hint: "Scenario 1/3: Install ripgrep",
            lines: [
              "[candidate] brew -> score=990 (Homebrew PrebuiltBinary with 1 dependencies) | brew install ripgrep",
              "[candidate] npm  -> score=500 (Global npm CLI package installation) | npm install -g ripgrep",
              "[candidate] pip  -> score=500 (Python package installation via pip3) | pip3 install --user ripgrep",
              "[winner] brew (score=990): brew install ripgrep",
              "[dry-run] skipped execution"
            ]
          },
          {
            cmd: "wpm --dry-run rm fd",
            hint: "Scenario 2/3: Remove fd (--dry-run before subcommand)",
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
              "Found 0 reclaimable duplicate directory(ies) (~0 bytes)."
            ]
          }
        ]
      },
      roadmap: {
        kicker: "RELEASE & ROADMAP",
        title: "v0.1.0 baseline and upcoming milestones",
        desc: "Track completed release items and upcoming improvements to CLI ergonomics and provider coverage.",
        items: [
          { phase: "MILESTONE 01", title: "Multi-Crate CLI, Router & Providers", desc: "Implemented install (-I), update (-U), rm, health, and default_providers() for cargo-binstall, brew, npm, and pip/uv.", badge: "SHIPPED" },
          { phase: "MILESTONE 02", title: "v0.1.0 Release Archive & install.sh", desc: "Published wraithpm-v0.1.0-aarch64-apple-darwin.tar.gz + .sha256 and verified install.sh download and source fallback.", badge: "RELEASED" },
          { phase: "MILESTONE 03", title: "Post-Subcommand --dry-run & Quiet Probing", desc: "Support trailing --dry-run on rm/health and suppress verbose pip metadata dumps during dry-run probes.", badge: "NEXT UP" }
        ]
      },
      quickstart: {
        kicker: "QUICK START",
        title: "Install wpm v0.1.0",
        desc: "Uses prebuilt release tarballs when available and falls back to cargo build --release automatically.",
        commands: [
          { label: "Install", cmd: "curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v0.1.0/install.sh | bash" },
          { label: "Dry-Run", cmd: "wpm -I ripgrep --dry-run" },
          { label: "Health", cmd: "wpm --dry-run health" }
        ]
      },
      docs: {
        kicker: "REFERENCE DOCUMENTATION",
        title: "WraithPM (wpm) v0.1.0 Manual",
        desc: "Concise reference for CLI subcommands, flag placement, provider scoring, and install script variables.",
        backBtn: "Back to Overview",
        cards: [
          {
            badge: "CLI FLAGS",
            title: "Top-Level Options & Subcommands",
            body: "Top-level flags apply across commands. Place --dry-run or -y before rm or health when invoking subcommands.",
            bullets: [
              "wpm -I <PKG> / wpm install <PKG>",
              "wpm -U <PKG> / wpm update <PKG>",
              "wpm --dry-run rm <PKG>",
              "wpm --dry-run health  |  wpm health --clean -y"
            ]
          },
          {
            badge: "INSTALL.SH",
            title: "Installer Environment Variables",
            body: "install.sh detects OS/arch, attempts to download the matching v0.1.0 release tarball, and falls back to cargo build.",
            bullets: [
              "WRAITHPM_INSTALL_DIR (default: /usr/local/bin)",
              "WRAITHPM_VERSION (default: v0.1.0)",
              "WRAITHPM_REPO (default: hchunhei81-cyber/wraithpm)"
            ]
          },
          {
            badge: "PROVIDERS",
            title: "Supported Package Backends",
            body: "Providers are probed and ranked by artifact type and dependency overhead.",
            bullets: [
              "cargo-binstall for Rust binaries",
              "brew for Homebrew formulae and bottles",
              "npm for global JavaScript CLI tools",
              "pip (with uv preference) for Python packages"
            ]
          },
          {
            badge: "VERIFICATION",
            title: "Workspace Checks",
            body: "Run lint, unit tests, and release compilation from the workspace root.",
            bullets: [
              "cargo clippy --workspace --all-targets",
              "cargo test --workspace",
              "cargo build --workspace --release"
            ]
          }
        ]
      },
      footerCopy: " — Multi-ecosystem package router and health tool in Rust.",
      footerDocs: "Documentation",
      copiedToast: "Copied to clipboard",
      themeLight: "Light",
      themeDark: "Dark"
    },
    zh: {
      langBtn: "EN",
      pill: "v0.1.0 已发布 // RUST WORKSPACE",
      kicker: "多生态包管理器路由工具",
      titleHtml: "将每个包路由到<span>最快的交付产物</span>。",
      desc: "WraithPM (wpm) 并行探测 cargo-binstall、brew、npm 与 pip/uv，按端到端执行速度打分排序，支持 --dry-run 预演，并可扫描与清理重复安装的旧版本包。",
      ctaInstall: "安装 v0.1.0",
      ctaReplay: "交互式 Dry-Run 演示",
      ctaRelease: "GitHub Release",
      tags: [
        { k: "目标平台", v: "aarch64-apple-darwin" },
        { k: "支持操作", v: "-I / -U / rm / health" },
        { k: "执行安全", v: "argv + --dry-run" }
      ],
      termTitle: "wpm v0.1.0 // 路由预览",
      termBadge: "得分 990",
      heroLines: [
        { cls: "term-purple", text: "$ wpm -I ripgrep --dry-run" },
        { cls: "term-muted", text: "正在跨生态探测 ripgrep 候选来源..." },
        { cls: "term-white", text: "  [candidate] brew -> score=990 (Homebrew PrebuiltBinary, 1 dep)" },
        { cls: "term-white", text: "  [candidate] npm  -> score=500 (Global npm CLI package)" },
        { cls: "term-white", text: "  [candidate] pip  -> score=500 (Python package via pip3)" },
        { cls: "term-purple", text: "[winner] brew (score=990): brew install ripgrep" },
        { cls: "term-muted", text: "[dry-run] 已跳过实际执行" }
      ],
      nav: {
        navWorkflow: "执行流程",
        navFeatures: "核心能力",
        navArchitecture: "工作区架构",
        navReplay: "Dry-Run 演示",
        navRoadmap: "路线图",
        navDocs: "文档"
      },
      metrics: [
        { val: "4", label: "支持包管理生态" },
        { val: "1000", label: "预编译基础分" },
        { val: "5", label: "Workspace Crate 数" },
        { val: "v0.1.0", label: "已验证发布版本" }
      ],
      workflow: {
        kicker: "执行流程",
        title: "从包查询到安全清理的四步闭环",
        desc: "并行探测可用后端、按确定性规则打分排序、通过 dry-run 预览命令，并清理可回收重复项。",
        steps: [
          { num: "01", chip: "探测", title: "并行探测后端", desc: "并发检查可用包管理器，使用参数数组调用子进程，避免 Shell 拼接。", cmd: "wpm -I ripgrep --dry-run", active: true },
          { num: "02", chip: "打分", title: "评分与排序", desc: "预编译产物优先于脚本与源码构建，并根据依赖数量扣分。", cmd: "score = base - deps * 10", active: false },
          { num: "03", chip: "计划", title: "预演或执行", desc: "在 --dry-run 下仅输出执行计划，也可直接执行安装、更新与卸载。", cmd: "wpm -U fd --dry-run", active: false },
          { num: "04", chip: "健康", title: "排查重复版本", desc: "保留重复组中较新的版本，将旧版本标记为可回收空间。", cmd: "wpm --dry-run health", active: true }
        ]
      },
      features: {
        kicker: "核心能力",
        title: "兼顾执行效率、可预期性与磁盘整洁",
        desc: "支持按关键词筛选多生态路由、命令行参数、Release 发布包与重复缓存检查能力。",
        searchPlaceholder: "搜索能力（如 brew、dry-run、health）...",
        items: [
          { id: "01", title: "多生态包路由", desc: "统一整合 cargo-binstall、brew、npm 与 pip（支持 uv），生成安装、更新与卸载计划。", tag: "已上线" },
          { id: "02", title: "产物形态打分", desc: "预编译二进制基础分最高（1000），脚本安装次之（500），源码构建较低，并结合依赖数扣分。", tag: "核心规则" },
          { id: "03", title: "安全 Dry-Run 预演", desc: "在不修改系统软件包或删除文件的情况下，查看候选得分、最终命令与清理目标。", tag: "安全模式" },
          { id: "04", title: "重复版本健康清理", desc: "对重复安装实例分组，保留最新版本，支持预览或清理较旧的可回收目录。", tag: "健康检查" },
          { id: "05", title: "Release 压缩包与回退构建", desc: "install.sh 优先下载对应平台的 v0.1.0 压缩包，找不到时自动回退 cargo build --release。", tag: "已发布" },
          { id: "06", title: "无 Shell 拼接执行", desc: "通过显式参数数组启动子命令，降低参数转义与注入风险。", tag: "安全架构" }
        ]
      },
      architecture: {
        kicker: "工作区架构",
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
            desc: "处理 -I/--install、-U/--update、rm、health、--dry-run 与 -y/--yes 参数，调度计划执行并格式化输出。",
            chips: ["clap", "install", "update", "rm", "health"],
            path: "crates/wraithpm-cli/src/main.rs"
          },
          {
            id: "router",
            layer: "路由决策层",
            name: "wraithpm-router",
            role: "打分与排序",
            title: "wraithpm-router",
            desc: "汇总各 Provider 候选方案，按打分规则计算优先级并选出最优执行计划。",
            chips: ["候选排序", "ArtifactKind", "执行计划"],
            path: "crates/wraithpm-router/src/lib.rs"
          },
          {
            id: "providers",
            layer: "生态后端层",
            name: "wraithpm-providers",
            role: "4 套包管理器后端",
            title: "wraithpm-providers",
            desc: "提供 default_providers()，封装 cargo-binstall、brew、npm 与 pip/uv 的安装、更新与卸载命令。",
            chips: ["cargo-binstall", "brew", "npm", "pip / uv"],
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
            desc: "定义跨 Crate 共享的 Trait、包元数据、清理辅助逻辑与错误类型。",
            chips: ["Provider Trait", "打分辅助", "清理规则"],
            path: "crates/wraithpm-core/src/lib.rs"
          }
        ]
      },
      replay: {
        kicker: "交互式沙盒",
        title: "Dry-Run 命令与健康检查回放",
        desc: "逐步回放 wpm v0.1.0 在安装路由、包卸载与重复健康检查下的典型终端输出。",
        nextBtn: "下一行",
        allBtn: "显示全部",
        switchBtn: "切换场景",
        resetBtn: "重置",
        scenarios: [
          {
            cmd: "wpm -I ripgrep --dry-run",
            hint: "场景 1/3：安装 ripgrep 路由预演",
            lines: [
              "[candidate] brew -> score=990 (Homebrew PrebuiltBinary with 1 dependencies) | brew install ripgrep",
              "[candidate] npm  -> score=500 (Global npm CLI package installation) | npm install -g ripgrep",
              "[candidate] pip  -> score=500 (Python package installation via pip3) | pip3 install --user ripgrep",
              "[winner] brew (score=990): brew install ripgrep",
              "[dry-run] skipped execution"
            ]
          },
          {
            cmd: "wpm --dry-run rm fd",
            hint: "场景 2/3：卸载 fd 预演（顶层选项置于子命令前）",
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
              "Found 0 reclaimable duplicate directory(ies) (~0 bytes)."
            ]
          }
        ]
      },
      roadmap: {
        kicker: "发布与路线图",
        title: "v0.1.0 基线与后续演进方向",
        desc: "查看已完成的 v0.1.0 能力以及后续计划优化的 CLI 交互与生态细节。",
        items: [
          { phase: "阶段 01", title: "多 Crate CLI、路由与 Provider 实现", desc: "完成 -I 安装、-U 更新、rm 卸载、health 健康检查以及 cargo-binstall、brew、npm、pip/uv 后端。", badge: "已完成" },
          { phase: "阶段 02", title: "v0.1.0 Release 压缩包与 install.sh", desc: "发布 wraithpm-v0.1.0-aarch64-apple-darwin.tar.gz 与 .sha256，并验证下载与源码回退流程。", badge: "已发布" },
          { phase: "阶段 03", title: "子命令后置 --dry-run 与静默探测", desc: "支持在 rm/health 后写 --dry-run，并精简 pip 探测时的冗长输出。", badge: "计划中" }
        ]
      },
      quickstart: {
        kicker: "快速开始",
        title: "安装 wpm v0.1.0",
        desc: "优先下载对应平台的预编译 Release 压缩包，未命中时自动回退到 cargo build --release。",
        commands: [
          { label: "一键安装", cmd: "curl -fsSL https://raw.githubusercontent.com/hchunhei81-cyber/wraithpm/v0.1.0/install.sh | bash" },
          { label: "路由预演", cmd: "wpm -I ripgrep --dry-run" },
          { label: "健康检查", cmd: "wpm --dry-run health" }
        ]
      },
      docs: {
        kicker: "参考文档",
        title: "WraithPM (wpm) v0.1.0 使用手册",
        desc: "汇总命令行选项位置、安装脚本环境变量、支持生态与本地工作区校验命令。",
        backBtn: "返回总览",
        cards: [
          {
            badge: "命令行参数",
            title: "顶层选项与子命令用法",
            body: "顶层选项作用于全局流程；在 rm 或 health 子命令中使用 --dry-run 或 -y 时建议写在子命令之前。",
            bullets: [
              "wpm -I <PKG> / wpm install <PKG>",
              "wpm -U <PKG> / wpm update <PKG>",
              "wpm --dry-run rm <PKG>",
              "wpm --dry-run health  |  wpm health --clean -y"
            ]
          },
          {
            badge: "INSTALL.SH",
            title: "安装脚本环境变量",
            body: "install.sh 自动识别系统与架构，优先拉取 v0.1.0 预编译包，必要时回退源码构建。",
            bullets: [
              "WRAITHPM_INSTALL_DIR（默认 /usr/local/bin）",
              "WRAITHPM_VERSION（默认 v0.1.0）",
              "WRAITHPM_REPO（默认 hchunhei81-cyber/wraithpm）"
            ]
          },
          {
            badge: "生态后端",
            title: "内置 Providers",
            body: "根据产物类型与依赖开销对候选方案打分排序。",
            bullets: [
              "cargo-binstall：Rust 预编译二进制",
              "brew：Homebrew Formula / Bottle",
              "npm：全局 Node CLI 包",
              "pip（优先 uv）：Python 包管理"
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
      footerCopy: " — 基于 Rust 的多生态包管理器路由与健康检查工具。",
      footerDocs: "参考文档",
      copiedToast: "已复制到剪贴板",
      themeLight: "浅色",
      themeDark: "深色"
    }
  };

  let currentLang = "en";
  let isLight = false;
  let selectedArchId = "cli";
  let scenarioIndex = 0;
  let replayStep = 0;
  let filterQuery = "";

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
    const landing = document.getElementById("landing-view");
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
    document.getElementById("workflow-kicker").textContent = data.workflow.kicker;
    document.getElementById("workflow-title").textContent = data.workflow.title;
    document.getElementById("workflow-desc").textContent = data.workflow.desc;

    const grid = document.getElementById("flow-grid");
    grid.innerHTML = "";
    data.workflow.steps.forEach(function (step) {
      const card = document.createElement("article");
      card.className = "flow-card" + (step.active ? " is-highlighted" : "");

      const top = document.createElement("div");
      top.className = "flow-top";
      const num = document.createElement("span");
      num.className = "flow-num";
      num.textContent = step.num;
      const chip = document.createElement("span");
      chip.className = "flow-chip";
      chip.textContent = step.chip;
      top.appendChild(num);
      top.appendChild(chip);

      const body = document.createElement("div");
      const h3 = document.createElement("h3");
      h3.textContent = step.title;
      const p = document.createElement("p");
      p.textContent = step.desc;
      body.appendChild(h3);
      body.appendChild(p);

      const cmd = document.createElement("code");
      cmd.className = "flow-cmd";
      cmd.textContent = step.cmd;

      card.appendChild(top);
      card.appendChild(body);
      card.appendChild(cmd);
      grid.appendChild(card);
    });
  }

  function renderFeatures(data) {
    document.getElementById("features-kicker").textContent = data.features.kicker;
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

      const top = document.createElement("div");
      const idx = document.createElement("span");
      idx.className = "feature-index";
      idx.textContent = item.id;
      const h3 = document.createElement("h3");
      h3.textContent = item.title;
      const p = document.createElement("p");
      p.textContent = item.desc;
      top.appendChild(idx);
      top.appendChild(h3);
      top.appendChild(p);

      const tag = document.createElement("span");
      tag.className = "status-tag";
      tag.textContent = item.tag;

      card.appendChild(top);
      card.appendChild(tag);
      grid.appendChild(card);
    });
  }

  function renderArchitecture(data) {
    document.getElementById("arch-kicker").textContent = data.architecture.kicker;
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
      btn.className = "arch-btn" + (node.id === selectedArchId ? " is-selected" : "");

      const left = document.createElement("div");
      const small = document.createElement("small");
      small.textContent = node.layer;
      const strong = document.createElement("strong");
      strong.textContent = node.name;
      left.appendChild(small);
      left.appendChild(strong);

      const right = document.createElement("span");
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

    const kicker = document.createElement("div");
    kicker.className = "section-kicker";
    kicker.textContent = currentNode.layer;

    const h3 = document.createElement("h3");
    h3.textContent = currentNode.title;

    const p = document.createElement("p");
    p.textContent = currentNode.desc;

    const chips = document.createElement("div");
    chips.className = "arch-chips";
    currentNode.chips.forEach(function (c) {
      const chip = document.createElement("span");
      chip.textContent = c;
      chips.appendChild(chip);
    });

    const note = document.createElement("div");
    note.className = "arch-note";
    note.textContent = data.architecture.notePrefix + currentNode.path;

    detail.appendChild(kicker);
    detail.appendChild(h3);
    detail.appendChild(p);
    detail.appendChild(chips);
    detail.appendChild(note);
  }

  function renderReplay(data) {
    const r = data.replay;
    document.getElementById("replay-kicker").textContent = r.kicker;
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
    document.getElementById("roadmap-kicker").textContent = data.roadmap.kicker;
    document.getElementById("roadmap-title").textContent = data.roadmap.title;
    document.getElementById("roadmap-desc").textContent = data.roadmap.desc;

    const list = document.getElementById("roadmap-list");
    list.innerHTML = "";
    data.roadmap.items.forEach(function (item, idx) {
      const row = document.createElement("article");
      row.className = "roadmap-row" + (idx < 2 ? " is-done" : "");

      const left = document.createElement("div");
      const small = document.createElement("small");
      small.textContent = item.phase;
      const h3 = document.createElement("h3");
      h3.textContent = item.title;
      const p = document.createElement("p");
      p.textContent = item.desc;
      left.appendChild(small);
      left.appendChild(h3);
      left.appendChild(p);

      const badge = document.createElement("span");
      badge.className = "roadmap-badge";
      badge.textContent = item.badge;

      row.appendChild(left);
      row.appendChild(badge);
      list.appendChild(row);
    });
  }

  function renderQuickstart(data) {
    document.getElementById("qs-kicker").textContent = data.quickstart.kicker;
    document.getElementById("qs-title").textContent = data.quickstart.title;
    document.getElementById("qs-desc").textContent = data.quickstart.desc;

    const stack = document.getElementById("cmd-stack");
    stack.innerHTML = "";
    data.quickstart.commands.forEach(function (entry) {
      const row = document.createElement("div");
      row.className = "cmd-row";

      const code = document.createElement("code");
      code.textContent = entry.cmd;

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "copy-action";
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
    document.getElementById("doc-kicker").textContent = data.docs.kicker;
    document.getElementById("doc-title").textContent = data.docs.title;
    document.getElementById("doc-desc").textContent = data.docs.desc;
    document.getElementById("back-to-landing").textContent = data.docs.backBtn;

    const container = document.getElementById("doc-cards");
    container.innerHTML = "";
    data.docs.cards.forEach(function (c) {
      const box = document.createElement("article");
      box.className = "doc-box";

      const badge = document.createElement("span");
      badge.className = "status-tag";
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
    document.documentElement.lang = currentLang === "zh" ? "zh-CN" : "en";
    document.getElementById("lang-switch").textContent = data.langBtn;

    const themeBtn = document.getElementById("theme-toggle");
    themeBtn.textContent = isLight ? data.themeDark : data.themeLight;

    document.querySelectorAll("[data-i18n]").forEach(function (el) {
      const key = el.getAttribute("data-i18n");
      if (data.nav[key]) {
        el.textContent = data.nav[key];
      }
    });

    document.getElementById("hero-pill").textContent = data.pill;
    document.getElementById("hero-kicker").textContent = data.kicker;
    document.getElementById("hero-title").innerHTML = data.titleHtml;
    document.getElementById("hero-desc").textContent = data.desc;
    document.getElementById("cta-install").textContent = data.ctaInstall;
    document.getElementById("cta-replay").textContent = data.ctaReplay;
    document.getElementById("cta-release").textContent = data.ctaRelease;
    document.getElementById("hero-term-title").textContent = data.termTitle;
    document.getElementById("hero-term-badge").textContent = data.termBadge;

    const tagsEl = document.getElementById("hero-tags");
    tagsEl.innerHTML = "";
    data.tags.forEach(function (t) {
      const span = document.createElement("span");
      const b = document.createElement("b");
      b.textContent = t.k + " ";
      span.appendChild(b);
      span.appendChild(document.createTextNode(t.v));
      tagsEl.appendChild(span);
    });

    renderHeroTerminal(data);
    renderMetrics(data);
    renderWorkflow(data);
    renderFeatures(data);
    renderArchitecture(data);
    renderReplay(data);
    renderRoadmap(data);
    renderQuickstart(data);
    renderDocs(data);

    document.getElementById("footer-copy").textContent = data.footerCopy;
    document.getElementById("footer-docs-link").textContent = data.footerDocs;
  }

  function bindEvents() {
    document.getElementById("lang-switch").addEventListener("click", function () {
      currentLang = currentLang === "en" ? "zh" : "en";
      applyLanguage();
    });

    document.getElementById("theme-toggle").addEventListener("click", function () {
      isLight = !isLight;
      document.body.classList.toggle("light-mode", isLight);
      const data = SITE_DATA[currentLang];
      document.getElementById("theme-toggle").textContent = isLight ? data.themeDark : data.themeLight;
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
  });
})();
