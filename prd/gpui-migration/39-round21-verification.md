# 第二十一轮验收记录（跨平台真编 + 编辑器对齐 Zed）

> 基线：`main` @ `54eb5c8` · 日期：2026-12-12
> 计划：`38-round21-completion-plan.md`
> 环境：Windows 11 x64；Rust stable 1.90+（本机 `rustc 1.100` 工具链）

## 1. 本轮交付

### 1.1 编辑器：Zed 命令层（CAP-01d 收口）

`gpui-base 0.12` 已内置多选区内核（Alt+点击、Ctrl+Alt+↑/↓、多选区输入/删除/剪贴板/撤销），
缺的是命令层。本轮补齐：

| 能力 | 键位（Windows/Linux） | 键位（macOS） | 实现 |
| ---- | --------------------- | ------------- | ---- |
| 选中下一次出现 | `Ctrl+D` | `Cmd+D` | 无选区先选词；有选区从活动选区之后找下一处，到文末绕回 |
| 选中全部出现 | `Ctrl+Shift+L` | `Cmd+Shift+L` | 全部匹配（上限 10_000）一次变成多光标 |
| 删除当前行 | `Ctrl+Shift+K` | `Cmd+Shift+K` | 整行区间（含换行）替换为空，保留撤销栈 |
| 复制当前行 | `Ctrl+Shift+D` | `Cmd+Shift+D` | 整行区间替换为双份，光标落入副本 |
| 上移 / 下移行 | `Alt+↑/↓` | `Ctrl+Cmd+↑/↓` | 与相邻行交换；末行无换行时按行内容交换，不粘连 |
| 切换行注释 | `Ctrl+/` | `Cmd+/` | 按语言 token（`//`/`#`/`--`/`;`/`'`/`REM`）；无行注释语法的语言 no-op |

实现位置：

- 纯逻辑：`apps/desktop-gpui/src/ui/tools/text_editor/model.rs`
  （`word_range_at` / `next_occurrence` / `occurrence_ranges` / `line_block_range` /
  `move_line_block` / `toggle_line_comments` / `line_comment_token`）。
- 视图：`ui/tools/text_editor/mod.rs` 的六个方法，全部经
  `EditorState::{set_selected_range, add_selection, replace}`，不重建编辑器/不清空撤销栈。
- action 与键位：`state/actions.rs`（7 个 action，平台化键位，`apply_config` 重绑定后仍注册）。
- 事件分发：`ui/tools/text_editor/render.rs` 在编辑器根节点挂 `.on_action`。

边界：行命令作用于活动选区所在行块；多光标输入/删除/剪贴板/撤销由 gpui-base 处理。
折叠 / Minimap / LSP 仍按 CAP-01g 登记（LSP 需要客户端与语言服务器进程，未在本轮扩面）。

### 1.2 跨平台：macOS/Linux 从 stub 到完整壳

| 项 | 变更 |
| -- | ---- |
| 依赖 | `apps/desktop-gpui/Cargo.toml`：GPUI 与业务依赖移到 `[dependencies]`（三平台共用）；`windows`/`windows-sys`/`raw-window-handle` 留在 Windows target；非 Windows 新增 `fs2 = "0.4"` |
| 入口 | `main.rs` 删除全部 `#[cfg(windows)]` 模块门控与非 Windows stub `main` |
| 单实例 | `boot/single_instance.rs` 拆两实现：Windows 命名 mutex 原样；macOS/Linux 配置目录排他文件锁（进程退出自动释放） |
| 外部链接 | `boot/link.rs`：macOS `open`、Linux `xdg-open` |
| 资源管理器定位 | `text_editor::reveal_path`：macOS `open -R`、Linux `xdg-open <父目录>` |
| 窗口背景 | 非 Windows 回退 `Opaque`（不向不支持 Mica 的平台层传 `MicaBackdrop`） |
| 系统字体 | 非 Windows 生产路径改用 gpui `TextSystem::all_font_names()`（CoreText/fontconfig），不再依赖 DirectWrite |
| 视频解码 | `video_to_gif` 的平台解码抽成 `decode_video_frames`：非 Windows 返回明确错误，GIF 编码管线保留（CAP-07 边界不变） |
| CI | `gpui-linux-stub` → `gpui-linux`（安装 xkbcommon/wayland/xcb/fontconfig/freetype/alsa 等系统库，跑 fmt/clippy/test）；新增 `gpui-macos` job |
| 测试卫生 | 截图复核时发现：并行用例末尾 `remove_var` 与编辑器 700ms 保存节拍竞争，会把测试标签写进真实 `%APPDATA%` 工作区。`workspace_path()` 在 `cfg(test)` 下改为只落临时目录，测试构建永不回退用户数据目录；本机被污染的 `editor-workspace.json` 已改名备份为 `editor-workspace.test-polluted-20261212.json.bak`（内容全部为测试标签） |

### 1.3 Markdown 渲染（纯 Rust，不引入 WebView）

| 项 | 变更 |
| -- | ---- |
| 依赖 | `ratex-gpui 0.4`（render-only，MIT，KaTeX 移植）+ `mermaid-svg 0.8`（MIT，23 类 Mermaid→SVG，仅依赖 thiserror） |
| 解析 | `ENABLE_MATH`；`$$…$$` → `Block::Math { latex }`，行内 `$…$` 仍按源码 |
| 行间公式 | `ratex_gpui::render::render_latex` → `RenderImage`；按（公式/字号/DPI/前景色）缓存 256 条；失败回退源码块 |
| Mermaid | `mermaid_svg::render_with` → SVG → gpui `SvgRenderer::render_single_frame` → `RenderImage`；按（源码/明暗/DPI）缓存；暗色调色板用 Mermaid dark theme；失败回退源码块 |
| 大图 | 按最大 640×520 等比缩放，避免撑满预览；`ObjectFit::Contain` |
| 文案 | `capability_hint` 改为「行间公式与 Mermaid 图表由原生引擎渲染，内联 HTML 按源码显示」 |
| 仍未支持 | 行内公式、内联 HTML、TipTap 式 WYSIWYG |

## 2. 门禁结果（本机可执行部分）

| 项 | 结果 |
| -- | ---- |
| `cargo fmt --check` | 通过 |
| `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo test --locked` | **538 passed / 0 failed**（较上轮 528 新增 10 个：模型 5 + action 解析 1 + shell 多光标 1 + Markdown 3） |
| `node scripts/check-gpui-tools.mjs` | 46 registered / 46 expected — OK |
| `node scripts/gen-gpui-theme.mjs --check` | 7 palettes，生成物一致 |
| `node scripts/gen-gpui-i18n.mjs --check` | 2311 keys，生成物一致 |
| `node scripts/gen-gpui-catalog.mjs --check` | 48 entries，生成物一致 |
| 46 工具真实进程冒烟（debug，6s） | 见 §3 |
| `cargo check --target x86_64-unknown-linux-gnu`（本机） | **无法完成**：C 依赖构建脚本找不到 `x86_64-linux-gnu-gcc`（Windows 主机无 Linux 交叉工具链），非代码错误 |

## 3. 真实进程冒烟

`powershell scripts/gpui-smoke.ps1 -Exe target/debug/qraft-gpui.exe -TimeoutSeconds 20`：

- 首次以 `-TimeoutSeconds 6` 运行：37 PASS / 9 FAIL，9 个 FAIL 全部是 `exited=False`
  （窗口未在 6s 内出现，进程仍存活）。debug 构建冷启动比 release 慢，属超时而非崩溃。
- 9 个失败项以 20s 超时逐一重跑：9/9 PASS。
- 随后全量 46 工具以 20s 超时重跑：**TOTAL 46 FAIL 0**。
- Markdown 渲染依赖（`ratex-gpui` / `mermaid-svg`）合入后再次全量重跑：**TOTAL 46 FAIL 0**。

结论：debug 构建 46 个工具的窗口创建路径全部可用；`text_editor` 在多光标改动后、`markdown_editor` 在新增原生渲染后仍能正常启动。

## 4. 新增测试

| 测试 | 断言 |
| ---- | ---- |
| `model::tests::word_range_*` | 光标在词中/词尾/空格/中文/空串时的选词区间 |
| `model::tests::occurrence_helpers_skip_active_and_wrap` | 跳过活动选区、文末绕回、上限 |
| `model::tests::line_block_range_covers_whole_lines` | 选区结束在下一行行首、末尾空行 |
| `model::tests::move_line_block_swaps_adjacent_lines` | 中间行上/下移、首末行边界、末行无换行 |
| `model::tests::toggle_line_comments_adds_and_removes_prefix` | 加/去注释、缩进保留、无 token no-op |
| `actions::tests::editor_command_bindings_parse_on_this_platform` | 当前平台 7 个键位可解析（macOS CI 跑 Cmd 变体） |
| `shell::tests::editor_multi_cursor_select_next_and_select_all` | `Ctrl/Cmd+D`×2 后输入落到两处；全部出现落到三处；删行/下移/注释经 action 生效 |
| `logic::markdown::tests::parses_display_math_and_keeps_inline_math_as_source` | `$$…$$` 解析为 `Block::Math`，行内 `$…$` 保留在段落文本 |
| `markdown_editor::tests::display_math_rasterizes_and_invalid_latex_falls_back` | 合法 LaTeX 栅格化出非零尺寸；非法 LaTeX 返回 `None` 走源码回退 |
| `markdown_editor::tests::mermaid_flowchart_renders_to_raster_image` | Mermaid 流程图 → SVG → 非零尺寸 `RenderImage` |

## 5. 未完成与风险（如实登记）

| 项 | 状态 |
| -- | ---- |
| macOS/Linux 本地运行验证 | 未做（无真机/CI）。本机只能静态审查；CI 两个 job 是首个真实编译证据，可能暴露平台系统库或平台 API 差异 |
| 非 Windows IME 合成期按键拦截 | 仍是 no-op（返回 false）；依赖 gpui 平台层处理，需真机验证 |
| 文件关联注册 / 自动安装更新 | 非 Windows 仍返回「不支持」，随安装器/包批次补齐 |
| PDF 渲染/AcroForm、Office 版式/写回 | 用户确认砍掉，不做 |
| Markdown | 行间 KaTeX 与 Mermaid 已原生渲染；行内公式、内联 HTML、WYSIWYG 未做 |
| 编辑器 LSP | 未动（需要 LSP 客户端与语言服务器进程管理，CAP-01g） |
| 安装器/签名/公证/Linux 包 | 未动 |
| 截图 | `evidence/r21-text-editor.png`（编辑器）、`r21-markdown-math.png`（公式）、`r21-markdown-mermaid.png` / `r21-markdown-mermaid2.png`（Mermaid 缩放前后）、`r21-markdown-mermaid-dark.png`（暗色）；PNG 按惯例不入库 |
