# ccenv-gui 运行指南

## 1. 环境要求

| 工具 | 最低版本 | 说明 |
|------|----------|------|
| Rust | 1.70+ | `rustup update stable` |
| Node.js | 18+ | 推荐 LTS 版本 |
| pnpm | 8+ | `npm install -g pnpm` |
| Tauri CLI 2 | 2.0+ | 见下方安装步骤 |

## 2. 安装依赖

```bash
# 从项目根目录开始
cd /path/to/ccenv

# 安装 Tauri CLI（仅首次）
cargo install tauri-cli --version "^2"

# 安装前端依赖
cd crates/ccenv-gui/frontend
pnpm install
```

## 3. 开发模式运行

```bash
# 从项目根目录启动（推荐）
cd /path/to/ccenv
cargo tauri dev -p ccenv-gui
```

这会同时启动：
- **Vite 开发服务器** → `http://localhost:5173`（热更新）
- **Tauri Rust 后端** → 编译并启动 1024×768 桌面窗口

> 首次启动需编译全部 Rust 依赖，约 2-5 分钟。后续增量编译很快。

## 4. 仅前端开发（不启动 Tauri）

```bash
cd crates/ccenv-gui/frontend
pnpm dev
```

浏览器访问 `http://localhost:5173`，适合纯 UI/样式调试。

> 注意：Tauri invoke 调用会失败（无 Rust 后端），页面功能不可用。

## 5. 编译检查（不启动应用）

```bash
# Rust 后端
cargo check -p ccenv-gui

# 前端 TypeScript
cd crates/ccenv-gui/frontend && npx tsc --noEmit

# 前端构建产物
cd crates/ccenv-gui/frontend && pnpm build
```

## 6. 生产构建

```bash
cd /path/to/ccenv
cargo tauri build -p ccenv-gui
```

产物位于：
- **macOS DMG**: `target/release/bundle/dmg/ccenv_0.1.0_aarch64.dmg`
- **macOS App**: `target/release/bundle/macos/ccenv.app`

## 7. 项目结构

```
crates/ccenv-gui/
├── Cargo.toml              # Rust 依赖
├── tauri.conf.json         # Tauri 窗口/安全/构建配置
├── build.rs                # Tauri 构建脚本
├── capabilities/           # Tauri 权限声明
├── icons/                  # 应用图标 (RGBA PNG)
├── src/                    # Rust 后端
│   ├── main.rs             # 入口
│   ├── lib.rs              # Tauri Builder + 22 个命令注册
│   ├── state.rs            # AppState (CcenvPaths)
│   ├── error.rs            # CommandError + spawn_blocking_cmd
│   └── commands/           # 5 个命令模块
│       ├── env_commands.rs       # 环境 CRUD + 切换 (8 命令)
│       ├── plugin_commands.rs    # 插件管理 (6 命令)
│       ├── system_commands.rs    # 系统信息/健康检查/对比 (3 命令)
│       ├── backup_commands.rs    # 备份/还原/导出/导入 (4 命令)
│       └── template_commands.rs  # 模板列表/应用 (2 命令)
└── frontend/               # React 前端
    ├── package.json
    ├── vite.config.ts
    ├── tailwind.config.js
    ├── src/
    │   ├── main.tsx         # React 入口
    │   ├── App.tsx          # 路由 + 侧边栏布局
    │   ├── styles/          # 玻璃拟态全局样式
    │   ├── lib/             # Tauri 命令封装 + 工具函数
    │   ├── contexts/        # EnvironmentContext 共享状态
    │   ├── hooks/           # 5 个自定义 Hooks
    │   ├── components/      # UI 组件库 (layout/ui/env/plugin/doctor)
    │   └── pages/           # 7 个页面
    │       ├── Dashboard.tsx
    │       ├── Environments.tsx
    │       ├── Plugins.tsx
    │       ├── Backup.tsx
    │       ├── Templates.tsx
    │       ├── Doctor.tsx
    │       └── Diff.tsx
    └── dist/                # 构建产物 (gitignored)
```

## 8. 常见问题

| 问题 | 解决方案 |
|------|----------|
| `cargo tauri` 找不到 | `cargo install tauri-cli --version "^2"` |
| 前端 `MODULE_NOT_FOUND` | `cd frontend && pnpm install` |
| Rust 首次编译慢 | 正常现象，确保 `target/` 未被清理 |
| 窗口白屏 | 检查 Vite 是否在 5173 端口运行 |
| `invoke` 调用失败 | 必须通过 `cargo tauri dev` 启动，非单独 `pnpm dev` |
| 图标报错 `not RGBA` | 图标必须为 RGBA 色彩模式 PNG |
| macOS 权限弹窗 | 系统偏好设置 → 安全性与隐私 → 允许运行 |
