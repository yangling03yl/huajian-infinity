# Agent & Engineer Guide

> 面向本仓库的 AI Agent 与人类工程师。正文中文，代码标识符保持英文。  
> 原 `README.md` 已删除；仓库只保留构建必需文件，本文档只记录项目结构、核心规范、红线、数据格式和常见修改入口。

---

## 1. 项目结构

```text
.
├── .gitignore                  生成物与本地环境忽略规则
├── index.html                  Vite 前端入口
├── package.json                npm 脚本与前端依赖
├── package-lock.json           npm 依赖锁定
├── vite.config.js              Vite 配置
├── svelte.config.js            Svelte 预处理器配置
├── tsconfig.json               TypeScript 配置
├── agent_and_engineer.md       本文件
│
├── src/                        Svelte 5 前端
│   ├── main.ts                 挂载入口
│   ├── App.svelte              应用外壳、启动恢复、主题、设置、窗口控制
│   ├── app.css                 「纸墨」设计系统：主题变量、通用控件、编辑器排版
│   ├── assets/fonts/           PDF 导出用中文字体
│   ├── components/             UI 组件
│   │   ├── Sidebar.svelte      花匣列表、新建/打开、花匣排序
│   │   ├── BoxItem.svelte      单个花匣及其花笺列表
│   │   ├── TabBar.svelte       已打开花笺标签（顶栏整行都是标签）
│   │   ├── EditorPane.svelte   编辑器生命周期、保存、快照、导出
│   │   ├── Toolbar.svelte      标题、字号、历史、快照、导出
│   │   ├── SnapshotPanel.svelte 快照列表与操作（与纸面并排的一栏）
│   │   ├── DiffPane.svelte     快照差异与预览
│   │   ├── SettingsMenu.svelte 设置菜单：界面样式、字数统计规则
│   │   ├── StatusBar.svelte    状态栏（花匣信息、字数、保存状态、版本）
│   │   ├── ColorPicker.svelte  颜色选择
│   │   ├── NewBoxModal.svelte  新建花匣
│   │   ├── Modal.svelte        通用确认弹窗
│   │   └── Icon.svelte         统一图标渲染（路径数据在 lib/icons.ts）
│   └── lib/
│       ├── api.ts              Tauri invoke 封装
│       ├── types.ts            共享类型（含 WidthMode、WordCountRule）
│       ├── stores.ts           全局状态与花匣/花笺操作
│       ├── editor.ts           Milkdown 初始化、编辑器接口、字数统计
│       ├── clipboard.ts        纯文本剪贴板按行输出（段落间单换行）
│       ├── font-size.ts        段落字号模型、序列化、旧格式迁移
│       ├── note-history.ts     会话内退回/前进历史
│       ├── session.ts          保存协调器
│       ├── sanitize.ts         安全 Markdown 渲染
│       ├── export.ts           Markdown / PDF 导出
│       ├── diff.ts             行级差异
│       ├── dnd.ts              指针拖拽
│       ├── colors.ts           调色盘
│       ├── themes.ts           五套主题的浅色/深色令牌
│       ├── icons.ts            图标路径数据
│       └── vendor-types.d.ts   第三方包类型补充
│
└── src-tauri/                  Rust + Tauri 后端
    ├── src/
    │   ├── main.rs             程序入口
    │   ├── lib.rs              Tauri 组装、插件、单实例、关窗握手、命令注册
    │   ├── commands.rs         Tauri 命令
    │   ├── box_store.rs        .hxl 打包/解包、笔记与快照 CRUD
    │   ├── note_doc.rs         笔记 md 分段格式
    │   ├── models.rs           数据结构
    │   ├── paths.rs            用户数据目录与旧数据迁移
    │   └── settings.rs         设置读写与迁移
    ├── capabilities/           Tauri 权限声明
    ├── icons/                  应用图标（png / icns / ico）
    ├── licenses/               协议原文：deb copyright 与 MSI 许可页共用
    ├── Cargo.toml / Cargo.lock
    ├── build.rs
    ├── tauri.conf.json         身份、版本、窗口、CSP、打包配置
    └── huajian-infinity.desktop.template
```

生成物，不进 Git：

- `node_modules/`
- `dist/`
- `src-tauri/target/`
- `src-tauri/gen/schemas/`

---

## 2. 核心规范

### 2.1 数据与文件安全（强制）

- 所有落盘必须原子：临时文件 → `fsync` → rename。
- 每个会话第一次真正写入花匣前，必须备份 `<花匣名>.hxl.bak`；备份本身也要原子写，上一代备份轮转为 `.hxl.bak.prev`，花匣改名时备份一并迁移。
- 整包覆盖前必须做外部修改检测：磁盘上的花匣若已不是本次会话读到/写出的那一份（同步目录、另一台设备、别的程序），中止保存并提示用户先导出，不得覆盖。
- 写盘失败必须回滚内存状态，不能留下“内存改了、磁盘没改”的半状态。
- 路径、文件名、`note.file` 必须先校验再 I/O。
- 不允许静默丢数据；失败必须返回中文错误并让用户看见。
- 用户数据根目录与 app 标识符无关（固定 `<config_dir>/huajian`），改标识符或并存安装不得影响既有数据。

### 2.2 前端

- 使用 Svelte 5 runes：`$state`、`$derived`、`$effect`；状态集中放 `stores.ts`，不引入新的状态管理库。
- 所有后端调用统一走 `src/lib/api.ts`，组件不直接 `invoke`。
- 保存链路不可绕过：保留去抖自动保存、写入串行队列、切标签/关花匣/关窗口前的 flush。
- 样式只用 `app.css` 的「纸墨」令牌与主题变量（`--desk` / `--chrome` / `--canvas` / `--paper` / `--ink*` / `--accent` / `--line`），不硬编码主题色；新增主题只在 `themes.ts` 给基础色，派生令牌由 `app.css` 用 `color-mix` 统一推导。
- 图标统一走 `Icon.svelte` + `lib/icons.ts`，不混用 Unicode 字形与手写 SVG。
- 代码注释、错误提示、界面文案保持中文。
- 新增 npm 运行时依赖必须先确认。

### 2.3 后端 Rust

- 新增 Tauri 命令必须同步四处：`commands.rs`、`lib.rs`、`api.ts`、`types.ts`。
- 用户输入不 `panic`：路径、文件名、格式异常返回中文错误，不对用户数据 `unwrap`。
- 写失败必须回滚；先校验再 I/O。
- 核心逻辑补 `#[cfg(test)]` 单元测试。
- 关键逻辑旁用注释记录不变量和历史坑。

### 2.4 数据格式兼容

- 旧版 `.hxl`、无标记笔记、旧 `settings.json` 必须可读。
- 笔记解析/序列化必须满足 `parse(serialize(x)) == x`，保留尾部空白和空行。
- 修改 `.hxl`、笔记 md、`settings.json` 格式时必须提供迁移或回填；新增字段一律带默认值并容忍未知值回落。
- 保留 `<!--hxl:` 行首转义规则，防止用户正文截断。
- 快照元信息、版本号和分段结构保持稳定。
- 改格式必须补旧格式、往返、边界内容测试。

### 2.5 测试与验收

- 前端改动：`npm run check` 必须通过（0 错误 0 警告）。
- Rust 改动：`cargo test --manifest-path src-tauri/Cargo.toml` 必须通过。
- 导出改动：手工导出 Markdown 与 PDF，确认仍走 `renderSafeMarkdown` 并过滤原始 HTML 与危险链接协议。
- 保存链路改动：必须手工冒烟自动保存、切标签、关花匣、关窗口。
- 交付包：`npm run tauri build -- --bundles deb`（只出本机能用的 deb），产物在 `src-tauri/target/release/bundle/deb/`；arm64 / loongarch64 / Windows MSI 由仓库外的构建脚本完成，脚本与日志不进 Git。
- 不允许带失败检查交付。
- 汇报必须写清跑了什么、结果如何、还有什么风险。

### 2.6 Git 与协作

- 提交信息用中文、简短，一次提交只做一件事。
- 禁止提交生成物：`node_modules`、`dist`、`target`、`gen/schemas`。
- Agent 不擅自提交，除非用户明确要求。
- 远端是 GitHub 与 Gitee 两个仓库；推送、打标签、建发行版、上传附件同样只在用户明确要求时执行。
- 不重写已推送历史，不 `force push`。
- 交付时说明哪些已提交、哪些还在工作区。

### 2.7 Agent 操作

- 先读相关文件和注释，不凭猜测改代码。
- 最小改动，不顺手重构、不格式化无关代码。
- 不碰用户数据：不删除 `.hxl`、`.bak`、`settings.json` 和用户正文。
- 删除文件、重置分支、批量改名前必须先确认。
- 构建/安装只在用户明确要求时执行；`dpkg -i`、卸载、删目录属于不可逆操作，先确认再动手。
- 令牌只用于当次命令，不写入仓库、`git config` 或任何脚本文件；用完删除临时凭据文件。
- 应用带 `tauri-plugin-single-instance`：第二个实例会立即退出，验证时不要与用户正在运行的窗口抢同一份数据。
- 汇报：改了什么、为什么改、测了什么、有什么风险。

---

## 3. 红线

1. **不得擅自引入依赖**：新增 npm / Cargo 运行时依赖必须先确认。
2. **不得提交生成物**：`node_modules`、`dist`、`target`、`gen/schemas` 不进 Git。
3. **不得削弱安全渲染**：快照预览和 PDF 导出必须过滤原始 HTML 与危险链接协议；预览里的外链图片降级为替代文本、链接输出为纯文本（不渲染可点击的 `<a>`），应用导航由 `lib.rs` 的导航守卫白名单把关。
4. **不得绕过保存链路**：不能去掉写队列、flush、关窗握手，不能造成丢字。
5. **不得无迁移改数据格式**：`.hxl`、笔记 md、`settings.json` 改动必须兼容旧文件。
6. **不得删除用户数据**：`.hxl`、`.bak`、`settings.json` 及用户正文一律不能主动删。

---

## 4. 数据格式

### 4.1 `.hxl` 花匣

本质是 tar 包：

```text
花匣.hxl
├── box.json              # 版本、名字、创建时间、笔记元信息
└── notes/<uuid>.md       # 正文 + 快照
```

- 花匣名以磁盘文件名为准，`box.json.name` 只是缓存。
- 每次保存重新打包整个花匣。
- 同一路径不重复打开；Linux 路径区分大小写，Windows / macOS 走 `box_store.rs` 里的大小写不敏感兜底比较。
- 同目录下的备份：`花匣.hxl.bak` 是本次会话第一次写入前的内容，`花匣.hxl.bak.prev` 是上一代备份；只保留两代，不进 Git。

### 4.2 笔记 md

```text
<!--hxl:body-->
（正文 Markdown）
<!--hxl:/body-->

<!--hxl:snapshots-->
<!--hxl:snapshot-start {"id":"…","version":1,"label":"快照 1","created_at":"…"}-->
（快照内容）
<!--hxl:snapshot-end-->
<!--hxl:/snapshots-->
```

- 用户正文中出现类似标记时，按行首转义规则处理。
- 无标记的旧文件整体视为正文。
- 快照永久保存在笔记文件中。

### 4.3 `settings.json`

```text
Linux:   ~/.config/huajian/花笺/settings.json
Windows: %APPDATA%\huajian\花笺\settings.json
macOS:   ~/Library/Application Support/huajian/花笺/settings.json
```

字段：`theme`、`dark`、`sidebar_width`、`width_mode`（`left75` / `full`）、`word_count_rule`（`char` / `word2`）、`boxes`。

- `full_width` 是已废弃的旧字段，只读不写。
- 未知取值（已删除的宽度档、未知字数规则）在 `AppSettings::sanitized()` 里回落到默认。

---

## 5. 常见修改入口

| 需求 | 主要文件 |
|---|---|
| 编辑器行为 | `src/lib/editor.ts`、`src/components/EditorPane.svelte` |
| 段落字号/标题样式 | `src/lib/font-size.ts`、`src/app.css` |
| 自动保存/关闭保存 | `EditorPane.svelte`、`session.ts`、`lib.rs` |
| 花匣格式 | `box_store.rs`、`note_doc.rs` |
| 笔记文件格式 | `note_doc.rs` |
| 用户数据目录/迁移 | `paths.rs`、`settings.rs` |
| 新增 Tauri 命令 | `commands.rs`、`lib.rs`、`api.ts`、`types.ts` |
| 主题 | `themes.ts`、`app.css` |
| 设置项 | `SettingsMenu.svelte`、`App.svelte`、`stores.ts`、`settings.rs`、`commands.rs` |
| 字数统计 | `editor.ts`、`StatusBar.svelte`、`stores.ts` |
| 图标 | `lib/icons.ts`、`components/Icon.svelte` |
| 导出 | `export.ts`、`sanitize.ts` |
| 打包配置 | `tauri.conf.json`、`Cargo.toml`、桌面模板、`icons/` |
| 跨平台打包 | 仓库外构建脚本（`.build-rc5/`）：`build-deb.sh`、`build-loongarch64.sh`、`build-msi.sh` |

---

## 6. 一句话

**前端 Svelte 负责交互与编辑体验，Rust 负责把整个花匣当作 tar 包安全地读写。**  
重点文件：`box_store.rs`、`note_doc.rs`、`EditorPane.svelte`、`font-size.ts`。
