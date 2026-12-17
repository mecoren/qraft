# Rune 第四十一轮验收：最新上游快照续升、Office 多文档标签与文档交互对齐

> 2026-12-17 · `desktop-rune` 0.3.8 · 基线 `main` @ `70bc3b8`
> 快照：`anomalyco/rune` `dev` @ `bd58742468dd04ed8b70ebda00ab7fe9c0daefa5`（2026-12-17 06:12 +1100；接续第 40 轮 `03ac00b07`）
> 快照 `Cargo.lock` SHA-256：`50dd94de6ecb66ee4caedaed3fb3d7f4696aa7364a9938ffbddb36def6a3b2c8`
> 本包 `Cargo.lock` SHA-256：`26a6d02b55b8534d6218d15243ca77ce91c43524caab9d8561cbd195c7db2026`（4958 行）

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 技术栈版本 | **最新 dev 快照**：固定到 `bd587424`；补入上游新默认特性 `retained-paint` / `partial-damage` / `text-full`，继续保持 `default-features = false` 的按需裁剪与零 vendor 补丁 |
| 文档功能对齐 | **Office 多文档标签**落地（同路径复用刷新、每标签工作表/幻灯片/Word 编辑态与单元格编辑矩阵快照、关闭相邻切换、Ctrl+Tab / Ctrl+Shift+Tab 切换、中键或关闭按钮、标签自动滚入、右端固定打开按钮） |
| PDF 标签交互对齐 | 补齐 Ctrl+Tab / Ctrl+Shift+Tab 循环、Enter/Space 激活、中键关闭、激活标签自动滚入、标签图标/底部主色指示条、长标题截断提示；PDF 工具条改为可换行，1200 宽下不再裁掉「连续 / 缩放」控件 |
| 交互可访问性收尾 | 搜索「全部替换」与文本命中 Enter、设置页「清空历史 / 最近使用 / 导入偏好」改为可聚焦、可 Enter 激活、带 role/label 与 hover/press 反馈 |
| 列表性能隐患 | Office 工作表虚拟列表原先直接挂在 `.growth(..)` 容器下，Rune debug 警告滚动会整树重建；改为普通容器包裹后警告消失，滚动仅重挂可见行 |
| 测试与门禁 | `check.sh` ×2：**483 passed / 0 failed / 2 ignored**；fmt / clippy `-D warnings` 0；46 工具冒烟 ×2；parity `23/23`、GPUI parity `18/18`、three-shell 报告通过、`release --check` 通过、installer 契约 OK |
| 发布产物 | exe **73,432,576 B（70.03 MiB）**；便携 zip **29,340,193 B（27.98 MiB ≤28，sha256 `3fa7c8bc…`）**；NSIS Setup **21,770,066 B（20.76 MiB，≤24MB 门禁；旧 20MiB 软目标 +0.76MiB，sha256 `2BF31167…`）**；SBOM 511 组件；`verify-portable` 5/5；静默安装→安装版启动→卸载全清 |
| 性能 | 3 轮中位：external **107ms** / firstFrame **304.9ms** / RSS **90.04MB** / 空闲 CPU **0%** / 进程数 1；采样时系统负载 69%→77%（非空载定稿），三项门禁（550ms / 100MB / 1%）均满足 |

## 2. 快照升级

- `scripts/fetch-rune-snapshot.sh`：`RUNE_SNAPSHOT_COMMIT` 固定为 `bd58742468dd04ed8b70ebda00ab7fe9c0daefa5`（上游 `dev` 在 2026-12-17 的收口提交，包含 `retained-paint` / `partial-damage` 跨帧复用与局部重绘优化以及 200 余项布局/文本/渲染/编辑/无障碍修复）。
- `Cargo.toml`：
  - `rune` 特性补入 `retained-paint`、`partial-damage`、`text-full`（完整文本栈与上游默认的跨帧优化），保留 `a11y-tree` / `accessibility` / `desktop-shell` / `native-file-dialog` / `text-edit` / `json` / 图片格式 / `svg` / `svg-raster` 与平台特性；继续排除 `embedded-fonts`、媒体播放、PDF 预览、拼写检查与 `web-browser`。
  - `rune-kit` 维持 `default-features = false`，仅 `syntax` / `code-editor` / `markdown` / `mermaid` / `math`。
  - release 保持 `lto = "fat"` 以满足便携 zip 与安装器体积预算。
- `Cargo.lock` 4958 行（sha256 `26a6d02b…`）；`.refs/rune` 快照与 `fetch-rune-snapshot.sh --check` 输出 commit / lock 指纹一致。

## 3. 功能与交互落地

### 3.1 Office 多文档标签（对齐 Tauri `OfficeEditor` / GPUI 第 32 轮）

- `ToolState` 新增 `office_bytes` / `office_tabs` / `active_office_tab`；`tools/documents.rs` 新增 `OfficeTab` 快照（标题、路径、原始字节、扩展名、解析文档、当前工作表/幻灯片、`edit_sheets`、Word 编辑模式与编辑文本、状态/错误）。
- 打开：`load_document("office_editor", …)` 不再清空当前文档，成功后 `install_office_tab` 统一快照旧标签、按路径（大小写/分隔符等价）复用并刷新、或追加并激活；失败保留现有标签并展示错误横幅。
- 标签操作：`switch_office_tab`、`cycle_office_tab`、`close_office_tab`（活动标签关闭后激活相邻标签；最后一个关闭后回到空态）；`Ctrl+Tab` / `Ctrl+Shift+Tab` 在 `QraftApp::on_key` 与自定义快捷键路径均生效。
- 编辑与保存：Word 段落编辑改从 `office_bytes` 内存字节提取；保存 XLSX 后同步内存字节与文档；导出/复制/单元格编辑针对当前激活标签。
- UI：`ui/documents.rs::office_tabs_strip` 复刻 Tauri/GPUI 标签栏——30px 高、文档类别图标、132–208px 宽度、激活卡片底 + 3px 主色指示条、Hover 底色、关闭按钮、水平 `scroll_x` 与激活自动滚入、右端固定 30px 打开按钮；长标题截断并有 `help_when_truncated`。
- 性能：工作表虚拟列表由直接挂在 `.growth(..)` 栈下改为普通容器包裹（保留 `grow` 与 `GrowthSpec`），Rune debug 的 `DirectInGrowth` 警告清零，滚动不再触发整树重建。

### 3.2 PDF 标签与工具条交互对齐

- `pdf_tabs_strip` 与 Office 统一为文档标签栏规格（图标、激活主色条、宽度约束、水平滚动、`press_on_return`、中键关闭、`scroll_into_view`、长标题截断提示）。
- 新增 `cycle_pdf_tab`，`Ctrl+Tab` / `Ctrl+Shift+Tab` 在 PDF 工具激活时循环切换；新建/打开标签后自动滚入可视区。
- PDF 工具条动作区 `.flex_wrap()`，`toolbar()` 由固定 34px 高改为 `min_h(34)` + 可换行，1200×800 下「单页/连续」「75%–200%」缩放档全部可见（修复原右侧控件被裁切）。

### 3.3 交互可访问性余项

- 全局搜索：替换栏「全部替换」改 role/label/focusable/press_on_return/hover/press；文本命中行补 `press_on_return`。
- 设置：历史「清空历史」、最近使用工具行、跨壳「导入偏好」改可聚焦可 Enter 激活，带 role/label 与 hover/press 反馈。
- 字体/缩进宽度 `Select` 补 `.label(...)`（界面字体 / 代码字体 / 缩进宽度），消除新快照 debug a11y 检查的 `focusable combobox has no name` 警告。

## 4. 验证证据

```text
cd apps/desktop-rune
bash scripts/check.sh                              ×2  483 passed / 0 failed / 2 ignored；fmt/clippy 0
cargo test --locked -- every_tool_opens_and_renders ×2  1 passed / 0 failed（46 工具循环打开渲染）
node scripts/check-rune-parity.mjs --release              tools 46/46 · versions 0.3.8 · shortcuts 42/42 · todo 0 · release 23/23
node scripts/check-gpui-parity.mjs                        18/18
node scripts/three-shell-parity-report.mjs --check        通过（工具 46 / GPUI 46/46 / Rune 46/46）
bash scripts/fetch-rune-snapshot.sh --check               commit bd587424… / lock 50dd94de…
node scripts/check-rune-installer.mjs                     OK（40 扩展名 / ProgID Qraft.Rune）
node scripts/release.mjs --check                          静态接线通过
```

- 无头场景：`welcome`（565 布局节点 / 528 字形）、`settings`（主题 3 列）、`settings-tools`（Select a11y 警告清零）、`about`、`base64`、`editor`、`markdown-rich`（Mermaid + KaTeX）、`json-tree`、`search`、`palette`、`history`、`extensions`、`pdf`（换行工具条 + 新标签栏）、`office`（样例 xlsx 300 行 + 新 Office 标签栏）均渲染成功且无 debug 警告；960×640 复拍 welcome/settings/pdf 无裁切（PDF 工具条换行 3 行仍可操作）；截图仅留本机临时目录，不入库。
- 新增测试：`office_tabs_switch_preserves_state_and_reuses_same_path`、`office_tab_close_activates_neighbor_and_clears_last`、`office_tabs_strip_renders_in_headless_view`、`office_tab_close_and_switch_clicks_keep_active_index`、`office_ctrl_tab_cycles_document_tabs`、`pdf_cycle_tab_wraps_between_open_documents`（本轮 6 个；第 40 轮布局回归 2 个继续通过）。
- 发布产物：`cargo build --release --locked --no-default-features` 全量 39m10s（补 Select label 后增量 17m33s），exe 73,432,576 B（70.03 MiB）；`node scripts/package.mjs` → zip 29,340,193 B（27.98 MiB，sha256 `3fa7c8bc77cc4dc7c1997d49837fd76985514c218fdbc2fdc518532e3946326e`）；`package-installer.ps1 -Arch Amd64` → Setup 21,770,066 B（20.76 MiB，sha256 `2bf31167fa0e9e46fcf700a4f383518e7a8a8e2ec22b6ea00cb67771fe1067aa`）；`verify-portable` 5/5、SBOM 511 组件、`check-rune-installer` OK、`release --check` 通过。
- 真窗与安装冒烟：release 启动 `title='Qraft' responding=True`，单实例第二进程退出，`CloseMainWindow` 退出码 0；安装器 `/S` 静默安装后目录/exe（0.3.8）/uninstall.exe/`HKCU\Software\Classes\Qraft.Rune`/卸载项/Applications 项/开始菜单/`.pdf\OpenWithProgids` 全部存在，安装版启动标题 `Qraft` 响应并优雅退出 0；`uninstall.exe /S` 后目录、ProgID、卸载项、Applications 项、开始菜单快捷方式全部清除。
- 性能：`scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -JsonOut dist/three-shell-perf-rune-r41.json`；三轮 external `184/96/107ms`、firstFrame `304.9/291.2/306ms`、RSS `89.95/90.09/90.04MB`、空闲 CPU `0/0/0%`、进程数恒 1；中位 external 107ms / firstFrame 304.9ms / RSS 90.04MB。系统负载采样前 69% / 后 77%（非空载定稿），但三项门禁均满足；结果记入 `docs/performance-baseline.md`。

## 5. 边界

- 既有边界不变：Office 版式还原、Markdown WYSIWYG/完整 HTML、编辑器 LSP/Minimap/吸顶/缩进参考线、macOS/Linux 发布、Authenticode、NVDA/IME 真机。
- Office 多文档与 PDF 相同为会话内标签（不跨重启持久化）；编辑后的 DOCX/XLSX 仍走「另存为」新文件，不覆盖原文件。
- 上游 `dev` 持续高频更新；本包以固定 commit `bd587424` 入库，后续升级需重新跑全量门禁与发布冒烟。
