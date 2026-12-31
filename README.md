# Portable Hub

Windows 平台现代化轻量级便携软件启动与管理中心（**Tauri 2 + Vue 3 + TypeScript + Rust + SQLite**）。

## 核心特性

- **完全便携 & 数据兼容**：检测到可执行文件同级 `data/` 目录时自动启用便携模式（数据库、配置与高清图标缓存均独立保存在 `data/` 下），无缝兼容 v1 `PortableHub.db`。
- **原生 Win32 能力**：高清透明 PNG 图标提取（`PrivateExtractIconsW` / `SHGetFileInfoW`）、`.lnk` 快捷方式穿透解析、单实例互斥唤醒、进程真实运行状态监测、开机自启与全局快捷键呼出（默认 `Ctrl + Alt + Space`）。
- **高可用检查更新**：基于 WinHTTP 原生代理支持与 **GitHub Releases REST API → Atom XML Feed → Web 302** 三级免限流更新检测通道。
- **全量快照备份与 U 盘迁移修复**：支持 `.phbackup` 全量快照导出/恢复（自动创建回滚点）、JSON 清单导入导出，以及 U 盘盘符变更智能识别与一键批量路径修复。

## 目录结构

```text
PortableHub/
├── src/                        # Vue 3 + TypeScript 前端
│   ├── components/             # 顶栏、软件卡片/列表、快速启动面板、设置中心与弹窗
│   ├── layouts/                # AppShell 主布局（含 Tauri 原生拖放与自定义拖拽排序）
│   ├── stores/                 # Pinia 状态管理（library、settings、theme）
│   ├── styles/                 # 设计语义 Token（浅色/深色/Win11 Mica）与全局样式
│   ├── utils/                  # 图标协议解析与分类图标预设
│   └── types/                  # TypeScript 类型定义
├── src-tauri/                  # Rust / Tauri 2 后端
│   ├── src/
│   │   ├── database.rs         # SQLite 连接、v1-v3 事务迁移、批量排序与路径修复
│   │   ├── updater.rs          # 三级免限流 GitHub 版本更新检查服务
│   │   ├── backup.rs           # .phbackup 快照备份恢复、JSON 导入导出与缓存清理
│   │   ├── process_monitor.rs  # Win32 进程快照实时运行状态检测
│   │   ├── single_instance.rs  # Win32 命名互斥锁与跨进程窗口唤醒
│   │   ├── hotkey.rs           # Win32 全局热键独立消息循环
│   │   ├── startup.rs          # Windows 注册表开机自启管理
│   │   ├── settings.rs         # 原子化 settings.json 持久化与窗口位置尺寸记忆
│   │   ├── dialog.rs           # COM IFileOpenDialog / IFileSaveDialog 原生文件对话框
│   │   ├── icon.rs             # Win32 高清图标提取与 PNG 缓存
│   │   ├── shortcut.rs         # .lnk COM 解析与拖放路径规范化
│   │   ├── launcher.rs         # 原生启动、raw_arg 参数透传与 UAC 提权
│   │   ├── scanner.rs          # 目录智能扫描过滤
│   │   ├── models.rs           # 数据模型
│   │   └── lib.rs              # Tauri 命令注册、托盘菜单与 Win11 Mica 窗口初始化
│   └── tauri.conf.json
├── build_v2_packages.ps1       # 安全便携版打包脚本（自动保护现有 data/ 目录）
└── .github/workflows/          # GitHub Actions 自动发布流水线
```

## 开发与构建

```bash
# 安装前端依赖
pnpm install

# 启动开发环境（Vite + Tauri）
pnpm tauri dev

# 类型检查并构建前端
pnpm run build

# 运行 Rust 单元测试
cargo test --manifest-path src-tauri/Cargo.toml

# 构建轻量便携版发布包（Windows，保留现有 release/.../data/）
pwsh -File build_v2_packages.ps1 -Mode Light
```
