# `.plinth/` 工作区规范

> 类型：现行规范（长期维护）

本文定义工作区元数据目录 `.plinth/` 的文件布局、边界约定、安全规则。

---

## 1. 设计原则

本规范借鉴 Git / Claude Code / Agent Trace / Quiet MD 的工程实践，坚持四条原则：

1. **`.md` 正文零污染**：用户的 Markdown 源文件始终保持标准、干净、可读的纯文本。不得向 `.md` 正文或末尾注入私有坐标块、HTML 注释或标注尾注。
2. **两层数据物理隔离**：
   - **共享配置（Config）**：人类可读的声明式项目配置（`.plinth/config.json`），可随工作区同步或按需纳入版本控制。
   - **可丢弃本机缓存（Cache）**：基线快照等派生缓存（`.plinth/cache/`），随时可删可重建，默认不进 Git、不跨设备同步。
3. **版本化、宽容解析与原子写入**：
   - 持久化元数据携带显式版本号（`version: 1`），保留或宽容未知字段，保证老版本不轻易破坏新版本数据。
   - 写入采用「同目录临时文件 + 落盘同步 + 原子替换」，避免崩溃或同步中途写坏文件。
4. **不可信工作区安全边界**：
   - 任何目录里的 `.plinth/` 都可能来自外部仓库或他人分享的文件夹。
   - 必须校验相对路径禁止越界（拒绝 `..`、跨盘符或工作区外路径、禁止指向 `.plinth/` 自身），限制单侧栏元数据文件体积上限（`4 MiB`），解析失败时静默降级、绝不阻断打开或编辑 `.md`。
   - 外部可执行命令（如格式化器）继续沿用显式授权机制；遇到其他工具的配置目录（如 `.obsidian/app.json`）仅只读兼容、绝不改写。

---

## 2. `.plinth/` 目录布局（v1）与本机写锁

### 2.1 工作区目录结构

```text
<workspace-root>/
├── notes/
│   └── draft.md                 # 唯一事实来源：100% 纯净 Markdown
└── .plinth/
    ├── .gitignore               # 首次初始化一次性生成，保护用户后续自定义修改
    ├── config.json              # 工作区配置（JSONC，支持 format 与 markdown）
    └── cache/                   # [可丢弃本机缓存] 已被 .plinth/.gitignore 忽略
```

各文件规则：

- **`.plinth/.gitignore`**：首次在工作区创建 `.plinth/` 时，仅当 `.plinth/.gitignore` 不存在时写入一次默认规则（忽略 `cache/`、`*.tmp`、`*.bak`、`.DS_Store`）。此后若用户手动修改或删除该文件，Plinth 不再覆盖或重建，尊重用户的 Git 管理意图。
- **`.plinth/config.json`**：项目级 JSONC 配置，当前支持 `format` 与 `markdown` 两节；非项目级配置键（如 `editor`、`ui`）报告后忽略，防止打开陌生仓库时意外篡改用户全局界面设置。

### 2.2 本机写锁（绝不放入 `.plinth/`）

- 写锁用于同一台机器上 GUI 编辑器与独立 CLI 之间的并发写互斥，**严禁将 `.lock` 文件放在工作区 `.plinth/` 内**，否则会随 iCloud / Git 同步到其他设备造成跨机误锁。
- 本机写锁统一存放在本机用户状态目录 `locks/<workspace-id>.lock`：
  - **macOS**：`~/Library/Application Support/plinth/locks/<workspace-id>.lock`
  - **Linux**：`$XDG_STATE_HOME/plinth/locks/<workspace-id>.lock`（默认 `~/.local/state/plinth/locks/<workspace-id>.lock`）
  - **Windows**：`%LOCALAPPDATA%\plinth\locks\<workspace-id>.lock`（便携版为 `<exe_dir>/data/locks/<workspace-id>.lock`）
- `<workspace-id>` 为规范化工作区根路径的 64 位 FNV-1a 十六进制哈希（16 字符）。锁只在单次原子写入或事务提交期间短暂持有，释放后不影响其他进程读写。
