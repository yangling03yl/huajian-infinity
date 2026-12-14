# 花笺infinity

所见即所得 Markdown 笔记。每篇花笺保存在「花匣」中，一个花匣就是一个 `.hxl` 单文件包，可整体备份、迁移或分享给他人。

- 当前版本：1.0.0
- 许可证：木兰宽松许可证，第 2 版（Mulan PSL v2），见 [LICENSE](LICENSE)
- 支持平台：Linux（x86_64 / aarch64 / loongarch64）、Windows（x64 / arm64）

## 功能

- **花匣式笔记**：一个 `.hxl` 文件就是一个花匣，内含所有花笺；文件名即花匣名，可随意拷贝或改名。
- **所见即所得编辑**：基于 Milkdown 的 Markdown 编辑器。
- **快照与修改历史**：为当前正文创建快照、查看差异、恢复或放弃；会话内可退回/前进最近十次修改。
- **导出**：导出 Markdown 或 PDF（仅正文，PDF 内嵌中文字体）。
- **界面**：五套主题（暖纸、竹青、黛蓝、墨韵、朱砂），各含浅色/深色；正文宽度两档；侧栏宽度可调。
- **段落样式**：标题级别与段落字号；`Enter` 新建段落回到默认样式，`Shift+Enter` 软换行保留当前样式。
- **整理**：花匣与花笺支持拖拽排序、自定义颜色、重命名与删除。
- **文件关联**：拖入 `.hxl` 或双击关联文件即可打开。

## 下载与安装

从仓库的 Releases 页面下载对应平台的产物：

| 平台 | 文件 |
|---|---|
| Linux x86_64 | `huajian-infinity_1.0.0_amd64.deb` |
| Linux aarch64 | `huajian-infinity_1.0.0_arm64.deb` |
| Linux loongarch64 | `huajian-infinity_1.0.0_loongarch64.deb` |
| Windows x64 | `huajian-infinity_1.0.0_x64.msi`（安装版）、`huajian-infinity_1.0.0_x64.exe`（免安装） |
| Windows arm64 | `huajian-infinity_1.0.0_arm64.msi`（安装版）、`huajian-infinity_1.0.0_arm64.exe`（免安装） |

- Linux：`sudo apt install ./huajian-infinity_1.0.0_amd64.deb`（或对应的架构文件）。
- Windows：运行 `.msi` 安装，或直接运行免安装 `.exe`。Windows 版使用系统 WebView2 运行时（Windows 11 自带；Windows 10 若缺失，请安装 Microsoft Edge WebView2 Runtime）。
- 校验值见发行版附带的 `SHA256SUMS.txt`。

## 用户数据位置

```
Linux    ~/.config/huajian/花笺/settings.json
Windows  %APPDATA%\huajian\花笺\settings.json
macOS    ~/Library/Application Support/huajian/花笺/settings.json
```

数据根目录与 app 标识符无关，整个目录可拷贝迁移。旧版 `~/.config/com.huajian.app/` 的设置会在首次启动时自动导入，旧文件改名为 `*.migrated-YYYYMMDD` 留作备份。

## 数据安全

- **原子写入**：花匣与设置都使用「临时文件 → `fsync` → 改名 → 同步目录项」。
- **自动备份**：每个会话第一次真正写入花匣前，将原文件备份为 `<花匣名>.hxl.bak`，并保留上一代为 `<花匣名>.hxl.bak.prev`；花匣改名时备份一并迁移。
- **外部修改检测**：保存前核对磁盘上的花匣是否仍是本应用上次读到/写出的那一份；被其他程序或设备改过时中止保存并提示，避免整包覆盖对方内容。
- **保存失败不丢字**：切换花笺、创建/恢复快照、退回/前进在落盘失败时中止操作并提示；关闭花匣或删除花笺前若保存失败，会弹出确认框，说明未保存的修改将被丢弃。
- **分段格式兼容**：正文与快照使用 HTML 注释分帧，用户内容中的同类标记按行首转义并严格可逆；无标记的旧笔记可整篇作为正文打开。
- **安全预览**：快照预览与 PDF 导出禁用 Markdown 原始 HTML、过滤危险链接协议；预览中的远程图片降级为替代文本，链接显示为纯文本，并限制应用导航到外部页面。

## 从旧版本升级

- 旧版 `.hxl`、无标记笔记、旧 `settings.json` 均可直接读取。
- 升级后首次启动会自动迁移旧配置目录；标题与快照格式保持兼容。
- 若旧版本曾把花匣名存进 `box.json`，打开时会以磁盘文件名为准并在下一次保存时回填。

## 构建

### 前置

- Node.js 20+ 与 npm
- Rust 稳定版工具链（`rustup`）
- Linux 系统依赖：`libwebkit2gtk-4.1-dev`、`libgtk-3-dev`、`libayatana-appindicator3-dev`、`librsvg2-dev`、`build-essential`、`pkg-config`、`libssl-dev`

### 命令

```bash
npm ci                                              # 按 package-lock.json 安装依赖
npm run check                                       # 前端类型检查（svelte-check）
cargo test --manifest-path src-tauri/Cargo.toml     # Rust 单元测试
npm run tauri build -- --bundles deb                # 构建当前平台的 deb
```

各平台专用构建：

- Linux aarch64 / loongarch64 需要对应的 sysroot、交叉工具链；loongarch64 还需要以本版 amd64 deb 为模板重新打包。
- Windows 可使用 `npm run tauri build -- --bundles msi`（需 WiX），或在 Linux 上用 `cargo-xwin` 交叉编译 exe 后用 `wixl` 生成 MSI。
- 发布用的交叉构建脚本、签名与工具链不随仓库提供。

## 目录结构

```text
src/                   Svelte 5 前端（组件、编辑器、主题、导出）
src-tauri/             Rust + Tauri 后端
  src/box_store.rs     花匣 .hxl 打包/解包与保存链路
  src/note_doc.rs      笔记正文与快照的分段格式
  src/paths.rs         用户数据目录与旧数据迁移
  src/settings.rs      应用设置
  src/commands.rs      Tauri 命令
  licenses/            协议原文
src/assets/fonts/      PDF 导出用中文字体
```

## 许可证

本项目以木兰宽松许可证第 2 版授权，完整文本见 [LICENSE](LICENSE)。第三方组件与字体遵循各自许可证。
