# Rune 第三十八轮验收：Argus 交互工艺首批与包体预算达标

> 2026-12-16 · `desktop-rune` 0.3.8 · 基线 `main` @ `46177e2`
> 计划：`29-round37-plan.md`（C/D 阶段）· 快照 commit `82bf8554…` / lock `68077cb1…`

## 1. 结论

| 项 | 结果 |
| --- | --- |
| Argus 工艺首批（C2–C9/C11） | 通过：浮层模态焦点陷阱/Esc/焦点归还、动效时序、选择态、内建文案本地化、侧栏/历史键盘、危险菜单项、Tooltip/按压补全 |
| 包体预算（D1） | **达标**：exe 73,591,296 B（70.18 MiB）；便携 zip 28,306,870 B（**27.0 MiB ≤28**）；NSIS 安装器 20,923,763 B（**19.95 MiB ≤20**）；`verify-portable` 通过 |
| 安装/启动冒烟 | 通过：静默安装→目录/ProgID/卸载项/开始菜单/Applications 全建；安装目录 exe GUI 启动 `window=Qraft`、`responding=True`、`CloseMainWindow` 优雅退出 0；卸载后全部清除 |
| 测试 | `check.sh` ×2：**471 passed / 0 failed / 2 ignored**（+6 新用例）；46 工具冒烟 ×2 通过 |
| 对齐度 | `check-rune-parity --release` 23/23；`check-gpui-parity` 16/16；`check-rune-installer` OK；`release.mjs --check` OK；`three-shell-parity-report --check` OK |
| 性能（D2） | 仍未空载定稿：受污染采样 firstFrame 中位 479.5ms、RSS 中位 85.74MB、空闲 CPU 第三轮 0.16%（前两轮 4–5% 为环境负载）；`docs/performance-baseline.md` 不据此改写 |

## 2. Argus 交互工艺（`f2cb937`）

对照 `argus-craft-audit` 的 10 项差距逐项落地（C10/C12 留待后续）：

### C2 浮层模态语义

- 四个浮层（设置/关于/命令面板/全局搜索）与四个手写模态（更新、标签关闭确认、Markdown
  关闭确认、文件树输入/删除确认）根元素统一加：
  - `.modal(false, dismiss)`：焦点陷阱、背景 inert、Esc 关闭、关闭时焦点归还触发控件；
  - `.role("dialog")` + `.label(双语标题)`：可访问性对话框语义；
  - 触发路径为 pointer 的浮层用 `.modal` 自动聚焦 `autofocus`/首个控件；关闭按钮补 `.autofocus()`。
- 覆盖文件：`ui/settings.rs`、`ui/about.rs`、`ui/palette.rs`、`ui/search.rs`、`ui/editor_close.rs`、
  `ui/tree_dialog.rs`、`ui/update_modal.rs`。
- 测试：
  - `settings_overlay_is_modal_traps_focus_and_escape_closes`：真实点击侧栏「设置」→
    `overlay==Settings`、焦点 `settings-close`；连续 24 次 Tab 焦点始终留在模态内（不落背景侧栏）；
    Esc 关闭。
  - `update_modal_is_modal_and_restores_focus_on_escape`：先聚焦 `nav-settings` → 打开更新模态
    聚焦 `update-close` → Esc 关闭且焦点归还 `nav-settings`。
  - `palette_shortcut_opens_modal_focuses_input_and_escape_closes`：`Ctrl+P` 打开面板、焦点 `input`、
    输入框聚焦下 Esc 由模态关闭。

### C3 动效时序

- 浮层/模态面板：`Transition::scale(0.96).combined(Transition::opacity())`；
  `transition_motion(0.25s cubic(0,0,0,1), 0.167s cubic(0,0,0,1))`（Argus WinUI settle，
  0.96→1 与退场回缩）；`transition_opacity_motion(0.083s linear, 0.1s linear)`（Argus 83ms 淡入 / 100ms 淡出）。
- 遮罩：`Transition::opacity()` + `transition_motion(0.167s linear, 0.167s linear)`（Argus 遮罩线性 167ms）。
- 三个手写模态（`editor_close`、`tree_dialog`、`update_modal`）补齐 scrim/面板 presence 转场。
- 涉及：`ui/settings.rs`、`ui/about.rs`、`ui/palette.rs`、`ui/search.rs`、`ui/editor_close.rs`、
  `ui/tree_dialog.rs`、`ui/update_modal.rs`。

### C4/C6 动作控件与提示补全

- 关于页四个裸 `on_press` 行（文件关联、检查更新、下载并安装、前往下载）改为
  `role("button")` + `label` + `focusable(true)` + `press_on_return()` + hover/press。
- 关闭按钮补 `.press()` 与 `.help()`：设置/关于/更新模态关闭、编辑器关闭与树对话框的 X（`press_on_return` + help）；
  搜索关闭补 `press_on_return()` + help。
- 收藏/取消收藏按钮补 `.press()` 与 `.help()`；侧栏折叠态展开按钮补 `.help()`；
  编辑器标签关闭按钮：硬编码 `"close"` → 双语 label + `focusable` + `press_on_return` + help。
- 模态动作按钮（更新模态 `modal_action`、标签/Markdown 关闭确认三按钮）补 hover/press。

### C5 悬停节拍

- `view()` 根经 `rune_kit::root(base.hover_motion_within(167ms EASE_OUT, 100ms EASE_OUT), overlays)`：
  所有未自带 `hover_motion` 的 hover 站点与 rune-kit 控件继承 Argus 节拍（进入 167ms 减速、离开 100ms 减速）；
  元素显式 `hover_motion`（如欢迎卡片、`interactive_row`）仍优先。

### C7 Rune 内建文案本地化

- `i18n::install_rune_labels(lang)`：`rune::labels::set_locale(lang.code())` + `rune::set_labels(...)`，
  中文映射 Cut/Copy/Paste/SelectAll/Undo/Redo、标题栏 Minimize/Maximize/Restore/Close、拼写检查、
  Markdown 链接/图片/嵌套行、搜索/清除/标签关闭/加载、匹配计数等；英文返回 `None` 用 Rune 默认。
- 启动（`app::run`）与切换语言（`QraftApp::set_lang`）各调用一次。
- 测试：`rune_labels_follow_interface_language`（zh 剪切/关闭/第 2 个共 5 个；en Cut/Close）。

### C8 选择态统一

- `search::hit_row` 选中行由 10% 主色 tint 改为实色 `theme.accent` + `accent_foreground`（标题、描述、
  图标、高亮 span、右侧 hint 徽标同步换色/换底）；`text_hit_row` 选中正文改用 `accent_foreground`，
  与 GPUI/Argus 实色选行一致；命令面板与全局搜索共用。

### C9 键盘语义

- 侧栏搜索：`on_key` — Esc 清空查询；↓ 聚焦首个模糊命中（空查询到「所有工具」）；命中计算抽成
  `sidebar_hits(app)` 渲染与键盘共用。测试：`sidebar_search_escape_clears_and_down_focuses_first_hit`。
- 历史页：`ui/history.rs` 根元素 `.on_key(handle_key)` 处理 ↑/↓/Home/End/PageUp/PageDown，
  更新 `history_selected` 并把焦点交给选中行；Enter 由聚焦行的 `press_on_return` 激活；
  `QraftApp::open_history_page(tx)` 打开页面并 `focus_when_shown` 选中行；Ctrl+H、命令面板、
  全局搜索命中（`run_hit_tx`）统一走它。测试：`history_list_supports_home_end_page_keys`。
- 模态 `Esc` 由 `.modal` 接管，侧栏/搜索等焦点路径保持原样。

### C11 危险菜单项

- `.danger(true)`：文件树「删除」、标签右键「关闭 / 关闭其他 / 全部关闭」、编辑器「全部标签」菜单
  「关闭当前标签」。

## 3. 包体收口（D1，`46177e2`）

### 3.1 读数（2026-12-16 构建）

| 资产 | 第 36 轮 | 第 37 轮 | 第 38 轮 | 较第 37 轮 | 预算 |
| --- | ---: | ---: | ---: | ---: | ---: |
| release exe | 79,675,904 B | 78,543,360 B | **73,591,296 B（70.18 MiB）** | −4.72 MiB | 间接 |
| 便携 zip | 31,665,942 B | 30,017,760 B | **28,306,870 B（27.0 MiB）** | −1.63 MiB | ≤28 MB ✅ |
| NSIS 安装器 | 23,090,402 B | 22,020,405 B | **20,923,763 B（19.95 MiB）** | −1.05 MiB | ≤20 MB ✅ |

- zip SHA-256：`8226758344410f0cc418b75a33eda1f2ca3b91ac299a08a3fd5c5ca5e906700a`
- 安装器 SHA-256：`78faded2db96fb521fa93d12d1b68dd9525ee6fe6c3b047ca537e74ecfc33eb9`
- SBOM：734 组件；`verify-portable.mjs`：4/4 + SHA/FileVersion/VERSION/SBOM 全通过（verified: ok）。

### 3.2 措施

1. **发布构建排除 `tooling`**：`Cargo.toml` 新增 `[features] default=["tooling"]`，
   `tooling = ["rune/tooling"]`，rune 依赖特性移除 `"tooling"`。发布命令改为
   `cargo build --release --locked --no-default-features`（`scripts/release.mjs`、
   `.github/workflows/rune-compile.yml`、README、`04-release-process.md` 同步）。
   `cargo test`/`check.sh`/debug 构建仍带 tooling（debug 构建始终启用 rune headless 工具）。
   发布二进制不再解析 `--snap/--scene/--tree/--script`；无头验证走开发/测试构建。
2. 上一轮已落：裁 `embedded-fonts`（−1.13MB exe）、zip 7-Zip Deflate `-mx=9`、NSIS LZMA 字典 64MB。
3. 构建耗时 18m25s（同机仍有并发编译）；`--locked` 通过；release 构建无新增 warning（rune 上游 3 warning 不计）。

### 3.3 安装/启动冒烟（安装版 exe）

- 静默安装：`%LOCALAPPDATA%\Qraft Rune` 含 `qraft-rune.exe` + `uninstall.exe`；
  `HKCU\Software\Classes\Qraft.Rune`、`Uninstall\cn.wait.qraft.rune`、
  `Classes\Applications\qraft-rune.exe`、开始菜单快捷方式全部存在。
- 启动（`QRAFT_RUNE_DATA_DIR` 指向测试目录）：6 秒后 `MainWindowTitle=Qraft`、`responding=True`；
  `CloseMainWindow()` 成功，进程退出码 0。
- 静默卸载：目录、ProgID、卸载项、Applications、快捷方式全部清除。

## 4. 性能（D2 仍未定稿）

`scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10 -JsonOut dist/three-shell-perf-rune-r38.json`
（采样时同机 6 个构建进程、CPU 负载 ~49%，**不写入 performance-baseline**）：

| 轮 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct |
| --- | ---: | ---: | ---: | ---: |
| 1 | 2836 | 376.2 | 84.59 | 5.15 |
| 2 | 138 | 479.5 | 96.47 | 4.37 |
| 3 | 125 | 1251.7 | 85.74 | 0.16 |
| 中位 | 138 | 479.5 | 85.74 | 4.37 |

- 外部可见中位 138ms（第 37 轮 242ms）；首帧中位 479.5ms 受并发负载明显污染，不能作达标依据；
  RSS 第三轮 85.74MB 与历史 ~85MB 同档；空闲 CPU 前两轮偏高（同期构建负载），第三轮 0.16%。
- 需在空载窗口复跑（D2），再更新 `docs/performance-baseline.md` 与 P3-1 状态。

## 5. 门禁与提交

```text
bash apps/desktop-rune/scripts/check.sh                          ×2  fmt/clippy 0，471 passed / 2 ignored
cargo test every_tool_opens_and_renders                          ×2  1 passed / 0 failed
node scripts/check-rune-parity.mjs --release                     23/23
node scripts/check-gpui-parity.mjs                               16/16
node apps/desktop-rune/scripts/check-rune-installer.mjs          OK（40 扩展名）
node scripts/three-shell-parity-report.mjs --check               通过（46/46/46）
node apps/desktop-rune/scripts/release.mjs --check               静态接线通过
node apps/desktop-rune/scripts/verify-portable.mjs               verified: ok
cargo build --release --locked --no-default-features             Finished release [optimized] 18m25s
```

提交：

- `f2cb937` feat(rune): 对齐 Argus 交互工艺——模态焦点、动效时序、选择态与键盘语义
- `46177e2` perf(rune): 发布构建排除 headless tooling，包体首次进入 zip≤28MB/安装器≤20MB 预算
- 本验收文档 + 对标报告/交付状态/parity-report 刷新 + 账本（同批提交）

## 6. 仍保留 / 下一轮

- C10 Toast 生命周期（溢出/悬停离开退场 `leaving` 状态与动作按钮）、C12 拖拽 ghost/邻居动画、
  更新日志折叠动效与键盘展开、浮层可拖动/缩放。
- C4 余项：搜索替换/设置页导入与历史按钮/编辑器查找替换等裸行 Keyboard 化；C6 截断文本
  `help_when_truncated` 覆盖；C9 关于/设置左侧导航方向键。
- D2 空载性能复测并回填 `performance-baseline.md`。
- 既有边界：Office 版式、Markdown WYSIWYG、编辑器 LSP/Minimap/吸顶、PDF 多文档标签、
  macOS/Linux、Authenticode、NVDA/IME 真机。
