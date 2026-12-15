# 第二十九轮验收记录（Argus 交互收口与发版复验）

> 2026-12-15 · 基线 `main` @ `60d7c5e` · 计划：`54-round29-completion-plan.md`
> 口径沿用 `00-master-plan.md`：布局/信息架构以 Tauri 为基准，组件工艺、交互细节、动效与运行时性能以 Argus（GPUI Kit 0.12.0）为基准。
> 环境：Windows 11 x64 · Rust stable（2024 edition）· GPUI 壳独立 workspace。

## 1. 本轮交付

### 1.1 交接批次入库：窗口淡入回退与死代码清理

- 窗口显示淡入完成运行时采样（44ms alpha 65 → 135ms 233，180ms 后移除 `WS_EX_LAYERED`），A/B 显示 layered 路径首帧中位 **1805ms**、无淡入 **462ms**；超出 550ms 预算，按性能优先移除 `platform::begin_show_fade`、启动调用与单测，证据 `evidence/r28-fade-probe.md`。
- 删除无调用方的 `office_export::word_to_docx`（Word 写回仍走 `logic::office_edit`）与 `pdf_edit::page_sizes`/`page_box`/`inherited`，Office/PDF 写路径保留。
- Office 工作表数据行高度修复：横向滚动包装层给内部确定高度，`uniform_list` 不再塌为 0；滚动条主题从 `apply_theme` 拆为 `scrollbar_theme()`。
- 文档同步：`52-round28-completion-plan.md`、`42-parity-report.md`、`PORTABLE-README.md`、`05-release-process.md`、对齐报告脚本与账本。

### 1.2 侧栏键盘导航（Argus 列表语义）

- `QraftShell` 渲染期登记侧栏可见行顺序（展开/收藏/分类/搜索/折叠 rail），新增 `navigate_sidebar`：
  - Up/Down 在可见行间移动焦点，首尾钳制不循环；
  - Home/End 到首尾行；
  - PageUp/PageDown 按滚动视口高度换算步长（行高 32px + 2px 间距，留一行重叠）；
  - 行在侧栏滚动容器内时调用 `ScrollHandle::scroll_to_item` 保证可见。
- 所有行类型接入：`nav_row` / `tool_row` / `category_header` / `footer_row` / `rail_icon` / 折叠 rail 分类；Tab / Enter / Space 原语义不变，带修饰键的方向键放行给后续批量选择。
- 搜索框 Down 离开输入框进入列表首行（Argus `dialogs.rs` / `backend.rs` 同语义）；过滤为空时保持焦点在输入框。
- 测试：`sidebar_arrow_keys_move_focus_and_clamp`（Down/End/钳制/Home/PageDown/PageUp）、`sidebar_search_down_enters_list`。

### 1.3 菜单快捷键提示与 Tooltip 抑制

- 标签右键菜单「保存」显示真实绑定 `Ctrl+S`（Tauri `TabContextMenu` 同款，其余无真实快捷键的项不显示伪提示）；`editor-menu-shortcut-hint` 带可访问名，便于无头断言。
- 对齐 Argus `frontend/menus.rs::in_the_way`：右键菜单 / 下拉菜单打开期间把全局 Tooltip 显示延迟临时拉长（3600s），菜单关闭后恢复 500ms；右键菜单按深度计数，嵌套菜单全部关闭才恢复。
- 生命周期：右键菜单以 `DismissEvent` 为准（Esc / 点击外部），`on_release` 兜底（实体被替换 / 窗口关闭），一次性标记去重；下拉菜单用 `DropdownMenuPopover::on_open_change`。
- 覆盖 7 处右键菜单（侧栏 2、JSON 1、文本比较 1、文本编辑器 3）与 8 处下拉菜单（标题栏 3、配置 1、JSON 3、编辑器 1）。
- 测试：`menus_suppress_tooltips_until_all_close`（下拉开合、右键深度）、`editor_tab_menu_shows_save_shortcut_hint`（真实右键打开菜单 → 提示为 `Ctrl+S` + 延迟拉长 → 点击外部关闭 → 延迟恢复）。

### 1.4 对齐度校验扩项

- `check-gpui-parity.mjs` 新增第 14 项「侧栏键盘与菜单提示契约」，固定方向键导航、搜索框 Down、菜单快捷键提示与菜单期间 Tooltip 抑制的源码/测试标记；parity 升为 **14/14**。
- `42-parity-report.md`、`00-master-plan.md`、`54` 计划同步 14/14 口径。

## 2. 质量门禁

| 项 | 结果 |
| -- | ---- |
| `cargo fmt --all -- --check`（GPUI） | 退出码 0 |
| `cargo clippy --all-targets -- -D warnings`（GPUI） | 退出码 0 |
| `cargo test --locked`（GPUI） | **596 passed / 0 failed** |
| 根 workspace `cargo fmt --all --check` / `cargo test --workspace --locked` | fmt 0；**458 passed / 0 failed / 1 ignored** |
| `node scripts/check-gpui-parity.mjs --release` | **14/14** |
| `check-gpui-tools.mjs` / `check-gpui-ledger.mjs --strict` | 46/46；台账 strict 通过 |
| `gen-gpui-{theme,i18n,catalog,about}.mjs --check` | 全部一致（7 palettes / 2339 keys / 48 entries / 20 versions） |
| `check-gpui-installer.mjs` / `verify-release-tag.mjs v0.3.8 --skip-git` | 40 扩展名一致、安装/卸载对称；tag 契约通过 |
| `pnpm prettier --check` / `pnpm lint` / `pnpm typecheck` | 全部符合 / 0 error（159 baseline warnings）/ 0 error |
| `pnpm test`（前端全量） | **191/191 文件、2222/2222 用例通过**（201.62s） |

## 3. 发版复验

### 3.1 Release 二进制与物料

| 项 | 实测 | 预算 |
| -- | ---- | ---- |
| exe | **82.51MB**（82,506,752 B） | ≤90MB |
| 便携 zip | **29.06MB**（`dist/gpui-portable-v0.3.8.zip`） | ≤32MB |
| Windows 安装器 | **20.83MB**（`dist/gpui-installer-r29/…Setup.exe`） | ≤24MB |
| 便携包内容 | exe + README + VERSION 三个文件平铺，zip 内 exe 与 release 二进制同为 82,506,752 B | exe + README + VERSION |
| 校验和 | `check-gpui-release-assets.mjs` 正向通过；翻转字节后退出 1 | 哈希重算 + 负向可复现 |

- 便携包 SHA-256：`e76a5c55395e249dcfa3eb69b8bd032ef1efab9ea4a4010eb9c2ca6ef8d3a0f6`
- 安装器 SHA-256：`be4c5b471bddc7a3b894bc93e32a1a191d34ea61b249799244e6786ed9f8c87c`
- 解压产物冒烟：解压便携包后以 `QRAFT_GPUI_TOOL=base64_codec` 启动，主窗口出现（2712×1928 高 DPI 截图 `evidence/r29-portable-base64.png`），Base64 输入/输出正常。

### 3.2 46 工具 release 冒烟

```text
TOTAL 46 FAIL 0
TOTAL 46 FAIL 0
```

两轮均基于第二十九轮最终 release 二进制（82,506,752 B），失败数 0。

### 3.3 性能（release，三轮，机器空载）

| 轮次 | 外部可见 | 首帧 | RSS | 空闲 CPU |
| ---- | -------- | ---- | --- | -------- |
| 1 | 435ms | 286ms | 64.6MB | 0% |
| 2 | 265ms | 245ms | 64.5MB | 0.16% |
| 3 | 268ms | 246ms | 64.5MB | 0.16% |
| 中位 | **268ms** | **246ms** | **64.5MB** | **0.16%** |

预算门禁六项全部通过：exe 82.51 / zip 29.06 / installer 20.83MB、首帧 246ms（≤550ms）、RSS 64.5MB（≤100MB）、空闲 CPU 0.16%（≤1%）；首帧同时低于 250ms 目标值。

## 4. 未覆盖 / 已知边界

- PDF 表单/批注编辑、页面坐标叠加未做；PDF 仍单文档。
- Office 版式渲染与 xlsx 单元格编辑未做；导出的是解析模型，不保留原文件样式。
- 菜单快捷键提示只显示真实绑定（保存 `Ctrl+S`）；其余菜单项与 Tauri 一样不显示伪快捷键。
- macOS/Linux 仍只有 CI 真编与 `cargo test`；Windows 安装器未签名，代码签名/公证未进入。
- CI Windows runner 无交互桌面，46 工具 GUI 冒烟只留本地 release 门禁；CI 以无头用例 `restored_catalog_tools_open_and_render` 承担覆盖。
- `gpui-kit` 保持 0.12.0：Argus 钉同版 + vendor `gpui-pre 0.3.15` 补丁；1.0.0 切换到官方 GPUI 0.3.0，会脱离 1:1 工艺基线。

## 5. 结论

1. **交互平价**：侧栏方向键（Up/Down/Home/End/PageUp/PageDown + 搜索框 Down + 滚动定位）、标签菜单 `Ctrl+S` 提示、菜单期间 Tooltip 抑制全部落地；新增 4 个无头用例与 1 条 parity 契约（14/14）。
2. **发版链路**：release 82.51MB、便携 zip 29.06MB、安装器 20.83MB，六项预算门禁全绿；46 工具冒烟两轮 FAIL 0；解压产物可启动；发布物料校验和正/负向可复现。
3. **性能**：首帧中位 246ms、RSS 64.5MB、空闲 CPU 0.16%，不劣于第二十八轮（462.5ms / 64.45MB / 0%），首帧同时低于 250ms 目标。
4. **文档一致性**：`53` 的预算/性能/物料占位已回填；`42`、`00`、`54` 与 parity 14/14 同步；台账登记本轮。
5. **边界如实登记**：PDF 表单/批注、Office 版式与单元格编辑、Markdown WYSIWYG、签名/公证、macOS/Linux 真机不在本轮范围。
