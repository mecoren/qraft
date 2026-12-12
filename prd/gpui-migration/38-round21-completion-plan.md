# 第二十一轮实施计划（跨平台真编 + 编辑器对齐 Zed）

> 基线：`main` @ `54eb5c8`（第二十轮收尾）。
> 背景：用户决策——**要跨平台，编辑器参考 Zed，剩余工作全部推进**。
> 口径：Windows 本机是唯一可运行验证环境；macOS/Linux 以 CI 真编为验收，
> 本机只做 `cargo check`/单测的静态审查。

## 0. 本轮范围

| 轨道 | 内容 | 完成判据 |
| ---- | ---- | -------- |
| A. 平台覆盖 | macOS/Linux 从「不链接 GPUI 的 stub」切到完整 GPUI 壳：依赖去 Windows 门控、`main.rs` 全模块编译、平台能力补非 Windows 实现 | Windows 本机 fmt/clippy/test 全绿；新增 `gpui-linux` / `gpui-macos` CI job 真编真测 |
| B. 编辑器 | 以 Zed 命令层补齐 gpui-base 已有但未暴露的多光标能力 | 无头测试证明多光标输入、选中下次/全部出现、行命令通过 action 分发生效 |
| C. Markdown 渲染 | 行间 KaTeX + Mermaid 走纯 Rust 引擎，不引入 WebView/JS | 真实窗口截图（亮/暗）+ 解析/栅格化单测 |
| D. 台账 | 更新 CAP-01d/CAP-05 与 master plan 的平台门控记录 | 文档与本轮代码一致 |

## 1. 阶段

### P1 编辑器 Zed 命令层

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P1-1 | 纯逻辑：光标处单词、下一次出现/全部出现（绕回、上限）、整行区间、行上移/下移、行注释切换（按语言 token） | `text_editor::model` 单测 |
| P1-2 | 7 个 action + 平台化键位（Windows/Linux Ctrl，macOS Cmd；移动行 macOS Ctrl+Cmd+↑↓）+ 输入框 context 覆盖 | `actions` 键位解析测试 |
| P1-3 | 视图方法接到 `EditorState::{set_selected_range, add_selection, replace}`，保留撤销栈 | shell 无头测试：`Ctrl/Cmd+D`×2 后输入落到两处；选中全部输入落到三处；删行/下移/注释 |
| P1-4 | 语言没有行注释 token 时 no-op（不伪造 block comment） | 纯逻辑测试 |

### P2 跨平台真编

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P2-1 | `Cargo.toml`：GPUI 与业务依赖移到 `[dependencies]`；`windows`/`windows-sys`/`raw-window-handle` 留 Windows target；非 Windows 加 `fs2` | Windows `cargo check --locked` |
| P2-2 | `main.rs` 去 `#[cfg(windows)]`，删除平台 stub 入口 | 同左 |
| P2-3 | 单实例：Windows 命名 mutex 不变；macOS/Linux 配置目录排他文件锁（崩溃自动释放），二次启动经 forward 队列转交参数 | 代码审查 + CI |
| P2-4 | 平台能力：`open`/`xdg-open` 打开外部链接、`open -R`/`xdg-open` 定位文件、非 Windows 窗口背景回退不透明、字体改用 gpui `TextSystem::all_font_names`、非 Windows 视频解码返回明确错误（GIF 编码管线保留） | 代码审查 + CI |
| P2-5 | CI：`gpui-linux-stub` → `gpui-linux`（安装 xkbcommon/wayland/xcb/fontconfig/freetype 等系统库）；新增 `gpui-macos` | workflow 语法 + 远程 CI |

### P3 Markdown 渲染（纯 Rust，不引入 WebView）

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P3-1 | 解析层启用 `ENABLE_MATH`，`$$…$$` 生成 `Block::Math`；行内 `$…$` 保持源码 | `parses_display_math_and_keeps_inline_math_as_source` |
| P3-2 | 行间公式用 `ratex-gpui`（render-only，MIT）栅格化，按（公式/字号/DPI/前景色）缓存 | `display_math_rasterizes_and_invalid_latex_falls_back` |
| P3-3 | ` ```mermaid ` 围栏用 `mermaid-svg`（MIT，23 类）→ SVG → gpui `SvgRenderer` 栅格化；按（源码/明暗/DPI）缓存；失败回退源码块 | `mermaid_flowchart_renders_to_raster_image` + 亮/暗截图 |
| P3-4 | 大图按最大 640×520 等比缩放，避免撑满预览；暗色主题用 Mermaid dark theme | 截图复核 |

### P4 文档与台账

CAP-01d 改为已实现；CAP-05 从「砍掉」修订为「行间公式 + Mermaid 原生渲染」；`00-master-plan.md` 平台门控段与执行进度追加日期注记；本文件 + `39-round21-verification.md`。

## 2. 明确不在本轮（用户确认砍掉 / 后续批次）

| 项 | 原因 | 下一步 |
| -- | ---- | ------ |
| PDF 页面渲染 / AcroForm | 用户确认不做 | — |
| Office 版式渲染与写回 | 用户确认不做 | — |
| Markdown WYSIWYG / 行内公式 / 内联 HTML | 原生富文本编辑与行内图文混排成本高；本轮已交付行间 KaTeX 与 Mermaid | 后续评估（CAP-04/05 剩余项） |
| 编辑器 LSP | gpui-base 只有 provider trait，没有 LSP 客户端；需要语言服务器进程、JSON-RPC、文档同步 | 单独批次（CAP-01g） |
| 安装器/签名/公证/Linux 包 | 需要证书、打包环境与发布流水线，不能在本机验证 | 分发批次 |
| 数百条行为细节 | 逐轮审计收口，本轮未扩面 | 继续按台账逐行回收 |

## 3. 风险

- macOS/Linux 代码在本机**只做了静态审查**：`cargo check --target x86_64-unknown-linux-gnu` 被 `x86_64-linux-gnu-gcc` 缺失拦在 C 构建脚本，无法本地完成；以新增的两个 CI job 为准。
- 非 Windows 的 IME 合成期按键拦截仍是 no-op（返回 false）；中文输入法在 gpui 平台上依赖平台层处理，需真机验证。
- 文件关联注册、自动安装更新在非 Windows 仍返回「不支持」，随安装器批次补齐。
