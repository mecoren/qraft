# 第二十二轮验收记录（双壳偏好互通与细节收口）

> 基线：`main` @ `21c97b1` + 本轮工作区改动 · 日期：2026-12-13
> 计划：`40-round22-completion-plan.md`
> 环境：Windows 11 x64；Rust stable 1.100；Node 24；pnpm 9

## 1. 本轮交付

### 1.1 跨壳偏好（Tauri → GPUI）

- Tauri：新增 `apps/desktop-tauri/src/lib/shell-prefs-sync.ts`，在 config 加载后把
  `localStorage` 的收藏 / 最近使用 / 侧栏折叠 / 展开分类 / 智能检测 / 调色板 /
  明暗 / 界面字体 / 等宽字体 / 字号档位 / 字重写入共享 `config.json` 的
  `tool_prefs.shell_ui`。已有快照时跳过，避免覆盖 GPUI 侧更新。
- GPUI：`state/prefs.rs` 新增 `ShellPrefsSnapshot` 与 `Prefs::from_snapshot`；
  首次启动没有 `prefs.json` 时从 `config.json` 导入一次，之后以 `prefs.json` 为准。
  空字段回退默认值，损坏文件不阻塞启动。

### 1.2 工具编辑器字号与缩进参考线

- `ui/tools/config.rs` 新增全局字号 `EDITOR_FONT_SIZE`（8–48 夹取）与
  `config::editor(state, readonly)`；22 处工具编辑框统一接入，覆盖 Base64 /
  JSON / YAML / TOML / XML / SQL / JWT / Regex / XSD / Password / PDF。
- 设置页 `editor.display.fontSize` 变更即时同步；启动与配置热更新同样刷新。
- `EditorState::set_indent_guides` 接入「缩进参考线」开关：开关从「暂未生效」
  变为可用；括号着色 / 吸顶滚动 / Minimap 仍禁用并标注「暂未生效」。
- 主窗关闭前经 `close_flush_hook` 同步落盘文本编辑器工作区，收口最多 2.1s 的
  防抖窗口。

### 1.3 Markdown 文件菜单与导出

- 标题栏对 `markdown_editor` 显示「文件」菜单：新建 / 打开 / 保存 / 另存为 /
  导出 HTML / 关闭，快捷键取自配置（`new_file` / `open_file` / `save_file` /
  `save_all` / `close_editor`）。
- 未保存文档点「关闭」不丢内容，状态栏提示先保存。
- `logic/markdown::to_html_document` 纯 Rust 导出独立 HTML（转义文本、内联
  样式、GFM 表格 / 任务列表 / 代码块 / 引用），公式与 Mermaid 按源码输出；
  不引入 JS/WebView。

### 1.4 搜索、设置与命令面板

- 全局搜索命中设置字段时：按生成索引估算滚动偏移、打开对应分区、1.2s 卡片
  高亮，并在设置标题栏显示字段徽标；高亮结束同时清除锚点。
- 最大历史数 / JSON 缩进非法值时显示内联错误，不再静默丢弃。
- 命令面板键盘确认特殊页（设置 / 扩展 / 历史 / 关于）改走 `open_entry`，
  不再误建 Empty 工具视图；动作搜索补充英文关键词。
- Toast 类型收敛为 Info / Success / Error；更新弹窗仅在带签名且为 Windows
  NSIS 包时显示「立即安装」，其余包型回退「前往下载」。

## 2. 门禁结果（本机）

| 项 | 结果 |
| -- | ---- |
| `cargo check --locked`（qraft-gpui） | 通过，0 warning |
| `cargo fmt --check`（qraft-gpui） | 通过 |
| `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo test --locked`（qraft-gpui） | **543 passed / 0 failed**（上轮 538，新增 5） |
| `node scripts/check-gpui-tools.mjs` | 46 registered / 46 expected — OK |
| `node scripts/check-gpui-parity.mjs` | 6/6 通过 |
| `node scripts/gen-gpui-theme/i18n/catalog --check` | 全部一致（7 / 2312 / 48） |
| `node scripts/check-gpui-ledger.mjs` | 46/46 覆盖，ID 唯一 |
| `pnpm prettier --check "src/**/*.{ts,tsx,css}"` | 通过 |
| `pnpm lint` | 0 error（159 既有 warning） |
| `pnpm typecheck` | 通过 |
| `pnpm test`（全量） | 见 §2.1 |

### 2.1 全量前端测试

本机同时有其它项目的 rustc 构建与历史遗留的 `find /` 进程长期占满 12 核（CPU 100%），
全量并行跑出现纯超时失败，不是断言失败：

| 运行 | 环境 | 结果 |
| ---- | ---- | ---- |
| 第 1 次（全量并行） | 与 GPUI cargo 冷编译并行 | 3 failed / 2214 passed，全部 `SearchDialog` 20s 超时 |
| 第 2 次（全量并行） | 4 个遗留 `find / -name gpui-kit-*` 进程各耗 CPU 1–3 万秒 | 24 failed / 6 文件，全部 20s 超时；清理进程后重跑 |
| 第 3 次（全量并行） | 其它项目 rustc 构建持续占满 CPU | 5 failed / 2212 passed：`SearchDialog` 4 例 + `QrcodeTool` 1 例（`findByTestId` 1s 等待超时） |
| 第 4 次（全量并行） | 外部构建结束，CPU 空闲 | **190/190 文件、2217/2217 通过，157.65s** |
| 隔离验证 | 单文件运行 | `SearchDialog.test.tsx` **27/27 通过**；`QrcodeTool.test.tsx` **13/13 通过** |

失败均为宿主负载导致的等待超时；清理遗留进程并在负载下降窗口重跑后全量通过。


## 3. 真实进程冒烟与性能

| 项 | 结果 |
| -- | ---- |
| release 构建 | `cargo build --release --locked` 通过（42m51s；宿主满载 + `lto=thin` / `codegen-units=1`），`qraft-gpui.exe` 72MB |
| 46 工具冒烟 ×2 | `TOTAL 46 FAIL 0` / `TOTAL 46 FAIL 0`（release，20s 超时） |
| 首帧 | 359 / 391 / 394 ms（≤550ms） |
| 外部可见 | 417 / 389 / 330 ms |
| RSS | 77.3 / 78.3 / 78.5 MB（≤100MB） |
| 空闲 CPU | 7.03% / 0.31% / 0%（第 1 轮为构建后首次运行 Defender 扫描；后两轮 ≤1%） |
| 便携包 | `dist/gpui-portable-v0.3.8.zip` 24.8MB（exe + README + VERSION.txt） |
| 全量前端重跑 | 见 §3.1 |

### 3.1 全量前端重跑

外部构建结束、CPU 空闲后执行 `pnpm test`（Vitest 默认并发）：
**190/190 文件、2217/2217 用例通过，157.65s，EXIT 0**。

## 4. 新增测试

| 测试 | 断言 |
| ---- | ---- |
| `state::prefs::tests::snapshot_maps_tauri_prefs_and_falls_back_for_empty_fields` | Tauri 快照字段映射、最近使用截断、空字段回退 |
| `boot::updater::tests::package_kind_routes_only_nsis_to_auto_install` | 6 种后缀识别与仅 Windows+NSIS 自动安装 |
| `logic::markdown::tests::exports_html_document_with_escaped_text` | HTML 导出转义与标题 |
| `ui::tools::config::tests::editor_font_size_clamps_corrupt_config_values` | 字号 8–48 夹取 |
| `ui::shell::tests::palette_keyboard_routes_specials_to_pages` | 命令面板键盘确认特殊页不建工具 |
| `ui::shell::tests::search_hit_on_settings_highlights_section_then_fades`（扩展） | 锚点滚动、1.2s 后高亮与锚点同时清除 |

测试稳定性修正（同轮发现）：`SearchDialog.test.tsx` 正则用例的 `waitFor` 原先直接返回
首次查询值（`null` 也算完成），偶发拿到输入中途 `v` 的瞬时命中；改为在回调内断言
「持续为空」。修正后单文件连跑 3 次全绿（27/27 ×3）。

## 5. 未完成与风险

| 项 | 状态 |
| -- | ---- |
| macOS / Linux 运行验证 | 本机无真机；由 CI `gpui-linux` / `gpui-macos` 真编真测 |
| 跨壳偏好回写 | 单向导出；GPUI 侧修改不回写 Tauri localStorage（已写入 PORTABLE-README） |
| GPUI 独立安装包 / 签名 / 公证 | 未进入 release workflow；更新安装复用 Tauri `latest.json` + NSIS 验签 |
| PDF 渲染 / Office 版式 / Markdown WYSIWYG / LSP | 按 CAP 决策保留 |
| 工具文件格式门禁 | `tool_views!` 宏声明的模块不在 `cargo fmt` 遍历范围，CI fmt 覆盖不到；本轮只对改动段做直接 rustfmt 复核 |
