# CCenv — Claude Code 插件环境管理器

> 为 Claude Code 提供隔离的插件环境管理。
> 每个环境拥有独立的 CLAUDE.md、hooks、skills、commands、agents 和 settings 配置。
> 提供 **CLI** 和 **桌面 GUI**（Tauri 2 + React）两种交互方式。

## 为什么需要 CCenv？

Claude Code 的 `~/.claude/` 目录承载了所有插件配置（oh-my-claudecode、context7 等），多插件共存时容易出现：

- **文件污染** — 插件 A 的 hooks 影响插件 B 的行为
- **配置冲突** — 不同场景需要不同的 settings.json
- **切换困难** — 手动备份/还原文件容易遗漏

CCenv 通过 **环境隔离 + 原子切换** 解决这些问题：

```
~/.claude/ (live)          ← Claude Code 读取的实际目录
    │
    └── 由 CCenv 管理
         │
~/.ccenv/envs/
    ├── default/           ← 初始化时从 ~/.claude/ 快照
    ├── omc-full/          ← oh-my-claudecode 全量配置
    ├── minimal/           ← 精简环境
    └── dev-project/       ← 项目专属环境
```

## 快速上手

```bash
# 构建
cargo build --release

# 初始化 — 从当前 ~/.claude/ 创建 default 环境
ccenv init

# 创建新环境
ccenv create omc-full -d "OMC 全量配置"
ccenv create minimal --empty -d "空白环境"

# 切换环境（安全原子交换）
ccenv use omc-full

# 查看状态
ccenv list
ccenv current
```

## 命令参考

### 环境管理

| 命令 | 说明 |
|------|------|
| `ccenv init` | 初始化 CCenv，从 `~/.claude/` 创建 default 环境 |
| `ccenv create <名称>` | 创建新环境（`--from <env>` 克隆 / `--empty` 空白） |
| `ccenv use <名称>` | 切换到指定环境（三阶段原子交换） |
| `ccenv list` | 列出所有环境 |
| `ccenv current` | 显示当前活跃环境 |
| `ccenv delete <名称>` | 删除环境（`--force` 跳过确认） |
| `ccenv snapshot` | 将当前 `~/.claude/` 同步到活跃环境 |
| `ccenv rename <旧名> <新名>` | 重命名环境 |

> 环境命令也可通过 `ccenv env <子命令>` 命名空间访问，例如 `ccenv env list`、`ccenv env use omc-full`。

### 高级操作

| 命令 | 说明 |
|------|------|
| `ccenv clone <源> <目标>` | 选择性克隆（`--exclude hooks,skills` / `--only settings` / `--strip-plugin omc`） |
| `ccenv diff <环境1> <环境2>` | 对比两个环境（CLAUDE.md 结构差异、settings 差异、文件级差异） |
| `ccenv doctor` | 健康检查（10 项检测：配置漂移、孤立目录、事务状态等） |
| `ccenv export <名称>` | 导出为 .tar.gz（含 manifest.json） |
| `ccenv import <文件>` | 导入环境包（`--name` 覆盖名称） |
| `ccenv backup` | 全量备份 `~/.claude/`（`--output` 指定路径） |
| `ccenv restore <文件>` | 从备份还原 `~/.claude/` |
| `ccenv completions <shell>` | 生成 shell 补全（bash/zsh/fish/powershell） |

### 模板系统

| 命令 | 说明 |
|------|------|
| `ccenv template list` | 列出预置模板 |
| `ccenv template apply <模板名> <环境名>` | 应用模板到指定环境 |

内置模板：

- **minimal** — 基础 CLAUDE.md + thinking 启用
- **developer** — 开发者配置 + 编码规范 + output-style
- **clean** — 空白配置，无插件

### CLAUDE.md 管理

| 命令 | 说明 |
|------|------|
| `ccenv md show` | 显示 CLAUDE.md 结构（用户段/插件段分析） |
| `ccenv md stats` | 统计信息（行数、token 估算） |
| `ccenv md edit-user` | 编辑用户内容（`--content` 内联 / `--from-file` 文件 / 默认 $EDITOR） |

### 插件管理

| 命令 | 说明 |
|------|------|
| `ccenv plugin scan` | 扫描 `~/.claude/` 发现已安装插件 |
| `ccenv plugin list` | 列出当前环境所有插件 |
| `ccenv plugin info <id>` | 显示插件详情（检测源、资源统计） |
| `ccenv plugin enable <id>` | 启用插件 |
| `ccenv plugin disable <id>` | 禁用插件 |
| `ccenv plugin remove <id>` | 移除插件追踪 |
| `ccenv plugin sync` | 同步实时检测结果到数据库 |

插件检测支持三种来源：
1. **settings.json** — `enabledPlugins` 声明
2. **CLAUDE.md** — 标记注释（`<!-- OMC:START -->` 等）
3. **已知指纹** — 目录/文件特征匹配

### 项目级管理

| 命令 | 说明 |
|------|------|
| `ccenv project use <环境名>` | 将环境应用到 `./.claude/`（项目级） |
| `ccenv project snapshot <环境名>` | 将 `./.claude/` 快照到指定环境 |
| `ccenv project status` | 显示项目级 `.claude/` 状态 |

项目级命令使用同一环境库 (`~/.ccenv/envs/`)，目标为当前目录的 `.claude/` 而非全局 `~/.claude/`。

## 架构

```
CCenv (Cargo 工作区)
├── crates/
│   ├── ccenv-core/          # 核心库（可独立使用）
│   │   ├── core/
│   │   │   ├── env_manager.rs       # 环境增删改查 + 切换
│   │   │   ├── transaction_engine.rs # 三阶段原子交换 (准备→交换→提交)
│   │   │   ├── plugin_manager.rs    # 插件扫描/启用/禁用/同步
│   │   │   ├── clone_engine.rs      # 选择性克隆
│   │   │   ├── diff_engine.rs       # 环境对比
│   │   │   ├── doctor.rs            # 健康检查
│   │   │   ├── export_engine.rs     # 导入/导出
│   │   │   ├── backup_engine.rs     # 全量备份/还原
│   │   │   └── template_engine.rs   # 模板系统
│   │   ├── parsers/
│   │   │   ├── claude_md.rs         # CLAUDE.md 段落解析器
│   │   │   ├── settings_json.rs     # settings.json 分层解析器
│   │   │   └── plugin_detector.rs   # 多源插件检测
│   │   ├── storage/
│   │   │   ├── database.rs          # SQLite 数据库 (rusqlite)
│   │   │   ├── filesystem.rs        # 受管文件快照/还原
│   │   │   └── paths.rs             # 路径管理
│   │   ├── models/
│   │   │   ├── environment.rs       # 环境模型
│   │   │   ├── managed_paths.rs     # 受管文件/目录定义
│   │   │   └── plugin.rs            # 插件模型
│   │   └── utils/
│   │       ├── error.rs             # 统一错误类型
│   │       └── lock.rs              # 文件锁
│   │
│   ├── ccenv-cli/           # 命令行工具
│   │   └── src/
│   │       ├── main.rs              # 命令路由
│   │       ├── display.rs           # 格式化输出
│   │       └── cli/
│   │           ├── env_commands.rs       # 环境命令处理
│   │           ├── advanced_commands.rs  # 高级命令处理
│   │           ├── plugin_commands.rs    # 插件命令处理
│   │           ├── md_commands.rs        # CLAUDE.md 命令处理
│   │           └── project_commands.rs   # 项目级命令处理
│   │
│   └── ccenv-gui/           # 桌面 GUI（Tauri 2 + React）
│       ├── tauri.conf.json          # Tauri 窗口/安全/构建配置
│       ├── build.rs                 # Tauri 构建脚本
│       ├── capabilities/            # Tauri 权限声明
│       ├── icons/                   # 应用图标
│       ├── src/                     # Rust 后端
│       │   ├── main.rs              # 入口
│       │   ├── lib.rs               # Tauri Builder + 命令注册
│       │   ├── state.rs             # AppState (CcenvPaths)
│       │   ├── error.rs             # CommandError + spawn_blocking_cmd
│       │   └── commands/            # 5 个命令模块 (23 个 Tauri 命令)
│       │       ├── env_commands.rs       # 环境 CRUD + 切换
│       │       ├── plugin_commands.rs    # 插件管理
│       │       ├── system_commands.rs    # 系统信息/健康检查/对比
│       │       ├── backup_commands.rs    # 备份/还原/导出/导入
│       │       └── template_commands.rs  # 模板列表/应用
│       └── frontend/               # React 前端
│           ├── package.json
│           ├── vite.config.ts
│           ├── tailwind.config.js
│           └── src/
│               ├── main.tsx         # React 入口
│               ├── App.tsx          # 路由 + 侧边栏布局
│               ├── styles/          # 玻璃拟态全局样式
│               ├── lib/             # Tauri 命令封装 + 工具函数
│               ├── contexts/        # EnvironmentContext 共享状态
│               ├── hooks/           # 自定义 Hooks
│               ├── components/      # UI 组件库
│               └── pages/           # 7 个页面
│                   ├── Dashboard.tsx       # 仪表盘
│                   ├── Environments.tsx    # 环境管理
│                   ├── Plugins.tsx         # 插件管理
│                   ├── Backup.tsx          # 备份还原
│                   ├── Templates.tsx       # 模板系统
│                   ├── Doctor.tsx          # 健康检查
│                   └── Diff.tsx            # 环境对比
```

### 核心设计决策

| 决策项 | 选择 | 理由 |
|--------|------|------|
| 技术栈 | Rust (clap v4 + rusqlite) | 零依赖分发，与 cc-switch 共享 crate |
| 切换策略 | 文件复制（非符号链接） | 安全隔离，插件更新不污染源环境 |
| 原子切换 | 三阶段事务 + 日志 | 准备→交换→提交，任何阶段失败可自动恢复 |
| 数据存储 | SQLite (`~/.ccenv/ccenv.db`) | 统一管理环境、插件、文件注册表 |
| 文件管理 | 白名单受管路径 | 仅管理 CLAUDE.md、settings.json、hooks/ 等已知路径 |
| CLAUDE.md | 段落级解析 | 区分用户内容和插件注入内容，编辑时保护插件段 |

### 事务引擎（安全切换）

环境切换使用三阶段提交，确保任何故障都可恢复：

```
阶段 1: 准备 (PREPARE)
  └─ 快照当前 ~/.claude/ → staging/current_backup/
  └─ 写事务日志 (.transaction.json)

阶段 2: 交换 (SWAP)
  └─ ~/.claude/ ← 目标环境文件
  └─ 更新事务状态

阶段 3: 提交 (COMMIT)
  └─ 更新数据库活跃环境
  └─ 清理临时目录
  └─ 删除事务日志
```

如果在任何阶段崩溃，下次执行命令时 `recover()` 会自动检测并回滚到安全状态。

## 依赖项

**ccenv-core（核心库）：**

| 依赖 | 用途 |
|------|------|
| rusqlite (bundled) | SQLite 数据库引擎 |
| serde / serde_json | JSON 序列化/反序列化 |
| toml | TOML 配置解析 |
| fs_extra / fs2 | 文件操作 + 文件锁 |
| chrono | 时间戳处理 |
| uuid | 唯一标识符生成 |
| sha2 / hex | 文件校验和计算 |
| tar / flate2 | 归档压缩（导出/导入/备份） |
| thiserror | 错误类型派生 |
| log | 日志门面 |

**ccenv-cli（命令行工具）：**

| 依赖 | 用途 |
|------|------|
| clap v4 | 命令行参数解析 |
| clap_complete | Shell 补全脚本生成 |
| colored | 终端彩色输出 |
| chrono | 备份文件名时间戳 |
| log / env_logger | 日志输出 |

**ccenv-gui（桌面应用）：**

Rust 后端：

| 依赖 | 用途 |
|------|------|
| tauri 2 | 桌面应用框架 |
| tokio | 异步运行时（阻塞命令调度） |
| serde / serde_json | 前后端数据序列化 |

React 前端：

| 依赖 | 用途 |
|------|------|
| react 18 | UI 框架 |
| react-router-dom | 页面路由 |
| @tauri-apps/api | Tauri 前端 API |
| tailwindcss | 原子化 CSS |
| vite | 构建工具 + 热更新 |

## 开发

### CLI 开发

```bash
# 构建
cargo build

# 运行测试
cargo test

# Release 构建
cargo build --release

# 安装到 ~/.cargo/bin/
cargo install --path crates/ccenv-cli
```

### GUI 开发

**环境要求：**

| 工具 | 最低版本 | 说明 |
|------|----------|------|
| Rust | 1.70+ | `rustup update stable` |
| Node.js | 18+ | 推荐 LTS 版本 |
| pnpm | 8+ | `npm install -g pnpm` |
| Tauri CLI 2 | 2.0+ | `cargo install tauri-cli --version "^2"` |

```bash
# 安装前端依赖（仅首次）
cd crates/ccenv-gui/frontend && pnpm install

# 开发模式（从项目根目录启动）
cargo tauri dev -p ccenv-gui

# 仅前端开发（无 Rust 后端，适合纯 UI 调试）
cd crates/ccenv-gui/frontend && pnpm dev

# 生产构建
cargo tauri build -p ccenv-gui
```

开发模式会同时启动 Vite 开发服务器（`localhost:5173`，热更新）和 Tauri Rust 后端（1024×768 桌面窗口）。

生产构建产物：
- **macOS DMG**: `target/release/bundle/dmg/ccenv_0.1.0_aarch64.dmg`
- **macOS App**: `target/release/bundle/macos/ccenv.app`

## 受管文件

CCenv 管理的 `~/.claude/` 路径：

| 路径 | 类型 | 说明 |
|------|------|------|
| `CLAUDE.md` | 文件 | 主配置文件 |
| `settings.json` | 文件 | Claude Code 设置 |
| `.mcp.json` | 文件 | MCP 服务器配置 |
| `hooks/` | 目录 | Hook 脚本 |
| `skills/` | 目录 | Skill 定义 |
| `commands/` | 目录 | 自定义命令 |
| `agents/` | 目录 | Agent 定义 |
| `rules/` | 目录 | 规则文件 |
| `output-styles/` | 目录 | 输出样式 |
| `hud/` | 目录 | HUD 配置 |

运行时数据（`history.jsonl`、`projects/`、`todos/` 等）不被管理，环境切换时保持不变。

## 许可证

MIT
