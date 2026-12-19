# Qraft GPUI 迁移 · GPUI Kit API 映射与坑

> 状态：执行阶段（`04-capability-decision-table.md` 已于 2026-12-04 经用户确认：43 工具口径）· 编写日期 2026-12-03 · 基线 commit `8395859`
> 配套：`00-master-plan.md`（里程碑与架构）、`01-ui-parity-inventory.md`（逐行台账）、`03-backend-service-map.md`（后端映射）。
> 本文件是**实现期查表**：写任何 GPUI 代码前先读对应节与「坑」，不要凭记忆写 API。

## 版本矩阵（已锁定）

| crate | 版本 | 说明 / 源码位置 |
| --- | --- | --- |
| `gpui-kit` | `=0.11.0` | Qraft 唯一直接依赖；`qraft-gpui/Cargo.toml` 以 `gpui = { package = "gpui-kit", version = "=0.11.0" }` 引入 |
| `gpui`（真身） | `gpui-pre 0.3.14` | `gpui-kit-0.11.0/Cargo.toml:275-277` 的传递依赖；窗口/事件/键位/元素 API 都在这里 |
| `gpui-base` | 0.11.0 | 表单控件基座、resizable、tree、plot、test_support |
| `gpui-component` | 0.11.0 | 组件库：title_bar/theme/table/virtual_list/list/tree/resizable/dock/dialog/menu/input(editor,textarea,…)/highlighter/diff/chart/notification/tooltip/popover/sidebar/kbd/scroll/window_border |
| `rfd` | 0.16/0.17（待 M0 定版） | 系统文件/文件夹对话框 |
| `arboard` | 3.6.1 | 剪贴板（GPUI 无系统剪贴板封装） |
| `notify` | 8 | 文件监视（编辑器外部变更） |
| `rust-i18n` | 4 | gpui-component 内置文案语言（`set_locale`） |
| `calamine` | 0.26.1 | Office 只读（xlsx） |

> 源码路径简写：`gpui-pre-0.3.14/…` 指 `~/.cargo/registry/src/index.crates.io-*/gpui-pre-0.3.14/…`；其余同理。所有引用均可用 `rg` 复现。

## 怎么用

1. **按视图查节**：实现标题栏/侧栏/对话框/菜单先读第一部分；实现表格/列表/编辑器/PDF 先读第二部分。
2. **每条 API 结论都带源码位置**；没有源码位置的结论一律按「待验证」处理，M0 批次先补验证再编码。
3. **「坑」按 现象 → 原因 → 规避 执行**，不是建议；踩中即返工。
4. 自研模块统一落 `apps/desktop-gpui/src/`（`editor/`、`ui/`、`shell/`、`views/`、`theme/`、`i18n/`、`state/`、`service/`）。
5. 本文件只写「GPUI Kit 怎么用」；Qraft 某个子项要做什么，以 `01-ui-parity-inventory.md` 的对应行为准。

## 一页结论（实现期最容易踩的 10 条）

1. **标题栏必须自绘**：Qraft 是 32px 高、窗控命中区 46×32；gpui-component title_bar 默认 34px/窗控 35px（`title_bar.rs`），不能直接用，只借 `WindowControlArea` 与拖拽语义。
2. **窗口必须经 `gpui::open_window`**（gpui-kit 导出，`lib.rs:181/207`），它内部套 `base::Root`；不要绕过它直接 `cx.open_window`。
3. **主题注入**：`Theme::change(mode, window, cx)` → `Theme::global_mut(cx)` → `semantic_tokens()` 逐字段赋色 → `apply_semantic_tokens(&tokens)`，再覆盖 `theme.colors.*` 私有角色；7 套 palette 只是同一 token 名的不同值。
4. **OKLCH 不必自研**：`gpui_component::theme::color::oklch(L,C,H) -> Hsla`（`theme/color.rs:149`）；`color-mix()` 与 alpha 在生成期处理。M0 抽样差异 >1/255 才回退自研 sRGB。
5. **组件库文案语言**是 rust-i18n，不是 Qraft 的 i18n：切换语言时必须同步 `component::set_locale("zh-CN")`，否则菜单/对话框按钮是英文。
6. **对话框栈由 Root 提供**：gpui-component 的 `Root` 已实现单窗口级 LIFO、Esc 只关顶层、关闭后焦点归还（`root.rs:392-508`，见 §5/§8）。Qraft 的「同时只开一个」是应用层策略，只需在打开前查 `has_active_dialog`，**不要另写一套栈**；builder 是 render 闭包，持久 `InputState` 必须在 open 前 `cx.new` 建好。
7. **表格/虚拟列表直接替代**：`table::Table` + 自实现 `TableDelegate`、`virtual_list/uniform_list`；万级列表按行高固定用 `uniform_list`，变高用自研窗口化。
8. **代码编辑器是最大缺口**：GPUI 没有 Monaco 等价物；自研 `editor/`（Rope 文本、tree-sitter/syntect 高亮、行号/选区/撤销、查找替换、大文件窗口化），M4/M6 分批交付。
9. **重资产按 04 决策砍掉/暂缓，不预留假实现**：PDF、Office 在 GPUI 壳不提供工具入口；Markdown 编辑器暂缓，Mermaid/KaTeX/HTML 预览随之暂缓。编辑器主缺口是 Monaco 等价物，自研 `editor/`，M4/M6 分批交付。
10. **无头测试是硬要求**：`TestSupportExt::test_support()` + `ElementSnapshot{ bounds, visible, focused, checked, label, value, role, … }` 断言几何/颜色/焦点；`VisualTestAppContext::capture_screenshot()` 出像素图；不要只靠人工截图。

## 计划阶段已核实的 API（2026-12-03，其余见各分册「待验证」）

| API | 结论 | 源码 |
| --- | --- | --- |
| 窗口打开 | `gpui::open_window<V: Render>(options, cx, build) -> Result<(AnyWindowHandle, Entity<V>)>` | `gpui-kit-0.11.0/src/lib.rs:181/207` |
| 应用启动 | `application().run(|cx| …)` + `init(cx)`（含 `gpui_component::init`） | `gpui-kit-0.11.0/src/lib.rs` |
| 标题栏选项 | `TitlebarOptions` / `WindowControlArea` | `gpui-pre-0.3.14/src/platform.rs:2691,2915`、`apps/desktop-tauri/src/window.rs:764` |
| OKLCH 换算 | `pub fn oklch(lightness: f32, chroma: f32, hue: f32) -> Hsla` | `gpui-component-0.11.0/src/theme/color.rs:149` |
| 键位 | `KeyBinding` 结构体（字段 `pub(crate)`）；`Keymap::new(Vec<KeyBinding>)` | `gpui-pre-0.3.14/src/keymap/binding.rs:10`、`apps/desktop-tauri/src/keymap.rs:51` |
| 输入写值 | `pub fn set_value(...)` | `gpui-base-0.11.0/src/input/base/state.rs:1312` |
| 分栏 | `impl ResizablePanelGroup` | `gpui-base-0.11.0/src/resizable/panel.rs:38` |
| 无头测试快照 | `ElementSnapshot` / `TestTextExt::test_text` / `snapshots(window)` | `gpui-base-0.11.0/src/test_support.rs`、`observe.rs` |
| 视觉测试 | `VisualTestAppContext::{open_offscreen_window, simulate_*, capture_screenshot}`（feature `test-support`） | `gpui-pre-0.3.14/src/app/visual_test_context.rs:385` |

## 待验证项的执行方式

- 第一部分附录 V1–V12（壳层）、第二部分附录 1–17（数据/内容）共 **29 条**；其中 V1/V3/V4/V6 已在计划阶段核实并标 ✅。
- M0 批次开头统一做 spike：每条用表里的 `rg`/`sed` 命令读源码或写 20 行探针，结论回填对应分册并标 ✅，未核实项不得进入视图实现。
- 任何与本文冲突的实测结果以源码为准，并同步修正 `00-master-plan.md` 的依赖/风险条目。

## 目录

- 1. 一页结论：GPUI 壳层必须抄对的 10 条
- 2. 应用 / 窗口模型
- 3. 32px 自绘标题栏
- 4. 主题 token 映射
- 5. 对话框栈
- 6. 菜单 / 右键菜单
- 7. 输入与 IME
- 8. 焦点 / 键盘 / 快捷键
- 9. 浮层族
- 10. 布局与尺寸
- 11. 多窗口 / popout / 窗口状态 / DPI
- 12. 无头 UI 测试
- 13. 坑清单（每条注明来源）
- 14. React → GPUI 组件映射总表（35 原语）
- 1. 一页结论
- 2. 表格
- 3. 虚拟列表
- 4. 树 / 侧栏 / 列表选择
- 5. 代码编辑器（最大缺口）
- 6. diff
- 7. Markdown / 富文本
- 8. 图片 / 图表 / 二维码
- 9. PDF / Office
- 10. 文本测量 / 字体 / 截断
- 11. 滚动 / Resizable / 分栏
- 12. 拖拽
- 13. 性能范式
- 14. 无头测试
- 15. 自研 / 降级清单


## 第一部分 壳层 API（窗口 / 标题栏 / 主题 / 对话框 / 菜单 / 输入 / 焦点 / 浮层 / 布局）


> 范围：应用/窗口模型、32px 自绘标题栏、主题 token、对话框栈、菜单、输入与 IME、焦点/快捷键、浮层族、布局尺寸、多窗口/popout/DPI、无头测试、坑清单、35 原语总表。
> 不含：工具业务实现（见 03–07）、i18n 生成（见 02b）、系统集成（见 08）。
> 证据口径：所有 API 位置写作 `crate-版本/src/文件.rs:行`；`gpui-pre-0.3.14` 就是 Cargo 里被 rename 成 `gpui` 的那个 crate（`gpui-kit-0.11.0/Cargo.toml:275-277`）。凡未在源码中定位到的条目一律标 **待验证** 并给出验证命令。

---

### 1. 一页结论：GPUI 壳层必须抄对的 10 条

1. **只依赖 `gpui-kit`，不要直接依赖 `gpui`**：`use gpui_kit::*` 就是上游 GPUI，组件在 `gpui_kit::component::*`（`gpui-kit-0.11.0/src/lib.rs:100-103,170`）。`gpui-kit` 的 facade 决定是有意为之（`lib.rs:83-99` 注释），后续换官方 GPUI 只是内部依赖迁移。
2. **启动顺序是 `application().run` → `init(cx)` → `open_window`**：`init` 必须在使用任何组件前调一次，它串起 theme/root/input/menu/dialog/tooltip 等十余个子系统（`gpui-component-0.11.0/src/lib.rs:131-152`），漏掉哪个就会出现"组件 panic 在 global 未初始化"而非编译错误。
3. **`open_window` 自动套 `base::Root`**：builder 返回的是你的内容 Entity，不是 Root（`gpui-kit-0.11.0/src/lib.rs:181-196`）。自己再套一层 Root 会丢掉 Root 提供的对话框/通知/tooltip 图层。
4. **标题栏必须用 `TitleBar::window_options()` 做基底**：它同时给出隐藏系统标题栏、macOS 红绿灯位置和 `app_owns_titlebar_drag: true`（`title_bar.rs:64-70,86-96`）。少了 `app_owns_titlebar_drag` 在 macOS 会双击最大化执行两次、标题栏点击被延迟消歧。
5. **窗控按钮用 `WindowControlArea::{Min,Max,Close}` 注册原生命中区**，其余区域注册 `Drag`（`gpui-pre-0.3.14/src/window.rs:764`）；Windows 上按钮点击由平台处理，**不要自己实现 on_click**（`title_bar.rs:111-114` 注释 + `261-263` 只在 Windows 设 control area）。
6. **窗控按钮实际宽高都是 34px**（`.w(TITLE_BAR_HEIGHT)`，`title_bar.rs:20,252`），注释里写的 35px 是过时文本；Qraft 要求的 46×32 必须自绘（Argus 也是自绘，`caption.rs:14-15`）。
7. **主题是全局单例 `Theme`，改色靠 `Theme::change` + `semantic_tokens()`/`apply_semantic_tokens()`**（`theme/mod.rs:271,408,523,630`）。7 套 palette 不要做成 7 个 Theme，而是"一套 Theme + 运行时改 `ThemeColor` 字段"（Argus 的做法，`Argus/src-gpui/src/frontend/theme.rs:206-262`）。
8. **对话框栈是单窗口级、后进先出、自动还焦点**：`WindowState::open_dialog` 记住前一个 focus handle，`close_dialog` 恢复它（`root.rs:392-425,464-470`），`defer_close_dialog` 在动画结束后才恢复且"期间开了新对话框就不恢复"（`root.rs:472-508`）。"同时只开一个、Esc 只关顶层"由 `rposition(|d| !d.closing)` 保证（`root.rs:435-438`），**不需要另写栈**。
9. **对话框 builder 是 render 闭包，不是一次性构造器**：`InputState`、子 view 这类持久 Entity 必须在 open 之前 `cx.new` 建好再捕获，在 builder 里新建会每次重建丢编辑状态（`window_ext.rs:40-56` 注释）。这是最容易写出"输入框打一个字就丢焦点"的地方。
10. **浮层投影是默认行为且部分不可关**：Popover 无条件 `.shadow(popover_shadow(...))`（`popover.rs:101`，`styled.rs:59` 是 `pub(crate)`）；Tooltip 用 `.shadow_md()`（`tooltip.rs:125`）；Dialog 用 `dialog_shadow()`（`dialog/dialog.rs:354,913`）。Argus 的"菜单关投影、对话框留投影"要靠 `Popover::appearance(false)` 自绘面板实现（`popover.rs:270` 注释明确"无 bg/border/shadow/padding"，DropdownMenu 正是这么做的：`menu/dropdown_menu.rs:112-113`），不是靠开关。

---

### 2. 应用 / 窗口模型

#### 结论

- 入口三件套固定：`gpui_kit::application()` → `.run(|cx| { init(cx); open_window(...) })`（`gpui-kit-0.11.0/src/lib.rs:34-38` 官方 doc 示例，可直接照抄）。
- 退出/关闭流程**由应用自己拥有**：`open_window` doc 明确写 "Applications own quit/close actions and confirmation flows"（`lib.rs:176-178`），组件库不接管。
- 关窗有三层：`window.remove_window()`（真关，`window.rs:2742`）、`App::quit()`（退出应用，`app.rs:1349`）、`Window::on_window_should_close(...)`（拦截系统关闭请求，`window.rs:7410`）。Qraft 的"popout 关闭只关该窗口、主窗口关闭要确认"分别落在第一和第三个。
- 异步：`App::background_executor()`（`app.rs:383`）+ `cx.spawn_in(window, async move |this, cx| ...)`（组件库到处这么用，如 `root.rs:489-504`）。UI 线程阻塞没有任何补救手段，长任务必须走后台执行器。
- `cx.open_window` 返回 `Result<WindowHandle<V>>`（`app.rs:1645`）；`open_window` 包装版返回 `(AnyWindowHandle, Entity<V>)`，**要留住 Entity 才能跨窗口通信**（`lib.rs:185`）。
- 窗口尺寸/最小尺寸/DPI 都在 `WindowOptions`（`gpui-pre-0.3.14/src/platform.rs:2691-2776`），没有单独的 `WindowBuilder`。
- 窗口内状态用 `window.use_state(cx, |_, cx| ...)`（`window.rs:4792`），TitleBar 自己就这么存拖拽状态（`title_bar.rs:373-377`）；跨帧 UI 状态优先放 Entity 而不是 use_state（Argus 的经验：`Desktop` 用内联子结构持有状态，不加热路径 Entity 间接层）。
- 延迟初始化/延后绘制用 `Window::defer(cx, f)`（`window.rs:2975`），Argus 的 caption 按钮就靠 `deferred(...)` 与标题文字分层（`caption.rs:76`）。

#### 映射表

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| 应用入口 | `apps/desktop-tauri/src/main.tsx`（ReactDOM.render）+ `apps/desktop-tauri/src-tauri/src/main.rs` | `gpui_kit::application()` `gpui-kit-0.11.0/src/lib.rs:34` | 桌面端 `application()` 直接来自 `platform::application`（`lib.rs:200`），移动端要 `Application::with_platform` | M0 |
| 初始化 | 无对应（Radix/vite 各自 init） | `gpui_kit::init(cx)` `lib.rs:207-212` | 必须在任何组件/主题调用前；漏调 → 运行期 panic 而非编译错误 | M0 |
| 开窗 | `crates/qraft-tauri/src/shell/window.rs`（Tauri WebviewWindow） | `gpui_kit::open_window(options, cx, build)` `lib.rs:181-196` | builder 返回内容 Entity；Root 自动套（`lib.rs:190`）；异步上下文要在 `cx.update` 内调（`lib.rs:180`） | M0 |
| 原生开窗 | 同上 | `App::open_window` `app.rs:1645` | 需自己套 Root，一般不用；返回 `WindowHandle<V>` | M0 |
| 窗口参数 | `tauri.conf.json` 的 `windows` 段 + `crates/qraft-tauri/src/shell/window_state.rs` | `WindowOptions` `platform.rs:2691-2776` | 字段见下条；`window_bounds`（2695）、`titlebar`（2698）、`focus`（2701）、`show`（2704）、`kind`（2707）、`is_movable`（2712）、`is_resizable`（2746）、`is_minimizable`（2749）、`display_id`（2753）、`window_background`（2756）、`app_id`（2759）、`window_min_size`（2762）、`window_decorations`（2766）、`tabbing_identifier`（2772，macOS 原生 tab） | M0 |
| 帧率上限 | 无 | `WindowOptions::{inactive,low_power,thermal}_frame_interval` `platform.rs:2731,2737,2743` | 默认约 30/30/60fps；`None` 关闭限制。Qraft 后台长时间轮询剪贴板时这能省电 | M8 |
| 关窗 | `closeWindow()` in `apps/desktop-tauri/src/lib/window.ts` | `Window::remove_window()` `window.rs:2742` | 只关当前窗口，不退出进程 → popout 正确语义 | M1 |
| 退出 | `apps/desktop-tauri/src-tauri` 的 `app.exit(0)` | `App::quit()` `app.rs:1349` | 需自己写 `actions!(app, [Quit])` + `on_window_should_close` 确认流程（`lib.rs:176` 明说这是应用责任） | M1 |
| 拦截关闭 | `on_window_event(CloseRequested)` | `Window::on_window_should_close(...)` `window.rs:7410` | 返回布尔；窗口关闭确认（未保存输入）走这里 | M1 |
| 窗口内状态 | `useState` in `apps/desktop-tauri/src/App.tsx:231-460` | `Window::use_state` `window.rs:4792` | TitleBar 同款用法 `title_bar.rs:373-377`；热路径状态别放 use_state | M2 |
| 延后绘制 | `requestAnimationFrame` / `useEffect` | `Window::defer(cx, f)` `window.rs:2975` | 用于"等布局量完再画"，Argus caption 分层 `caption.rs:76` | M2 |
| 后台任务 | `invoke('tool_execute')` + `crates/qraft-core/src/core/executor.rs` | `App::background_executor()` `app.rs:383`、`App::background_executor` 引用版 `app.rs:2488` | `cx.spawn_in(window, async move { ... }.detach())`，参考 `root.rs:489-504`；**禁止**在 render 里 await | M0 |
| 重启 | `apps/desktop-tauri/src-tauri` updater | `App::restart()` `app.rs:2176` | 更新器安装后重启用 | M8 |
| 激活/隐藏 | Tauri `set_focus` / `hide` | `App::{activate,hide,hide_other_apps}` `app.rs:1685,1690,1695` | 单实例唤起（`SYS-###`）用 `activate(true)` | M8 |

#### 最小启动骨架（可编译风格，`// 伪` 标注处需按 01b 台账补）

```rust
use gpui_kit::{component::title_bar::TitleBar, *};

actions!(app, [Quit]);

struct Qraft {
    // 伪：根状态（对应 apps/desktop-tauri/src/store/uiStore.ts 的 view / sidebarCollapsed / favorites / recents）
}

impl Render for Qraft {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child("Qraft") // 伪：接 §3 标题栏 + §10 三栏骨架
    }
}

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);                                  // 1) 组件/主题/root 全部就绪

        let options = WindowOptions {                         // 2) 标题栏选项做基底
            window_min_size: Some(Size { width: px(640.), height: px(480.) }), // window.md 的 640×480
            ..TitleBar::window_options()                      // title_bar.rs:86-96
        };

        let (handle, qraft) = gpui_kit::open_window(options, cx, |_window, cx| {
            cx.new(|_cx| Qraft {})                            // 3) builder 返回内容 Entity
        })
        .expect("failed to open main window");                // 4) 留住 handle 给 popout 广播用

        cx.bind_keys([ /* §8 的 KeyBinding 列表 */ ]);         // app.rs:2839
        let _ = (handle, qraft);
    });
}
```

---

### 3. 32px 自绘标题栏

#### 结论

- 组件库的默认标题栏是 **34px**（`title_bar.rs:20`），Qraft 要 **32px** → 必须自绘或用 `TitleBar::new().h(...)` 之外的自定义 div；`TitleBar` 的 style 只能 refine 内层 div，高度常量写死在 `382-407` 的 `.h(TITLE_BAR_HEIGHT)`，**改不了**。结论：Qraft 参考 Argus `caption.rs:39-84` 的 `title_row()` 自己写，组件库只借 `WindowControlArea` 和配色。
- 内边距：macOS 左 80px（让出红绿灯，`title_bar.rs:21-24`）；Qraft CSS 是 78px（`apps/desktop-tauri/src/styles/globals.css:1893-1895`），可直接沿用 78 或对齐 80，**两者会差 2px**，需在 M9 截图对照里定稿。
- Windows 窗控按钮尺寸：组件库实际 34×34（`title_bar.rs:252`，宽高都用 `TITLE_BAR_HEIGHT`）；Qraft 现状 46×32（`globals.css:2029-2041`，`apps/desktop-tauri/src/components/ui/window-controls.tsx:93`）；Argus 也是 46×32（`caption.rs:14-15`）。**Qraft 保持 46×32**，不要用组件库的 `WindowControls`（它按 34px 方按钮画）。
- 拖拽：两种实现二选一 —— (a) 组件库式，整条标题栏注册 `WindowControlArea::Drag`（`title_bar.rs:462-471`），鼠标按下时若控件未 `prevent_default` 则 `should_move = true`（`419-433`），移动时 `window.start_window_move()`（`440-454`）；(b) Argus 式，`on_mouse_down(Left)` 只调 `GlobalState::suppress_text_selection(cx)` 防止拖出文本选区的鬼影（`caption.rs:52-58`）。推荐 (a)，因为 (a) 顺带解决"拖拽中不要选中文本"。
- 双击最大化：Windows 由原生 caption 区处理；macOS 显式 `window.titlebar_double_click()`（`title_bar.rs:411-413`）；Linux `window.zoom_window()`（`408-410`）。Qraft 现在完全依赖 Tauri 内置（`Titlebar.tsx:6-10` 注释），迁移后**三个平台都要显式写**。
- 中心标题必须绝对定位：Qraft `.titlebar-center` 用 `position:absolute; left:50%; transform:translateX(-50%)` + `pointer-events:none`（`globals.css:1970-1983`）。GPUI 里用 `div().absolute().left_0().right_0().flex().justify_center().pointer_events_none()` 包一层，子元素再 `.pointer_events_auto`（`globals.css:1980-1983` 的 `> * {pointer-events:auto}` 对应用法）。
- 标题文字不能被拖拽/选中：`text_ellipsis()` + `min_w_0()` + `overflow_hidden()`；Argus 用 `.min_w_0().flex_grow(1.)` 撑满拖拽区（`caption.rs:59-67`）。
- popout 变体：popout 窗口只需 `TitleBar::window_options()` 的 `titlebar: Some(...)` 一致 + 左侧不显示工具菜单栏（`Titlebar.tsx:48-49` 的 `hasMenus` 条件）+ 窗控按钮三件套保留；**不需要**第二套窗口类。

#### 映射表

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| 标题栏高度 | `globals.css:1879-1890`（`height:32px`） | 常量 `TITLE_BAR_HEIGHT` `title_bar.rs:20`（34px） | 组件库常量是 34，不可配；自绘时直接 `div().h(px(32.))` | M1 |
| 标题栏底色 | `globals.css:1881`（`var(--bg-sidebar-layer)`） | `default_title_bar_background(theme.title_bar, theme.background)` `title_bar.rs:26-41` | 是 **180° 线性渐变**（55% title_bar + 45% background），Qraft 现在纯色；要纯色就 `.bg(theme.title_bar)` | M1 |
| 底边线 | `globals.css:1884`（`1px color-mix(...,60%)`） | `.border_b_1().border_color(theme.title_bar_border)` `title_bar.rs:404-405` | `color-mix` 无直接对应；用 `theme.title_bar_border` 或 `Hsla{a:.6,..}` | M1 |
| macOS 左侧留白 | `globals.css:1893-1895`（78px） | `TITLE_BAR_LEFT_PADDING`（80px）`title_bar.rs:21-24` | 二者差 2px；M9 截图定稿 | M1 |
| 左区（Logo+菜单） | `Titlebar.tsx:59-62`、`.titlebar-left` `globals.css:1897-1907`（`padding-left:var(--space-3); gap:var(--space-1)`） | `div().h_full().flex().items_center().pl(px(12.)).gap_1()` | 组件库 macOS 用 `pl(TITLE_BAR_LEFT_PADDING)`（`title_bar.rs:392`）；`--space-3` 需查 01a 的间距 token 表 | M1 |
| 拖拽区 | `Titlebar.tsx:65`（`data-tauri-drag-region`）、`globals.css:1964-1968` | `WindowControlArea::Drag` `window.rs:764`；`.window_control_area(...)` `title_bar.rs:462-471` | 整条注册 Drag；按钮/输入框按 `prevent_default` 自动让位（`title_bar.rs:419-433`） | M1 |
| 双击最大化 | `Titlebar.tsx:6-10`（Tauri 内置） | `titlebar_double_click` `window.rs:7472`、`zoom_window` `window.rs:3385` | 三平台显式写；macOS 用 titlebar_double_click | M1 |
| 拖拽移动 | 同上 | `start_window_move()` `window.rs:3398` | 配合 `should_move` 状态；`cx.stop_active_drag(window)` 先停（`title_bar.rs:440-454`） | M1 |
| 抑制文本选区 | 无（CSS `user-select:none`，`globals.css:1887`） | `GlobalState::suppress_text_selection(cx)` `caption.rs:56-58` | 标题栏 `on_mouse_down` 必加，否则拖窗会在页面留下选区 | M1 |
| 中心标题 | `Titlebar.tsx:73-100`、`globals.css:1970-1983` | `div().absolute()` + `.pointer_events_none()` + 子 `.pointer_events_auto` | `.absolute()` 需配 `left_0().right_0()` 才居中；`transform` 无对应，用 flex 居中 | M1 |
| 标题文本 | `globals.css:2012-2021` | `div().text_ellipsis().min_w_0().overflow_hidden()` | Argus 同款 `.min_w_0().flex_grow(1.)` `caption.rs:59-67` | M1 |
| 窗控按钮尺寸 | `globals.css:2029-2041`（46×32）、`window-controls.tsx:93` | 自绘；组件库 `WindowControls`（私有，`title_bar.rs:295-338`） | 组件库是 34×34 方按钮，**不能用**；自绘保持 46×32 | M1 |
| 窗控命中区 | `window-controls.tsx:101-117`（onClick 调 Tauri） | `WindowControlArea::{Min,Max,Close}` `window.rs:764`；`title_bar.rs:195-201` | Windows 只注册命中区不写点击（`261-263`）；Linux/macOS 要自己 `on_click`（`265-282`） | M1 |
| 窗控悬停色 | `globals.css:2043-2065`（close 用 destructive） | `theme.{secondary_hover,secondary_active,danger,danger_active,danger_foreground}` `title_bar.rs:208-232` | 三态：hover_fg / hover_bg / active_bg，直接抄这组映射 | M1 |
| 窗控图标 | `window-controls.tsx` 内联 SVG（16×16, strokeWidth 1.25） | `IconName::Window{Minimize,Restore,Maximize,Close}` `title_bar.rs:186-193` | 组件库图标是矢量图标不是 SVG 字面量；`Icon::new(..).small()`（`284`） | M1 |
| 工具菜单栏位 | `Titlebar.tsx:61`（`{hasMenus && <ToolMenuBar/>}`）、`hasMenus` `:48-49` | `TitleBar::new().child(...)` 或自绘 div 的 children | 自绘时直接 `.child(ToolMenuBar)`；条件不变（tool 视图 + 有 menus） | M1 |
| popout 标题栏 | `apps/desktop-tauri/src/lib/popout-window.tsx`（Tauri WebviewWindow） | 同一 `TitleBar::window_options()` + 不挂 ToolMenuBar | 每窗口独立 Entity，标题栏随内容 Entity 重建 | M2 |
| 圆角 | `globals.css`（无显式窗口圆角） | `window_corner_radii(window,cx)` `window_border.rs:28`、`.rounded_tl/.rounded_tr` `title_bar.rs:396-397` | 最大化时半径为 0 由该函数返回，**不要写死** | M1 |
| Linux 半透明 | `globals.css:2071-2076`（`backdrop-filter: blur(20px)`） | `WindowOptions::window_background` `platform.rs:2756`；`window_decorations`（`2766`） | GPUI 无 backdrop-filter，毛玻璃要靠平台（Mica/acrylic）或放弃 | M1 |

---

### 4. 主题 token 映射

#### 结论

- Qraft 的 7 套主题不是 7 个 palettes 而是 **同一套 token 名 × 4 个色相 × 亮/暗**：`globals.css:46-53`（hue 264）、`202-209`（220）、`270-277`（25）、`338-345`（162）、`406-412`（另一套）+ `.dark` 变体（`133-140`）。映射到 GPUI 就是**一个 `Theme` + 7 组 `ThemeConfig`**，切换时 `Theme::change(mode, ..)` 后覆盖 token。
- 注入方式（Argus 已验证）：`Theme::change(mode, Some(window), cx)` → 取 palette → `let theme = Theme::global_mut(cx)` → `let mut tokens = theme.semantic_tokens()` → 逐字段赋色 → `theme.apply_semantic_tokens(&tokens)` → 再直接改 `theme.colors.*` 覆盖组件私有角色（`Argus/src-gpui/src/frontend/theme.rs:206-262`）。
- 语义层只覆盖 16 个 token（`background/foreground/surface/surface_foreground/primary/primary_foreground/secondary/secondary_foreground/muted/muted_foreground/accent/accent_foreground/destructive/destructive_foreground/border/input/ring`，见 `theme.rs:225-253` 实际赋值项），其余 60+ 个 `ThemeColor` 字段必须直接写 `theme.colors.*`（`theme/theme_color.rs:61`）。
- 圆角/字体/间距走 token 而非散落数字：`Theme::{radius,radius_lg,window_radius,font_size,mono_font_size}`（`theme/mod.rs:162-231`）、`radius_tokens()`（`595`）、`spacing_tokens()`（`606`）、`typography_tokens()`（`610`）。Qraft 的 `--radius-sm` 等要落进 `ThemeConfig.radius`（默认 6，`schema.rs:70`）与 `radius.lg`（默认 8，`schema.rs:73`）。
- 强调色：Qraft 每个 palette 用 `--primary`（= `sidebar-primary`），GPUI 侧落到 `tokens.colors.primary` / `primary_foreground`；**没有"blue 主题"这种第二套强调色机制**，强调色就是 primary 本身（Argus 额外支持用户自定义 accent：`theme.rs:235-241` 在 palette 之后覆盖 primary）。
- **OKLCH 已有现成换算（2026-12-03 核实，修正本节旧判断）**：gpui-pre 只有 `rgb()/rgba()`（`gpui-pre-0.3.14/src/color.rs:14/20`），但 gpui-component 0.11 提供 `theme::color::oklch(lightness: f32, chroma: f32, hue: f32) -> Hsla`（`gpui-component-0.11.0/src/theme/color.rs:149`，OKLab→linear sRGB→sRGB，逐通道裁剪，无 alpha）。因此生成期**不必自研 OKLab 公式**：生成 `oklch(L, C, H)` 常量即可，含 `/ N%` 的 token 生成 alpha 并套 `Colorize::opacity(a)`；`color-mix()` 仍需生成期按 CSS 规则求值（Qraft 的 `--sidebar-layer` 等 token 涉及）。兜底：M0 抽样与 WebView2 实测差 >1 个 8bit 步进时切 `--srgb` 生成模式（登记 DIFF-THEME-02）。
- 生成方案：`scripts/gpui-theme.ts`（输入 `apps/desktop-tauri/src/styles/globals.css`）→ 输出 `apps/desktop-gpui/src/theme/tokens.rs` + `tokens.golden.json`；CI 以 `--check` 模式跑 diff。校验抽样三处：`--background`、`--primary`、`--sidebar-layer`（后者本身是 `color-mix`，`globals.css:92`），断言 Rust 常量与 golden 相等。
- 暗/亮切换：`Theme::change` 接受 `impl Into<ThemeMode>`（`theme/mod.rs:408`），`ThemeMode::from(WindowAppearance)` 已实现（`856-863`），系统跟随用 `Theme::sync_system_appearance(window, cx)`（`374`）。写在 `on_window_should_close` 旁边监听外观变化即可（**待验证**：外观变化事件的具体 API，`rg -n "on_appearance|WindowAppearance" gpui-pre-0.3.14/src/window.rs`）。
- 组件库文案语言是全局 rust-i18n（`gpui-component-0.11.0/src/lib.rs:126,155-162`），切换 Qraft 语言时必须同步 `gpui_kit::component::set_locale("zh-CN")`，否则菜单/对话框里的 "OK/Cancel" 是英文。

#### 映射表

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| 全局主题 | `apps/desktop-tauri/src/lib/theme.ts`（applyTheme 写 `data-palette`） | `Theme::global(cx)` / `global_mut(cx)` `theme/mod.rs:259,271` | `global_mut` 仅在窗口/组件上下文可用（有 `&mut App`）；纯函数里只能读 | M0 |
| 亮暗模式 | `data-theme="dark"`、`globals.css:133-140` | `ThemeMode` `theme/mod.rs:835-839`、`Theme::change` `408` | `change` 的 `_window` 参数只为兼容，实际刷新全部窗口（`408-418` 注释） | M0 |
| 跟随系统 | `prefers-color-scheme` | `Theme::sync_system_appearance` `theme/mod.rs:374`、`From<WindowAppearance>` `856-863` | 需在窗口外观变化时调用（事件 API **待验证**） | M1 |
| 背景 | `--background` `globals.css:46` | `tokens.colors.background`（`ThemeColor.background` `theme_color.rs:61`） | 语义层 16 项之一 | M0 |
| 前景/文字 | `--foreground` `globals.css:47` | `tokens.colors.foreground` | 同上 | M0 |
| 卡片/浮层底色 | `--card`、`--popover` | `tokens.colors.surface` + `theme.colors.popover` | **surface 必须不透明**（Argus `theme.rs:227-232` 注释：菜单阴影画在整个面板下方，半透明会被阴影染色） | M0 |
| 次级色 | `--secondary` | `tokens.colors.secondary` + `theme.colors.button_secondary` | 后者是控件专用角色，`ThemeColor` 里 `button_secondary*` 共 4 项 | M0 |
| 弱化文字 | `--muted-foreground` | `tokens.colors.muted_foreground` | 语义 16 项之一 | M0 |
| 悬停底色 | `--accent`（hover 用） | `tokens.colors.accent` + `theme.colors.list_hover` | Argus 把两者都设为 hover 色（`theme.rs:247,258`） | M0 |
| 危险色 | `--destructive` | `tokens.colors.destructive` + `theme.colors.button_danger*` | 窗控 close 悬停直接用 `danger`（`title_bar.rs:208-232`） | M0 |
| 边框 | `--border` | `tokens.colors.border` | 语义 16 项之一 | M0 |
| 输入框底色 | `--input` | `tokens.colors.input` | 语义 16 项之一 | M0 |
| 焦点环 | `--ring` | `tokens.colors.ring` + `theme.focus_ring` | `Theme.focus_ring` 是 bool（`theme/mod.rs:162-231`），不是颜色 | M1 |
| 侧栏底色 | `--sidebar-layer`（= `color-mix(--sidebar, transparent)` `globals.css:92`） | `theme.colors.sidebar`（`theme_color.rs:61`） | `color-mix` 必须在生成期算成实色；GPUI 无透明混合合成 | M1 |
| 侧栏前景/强调 | `--sidebar-foreground/primary/primary-foreground/accent/border` `globals.css:46-53` | `theme.colors.sidebar_*`（6 项，`theme_color.rs:61`） | 一对一 | M1 |
| 标题栏 | `--bg-titlebar`（`globals.css:97`）、`--color-titlebar`（`:616`） | `theme.colors.title_bar` + `.title_bar_border` | 底色是渐变（`title_bar.rs:26-41`），不是单色 | M1 |
| 7 套 palette | `globals.css:202-209,270-277,338-345,406-412` + `:46-53` | `ThemeRegistry::load_themes_from_str` `theme/registry.rs:151`、`ThemeConfig` `theme/schema.rs:40-87` | 可写成一份 JSON 用 `load_themes_from_str` 一次灌入；`watch_dir`（`98`）支持运行时热加载，Qraft 不需要 | M0 |
| 切换主题 | `setPalette()` + `data-palette` | `Theme::change(mode, Some(window), cx)` + 覆盖 token（`Argus theme.rs:206-214`） | palette 切换 = 改 `ThemeConfig` 再 `apply_config`（`schema.rs:1082-1130`）或直接改 `ThemeColor` 字段 | M1 |
| 圆角 | `--radius-sm/md/lg` | `ThemeConfig.radius`（默认 6）/`radius.lg`（默认 8）/`window_radius`（默认 0）`schema.rs:70-79`；`radius_tokens()` `theme/mod.rs:595` | 三档不够就自建 `radius_tokens` 覆盖 | M0 |
| 字体 | 「设置→字体」两族 token（AGENTS.md） | `Theme.font_family/font_size/mono_font_family/mono_font_size`（`theme/mod.rs:162-231`）；`typography.sans`（`Argus theme.rs:255`） | 字体族名必须与系统已装字串匹配，Argus 有 `installed_font()` 做 fallback（`theme.rs:222`） | M0 |
| 间距 | `--space-1..n` | `Theme.spacing_tokens()` `theme/mod.rs:606` | 无 `Theme.spacing` 字段，只有 token 结构；Qraft 用 `px()` 字面量更省事 | M0 |
| 组件库 locale | `apps/desktop-tauri/src/i18n/*`（i18next） | `component::locale()/set_locale()` `lib.rs:155-162` | 两套 i18n 并存，切换语言要同时调 | M1 |

#### 生成脚本契约

```
输入  apps/desktop-tauri/src/styles/globals.css            # :root[data-palette=X] 与 .dark 块里的 oklch()/color-mix()
处理  oklch→sRGB（culori 或内联 12 行实现）；color-mix(in srgb, A p%, B) → 加权平均
输出  apps/desktop-gpui/src/theme/tokens.rs   # pub const PALETTES: [Palette; 7]，每项 { light: RawPalette, dark: RawPalette }
      apps/desktop-gpui/src/theme/tokens.golden.json
校验  cargo test -p qraft-gpui theme::golden   # 抽样 --background/--primary/--sidebar-layer 三点
      pnpm gpui-theme --check                  # CI 里 diff 生成物，防手改
```

---

### 5. 对话框栈

#### 结论

- 三种入口：`WindowExt::open_dialog(cx, build)` / `open_alert_dialog`（`window_ext.rs:75,101`）、`WindowState::open_dialog`（`root.rs:392`）、`window.close_dialog/close_all_dialogs`（`window_ext.rs:112,115`）。日常只用 trait 版。
- **"同时只开一个"不是框架强制**，`active_dialogs` 是 `Vec`（`root.rs:414`）——框架支持嵌套栈，Qraft 的"只开一个"是产品规则，映射成"设置/关于/重命名共用一个 `ModalKind` 枚举槽位，打开前先 `close_dialog`"（照 01b 台账的 DIA-### 逐条落）。
- **Esc 只关顶层**由 `close_dialog_internal` 的 `rposition(|dialog| !dialog.closing)` 保证（`root.rs:435-438`）：只找最后一个未在退场的对话框，天然是栈顶。
- **焦点归还自动**：`open_dialog` 存旧 focus handle（`root.rs:400-409`），`close_dialog` 恢复（`464-470`）；有退出动画时用 `defer_close_dialog`（`472-508`），且"动画期间开了新对话框就不恢复焦点"（`498-501`）。这条直接对 Qraft 的"关闭设置面板后焦点回原按钮"。
- **遮罩**：`Dialog::overlay(bool)` / `overlay_closable(bool)`（`dialog/dialog.rs:537,545`），默认点遮罩可关；Qraft 的"点遮罩关闭设置"保持 true，"破坏性确认框"设 false。
- **投影保留**：对话框用 `dialog_shadow(visibility)`（`dialog/dialog.rs:354,913`），且遮罩 + 投影是 Argus 明确保留的一档（`Argus/docs/design/window.md` 浮层与投影段）。
- **键盘**：`Dialog::keyboard(bool)`（`551`）控制对话框是否吃键盘；`close_button(bool)`（`494`）控制右上角 X；`centered()`（`507`）居中；`w/width/max_w`（`517/525/531`）定宽。
- **`DialogButtonProps` 是"页脚按钮组"的唯一正路**：`ok_text/ok_variant/cancel_text/cancel_variant/show_cancel/on_ok/on_cancel`（`dialog/dialog.rs:60-103`），接 `button_props(...)`（`449`）；自己拼 `footer()`（`433`）会丢按钮序与默认样式。
- **最重的坑**：`open_dialog` 的 build 闭包是 **render closure**，图层重建会重跑；`InputState`/子 Entity 必须在 open 前建好（`window_ext.rs:40-56`），并且"初始焦点只在 builder 第一次调用时设"（`52-56`）。Qraft 的重命名输入框、命令面板输入框全部踩这条。

#### 映射表（DIA-### 待 01b 回填）

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| 打开对话框 | `SettingsDialog.tsx`（Radix Dialog + `open`） | `WindowExt::open_dialog(cx, build)` `window_ext.rs:75` | build 是 render closure，不是构造器 | M2 |
| 关闭 | `onOpenChange(false)` | `window.close_dialog(cx)` `window_ext.rs:112` | 自动还焦点；有动画时走 `defer_close_dialog`（`root.rs:472`） | M2 |
| 全关 | 无 | `close_all_dialogs(cx)` `window_ext.rs:115` | 退出登录/切工具时清场 | M2 |
| 是否存在 | `dialogOpen` state | `has_active_dialog(cx)` `window_ext.rs:109` | 用于快捷键分支判断，不要自己维护 bool | M2 |
| 居中 | `SettingsDialog.tsx`（initialRect 居中） | `.centered()` `dialog/dialog.rs:507` | Argus 是"先透明测量再淡入"，GPUI 版 `DialogueEntrance`（`561`）已封装 | M2 |
| 宽度 | `max-w-*` className | `.w()/.width()/.max_w()` `dialog/dialog.rs:517,525,531` | 三个方法都收 `Pixels`，不是百分比 | M2 |
| 遮罩 | Radix `DialogOverlay` | `.overlay(bool)` `.overlay_closable(bool)` `dialog/dialog.rs:537,545` | 破坏性确认设 `false` | M2 |
| 页脚按钮 | `<DialogFooter><Button>` | `.button_props(DialogButtonProps)` `dialog/dialog.rs:449` + `47-103` | 用 `ok_variant(ButtonVariant::Danger)` 表达危险操作 | M2 |
| 自定义页脚 | 同上 | `.footer(impl IntoElement)` `dialog/dialog.rs:433` | 会失去默认按钮序，非必要不用 | M3 |
| 右上角 X | `DialogClose` | `.close_button(bool)` `dialog/dialog.rs:494` | 命令面板这类要 false | M2 |
| 键盘吞入 | 无 | `.keyboard(bool)` `dialog/dialog.rs:551` | 设为 false 时全局快捷键仍生效 | M2 |
| 关闭回调 | `onOpenChange` | `.on_close(f)` `dialog/dialog.rs:463` | 与还焦点顺序无关，放心做状态清理 | M2 |
| 设置 | `SettingsDialog.tsx:1`（`view==='settings'`） | 同 dialog + 左侧 TabBar（`tab/tab_bar.rs:49`） | 一个 dialog 内嵌 TabBar，不要开多个 dialog | M2 |
| 关于 | `AboutDialog.tsx:1`（`view==='about'`） | 同 dialog，`.w(px(...))` 固定窄宽 | 当前是 view 切换不是浮层（`App.tsx:556-562`），迁移后**改成 dialog** 才能保留底部页面 | M2 |
| 重命名 | `RenameDialog`（工具内） | dialog + **预先建好** `InputState`（`window_ext.rs:47-50`） | 输入框 Entity 在 open 前 `cx.new`，builder 只捕获 | M3 |
| 确认/破坏性 | `ConfirmDialog` / `DeleteConfirm` | `open_alert_dialog` `window_ext.rs:101` + `.overlay_closable(false)` | AlertDialog 语义更贴 | M2 |
| 命令面板 | `apps/desktop-tauri/src/components/CommandPalette.tsx` | dialog 或 `Popover` + `Command`（`command/command.rs:60`） | 见 §9；用 dialog 时 `.keyboard(true)` + `.close_button(false)` | M2 |
| 搜索 | `apps/desktop-tauri/src/components/SearchDialog.tsx`（`App.tsx:542`） | 同上 + `InputState` | 每次打开清空输入：Entity 每次新建（对应 Qraft 的 `key={...}` 重挂载，`App.tsx:540-542`） | M2 |
| 对话框内输入 | 受控 state | `AnyInputState` via `window.focused_input(cx)` `window_ext.rs:139` | 判断"是否在输入框里"用它，别用全局 flag | M2 |
| 文本选区 | 浏览器原生 | `TextSelection::clear(window, cx)` 在 open/close 各调一次（`root.rs:423,468`） | 否则对话框下会残留页面选区 | M2 |

---

### 6. 菜单 / 右键菜单

#### 结论

- 顶层菜单不是独立组件，而是 `PopupMenu` 的 `Vec<PopupMenuItem>`：`PopupMenuItem::{new, element, submenu, separator, label, icon, action, disabled, checked, on_click, link}`（`menu/popup_menu.rs:77-220`）。子菜单是 `PopupMenuItem::submenu(label, Entity<PopupMenu>)`（`108`）——**子菜单必须是 Entity**，不是闭包。
- 两个使用姿势：(a) 结构式 `.menu(label, Box<dyn Action>)` 一串便捷法（`483-643`），适合工具菜单栏；(b) 数据式 `PopupMenu::build(...)`（`372`）+ `.item(...)`（`748`），适合"分类动态菜单"（01b 的 `SHELL-###` 工具菜单栏正是这种）。
- 快捷键 label：`PopupMenuItem::action(...)`（`151`）自动从 keymap 取 keystroke 显示；手动要 label 时用 `.element(...)` 自绘 `Kbd`（`kbd.rs:33`）。
- 禁用/选中/危险：`.disabled(bool)`（`167`）、`.checked(bool)`（`186`，带勾选标记，配合 `.check_side(Side)` `471`）；**没有 "danger" 变体**——危险项靠自绘 `element` + `theme.colors.danger` 文字色，或统一不加特殊色（Qraft 现状也没有）。
- 右键菜单：`ContextMenu::new(id, element)`（`menu/context_menu.rs:57`），包住任意元素后 `on_right_click` 弹 `PopupMenu`；Argus 走的是**系统原生**右键菜单（`AGENTS.md` 明说，且显示前 `SetForegroundWindow`）——两条路 Qraft 都要评估，工具内 Monaco 右键菜单建议自绘（`monaco-context-menu.tsx:194`）。
- 浮层惯例：菜单容器由 `Popover::appearance(false)` 交出背景/边框/投影（`menu/dropdown_menu.rs:112-113`），面板自己画；这与 Argus"菜单关投影"一致，**但组件库默认仍会画 ring/shadow**（`popover.rs:101`），要彻底关得自绘容器。
- 菜单导航（方向键/Esc/进子菜单）由 `PopupMenu` 的 `action_context(FocusHandle)`（`387`）+ 全局 keymap 提供，不需要自己写；`scrollable(bool)`（`465`）、`max_h`（`459`）用于长工具列表。
- 候选坑：`PopupMenu` 的 `min_w/max_w/max_h` 收 `Pixels`（`445-459`），菜单宽度不能按内容自适应到超过 max_w，Qraft 工具名很长（如"文件夹分析器"）要 `max_w(px(320.))` + `text_ellipsis`。

#### 映射表

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| 工具菜单栏 | `apps/desktop-tauri/src/components/layout/ToolMenuBar.tsx:107-118`（Radix Menubar） | `PopupMenu` + `DropdownMenuPopover`（`menu/dropdown_menu.rs:36,64`） | 每组一个 `PopupMenu` Entity；`Menubar` 语义用 `app_menu_bar`（**待验证**：`menu/app_menu_bar.rs` 是否面向原生菜单栏） | M1 |
| 分组 | `ToolMenuBar.tsx:83-95`（renderGroup + Separator） | `.separator()` `menu/popup_menu.rs:119,700` | 空分组跳过（`ToolMenuBar.tsx:36`）→ 构建时就不 push | M1 |
| 菜单项 | `ToolMenuBar.tsx:38-77`（MenubarItem） | `.menu(label, action)` `popup_menu.rs:483` / `.item(PopupMenuItem::new(...))` `748` | 结构式更短，数据式更灵活 | M1 |
| 图标 | `ToolMenuBar.tsx` `[data-icon]`（lucide） | `.icon(Icon)` `popup_menu.rs:132` | 只用组件库随附 Lucide（Argus AGENTS.md：旧版图标已改名） | M1 |
| 快捷键标注 | `<MenubarShortcut>` `ToolMenuBar.tsx:70` | `.action(Box<dyn Action>)` `popup_menu.rs:151` 自动显示；或 `Kbd::new(Keystroke)` `kbd.rs:33` | 自动显示要求 Action 已在 keymap 注册（§8） | M1 |
| 勾选项 | `MenubarCheckboxItem` `ToolMenuBar.tsx:52-53` | `.checked(bool)` `popup_menu.rs:186` + `.check_side(Side)` `471` | 勾选标记画在左侧，右侧留给图标 | M1 |
| 禁用项 | `disabled` prop `ToolMenuBar.tsx` | `.disabled(bool)` `popup_menu.rs:167` | 无"denied"提示；需要说明就配 tooltip | M1 |
| 子菜单 | 无 | `.submenu(label, Entity<PopupMenu>)` `popup_menu.rs:108` / `.submenu_with_icon` `725` | 子菜单 Entity 必须提前建好并持有 | M3 |
| 动态菜单 | `useToolMenubarStore`（AGENTS.md 目录约定） | `PopupMenu::build(...)` `popup_menu.rs:372` + `.rebuild(...)` `773` | 工具切换时重建菜单 Entity，不要 mutate 旧 Entity | M2 |
| 工具内右键 | `apps/desktop-tauri/src/components/ui/monaco-context-menu.tsx:194` | `ContextMenu::new(id, element)` `menu/context_menu.rs:57` | 包住编辑器区域；Monaco 场景可继续用 Monaco 自己的菜单 | M5 |
| 全局右键 | 无 | 同上 + `PopupMenu` | 或走系统原生菜单（Argus 做法） | M2 |
| 菜单宽度 | `ToolMenuBar.tsx` CSS | `.min_w/.max_w(px)` `popup_menu.rs:445,452` | 长工具名配 `max_w(320.)` + `text_ellipsis` | M1 |
| 菜单滚动 | Radix 内置 | `.scrollable(bool)` `.max_h(px)` `popup_menu.rs:465,459` | 40+ 工具的分类菜单必须开 | M1 |
| 菜单关投影 | `globals.css` 的 `shadow-*` 已去掉 | `Popover::appearance(false)` `popover.rs:270`（DropdownMenu 用法 `menu/dropdown_menu.rs:112-113`） | 框架默认画 ring+shadow（`popover.rs:101`），彻底关要自绘容器 | M2 |
| 菜单文案 | `apps/desktop-tauri/src/i18n/locales/zh-CN.json` | Qraft 自研 i18n 传给 `.label(...)` | 不要依赖组件库 rust-i18n 的菜单文案 | M1 |

---

### 7. 输入与 IME

#### 结论

- 受控语义是 **Entity 驱动**：`Input::new(&Entity<InputState>)`（`input/input.rs:241`）、`Textarea::new(&Entity<TextareaState>)`（`input/textarea.rs:70`）、`NumberInput::new(&Entity<InputState>)`（`input/number_input.rs:37`）、`OtpInput::new(&Entity<OtpState>)`（`input/otp_input.rs:32`）。`InputState` 本身是 `InputBaseState<InputMode>` 的别名（`gpui-base-0.11.0/src/input/input/mod.rs:10`），`TextareaState`（`textarea/mod.rs:10`）、`EditorState`（`editor/mod.rs:105`）同理。
- 构造必须在有 `&mut Window` 的地方：`InputState::new(window, cx)`（`gpui-base/src/input/base/state.rs:13578`）、`TextareaState::new(window, cx)`（`:13826`）。典型写法 `cx.new(|cx| InputState::new(window, cx).placeholder("..."))`（同文件测试 `5665,5787` 的写法可直接抄）。
- 读值：`state.value(cx) -> SharedString`（`gpui-base/src/input/state.rs:325`），**每次读取都要传 `cx`**，不是字段。
- 中文 IME：输入法组合态由 `InputBaseState` 内部维护，`Input` 只负责画。Qraft 的坑在于"组合中按 Esc/Enter 被全局快捷键截走"——需要 `window.focused_input(cx)`（`window_ext.rs:139`）+ 对话框 `.keyboard(true)` 判断，让输入框优先（Argus `frontend.md`：弹窗、菜单与已聚焦的输入框优先处理按键）。
- 粘贴：`Input::on_paste(...)`（`input/input.rs:452`）、`Textarea::on_paste(...)`（`163`）可拦；Qraft 的"粘贴即预填工具输入"要走 `on_paste` 而**不是**读剪贴板轮询。
- 清空/可清空：`.cleanable(bool)`（`input/input.rs:375`）加右侧 ×；程序化清空调 `state.set_value(...)`（**待验证**方法名：`rg -n "pub fn set_value" gpui-base-0.11.0/src/input/base/state.rs`）。
- 校验：没有内置 validator，错误态靠 `.bordered().border_color(theme.danger)` 或自绘 `suffix`（`339`）放错误图标 + 下方 `Label`（`component::label::Label`）。
- 撤销：`InputBaseState` 内置 undo manager（`gpui-base/src/input/base/undo_manager.rs`），`ctrl+z` 不用自己接。
- 掩码：`.mask_toggle()`（`381`）给密码框；`content_type(InputContentType)`（`390`）切 email/url 等键盘类型。
- 搜索框：组件有 `command::Command` 的搜索输入与 `input/input.rs:319 list(...)`（补全列表）；`input/search.rs` 存在但**待验证**是否导出 `SearchInput`（`rg -n "pub struct" gpui-component-0.11.0/src/input/search.rs`）。
- 尺寸：`.h(DefiniteLength)`（`353`）/`.h_full()`（`345`），Qraft 的 `h-7`（28px）直接 `h(px(28.))`；`Sizable` impl（`174`）也有 `small/medium` 档。

#### 映射表

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| Input | `apps/desktop-tauri/src/components/ui/input.tsx:22` | `Input::new(&Entity<InputState>)` `input/input.rs:241`；`InputState` 别名 `gpui-base/src/input/input/mod.rs:10` | Entity 建在持有者里，不要每次 render `cx.new` | M1 |
| InputState 构造 | 受控 `value/onChange` | `InputState::new(window, cx)` `gpui-base/src/input/base/state.rs:13578` | 需要 `&mut Window`；builder 内建于 dialog 会丢状态（§5） | M1 |
| Textarea | `apps/desktop-tauri/src/components/ui/textarea.tsx:21` | `Textarea::new(&Entity<TextareaState>)` `input/textarea.rs:70`；`TextareaState::new` `gpui-base/.../base/state.rs:13826` | `.h(px)`（`92`）`set_auto_grow(min,max,cx)`（`13830`） | M1 |
| NumberInput | 无（原生 number） | `NumberInput::new(&Entity<InputState>)` `input/number_input.rs:37` + `.stepper(bool)` `91` | 步进/长按增减由组件处理（Argus frontend.md 同款） | M3 |
| OtpInput | 无 | `OtpInput::new(&Entity<OtpState>)` `input/otp_input.rs:32` + `.groups(n)` `43` | TOTP 工具用得上 | M4 |
| 清空按钮 | `Input` 内 clear | `.cleanable(bool)` `input/input.rs:375` | 密码框配 `.mask_toggle()`（`381`） | M1 |
| 占位符 | `placeholder` | `InputState::placeholder(...)`（构造链，测试 `5665`） | 占位符文字受 a11y 规则约束（Argus AGENTS.md 用 `with_a11y_text_hidden`） | M1 |
| 前缀/后缀 | 自绘 span | `.prefix(IntoElement)` `.suffix(IntoElement)` `input/input.rs:334,339` | 图标/单位/错误标记都塞这里 | M1 |
| 尺寸 | `h-7 text-xs`（AGENTS.md 配置栏标准） | `.h(px(28.))` `input/input.rs:353`、`Sizable`（`174`） | 组件库默认 h 高于 28，**必须显式覆盖**否则配置栏被撑高 | M1 |
| 禁用/只读 | `disabled`/`readOnly` | `.disabled(bool)` `.readonly(bool)` `input/input.rs:404,414` | 只读仍可选文本，禁用不可聚焦 | M1 |
| tab 序 | 浏览器原生 | `.tab_index(isize)` `input/input.rs:420`；`Checkbox/Switch` 同（`131/126`） | 见 §8 | M2 |
| 右键菜单 | 浏览器原生 | `.context_menu(...)` `input/input.rs:429` | 可替换成 Qraft 自己的复制/粘贴菜单 | M2 |
| 粘贴 | `onPaste` | `.on_paste(...)` `input/input.rs:452` | 大文本粘贴要防卡：先截断再 set | M3 |
| 内容类型 | `type=` | `.content_type(InputContentType)` `input/input.rs:390` | 移动端键盘类型；桌面影响小 | M1 |
| Select | `apps/desktop-tauri/src/components/ui/select.tsx:142` | `SelectState<D>` `select.rs:127` + `Select::new(&Entity<..>)` `697` | `D: SearchableListDelegate`；`set_items`（`364`）换数据，`selected_value()`（`404`）取值 | M2 |
| Select 尺寸 | `h-7 w-20 text-xs`（AGENTS.md 基准） | `.menu_width(Length)` `.menu_max_h(Length)` `select.rs:713,719` | **注意收 `Length` 不是 `Pixels`**（与 menu 不同） | M2 |
| Select 搜索 | 无 | `.searchable(bool)` `select.rs:310` + `.search_placeholder`（`770`） | 40+ 工具搜索用 | M2 |
| Checkbox | `apps/desktop-tauri/src/components/ui/checkbox.tsx:16` | `Checkbox::new(id).checked(b).label(Text)` `checkbox.rs:40,98,82` | `.on_change(Fn(&bool,&mut Window,&mut App))`（`125`） | M1 |
| Checkbox 三态 | `indeterminate` | `.indeterminate(bool)` `checkbox.rs:109` | 批量选择用 | M3 |
| Switch | `apps/desktop-tauri/src/components/ui/switch.tsx:27` | `Switch::new(id).checked(b)` `switch.rs:37,58` | `.on_change`（`95`）；Qraft 的二选一语义**禁用 Switch**（AGENTS.md：用分段控件 = `TabBar`） | M1 |
| 二选一分段 | `Tabs` + `TabsTrigger`（AGENTS.md 基准 `Base64Codec.tsx`） | `TabBar::new(id).segmented()` + `Tab::new().label()` `tab/tab_bar.rs:49,107`；`tab/tab.rs:535,668` | 用 segmented 变体，不要 pill | M1 |
| Slider | 无 `slider.tsx` | `component::slider`（lib.rs:84 声明） | Qraft 无对应原语，暂不用（`UI-###` 待 01b 确认） | — |
| 校验错误 | 自定义 | `Input::bordered(false)` + 自绘 suffix；或 `theme.colors.danger` 边框 | 无内置 validator | M3 |
| IME 组合 | 浏览器 IME | `InputBaseState` 内部处理；快捷键侧用 `window.focused_input(cx)` `window_ext.rs:139` | 组合态时全局快捷键必须让路（Argus frontend.md） | M1 |

---

### 8. 焦点 / 键盘 / 快捷键

#### 结论

- Action 用 `gpui_kit::actions!` 宏定义（`lib.rs:53-81`），**不要**直接 `#[derive(gpui::Action)]`——facade 场景下 `gpui::Action` 路径不解析（`lib.rs:47-51` 注释原文）。
- 注册：`cx.bind_keys([KeyBinding::new("ctrl-shift-p", TogglePalette, Some("Qraft"))])`（`app.rs:2839`）；`KeyBinding::new` 在 `keymap.rs`（`rg -n "impl KeyBinding" -A20 .../keymap.rs` 可定位精确行，本文件**待验证**行号）。
- 全局 vs 局部：`KeyBinding::new(stroke, action, context: Option<&str>)` 的第三个参数是 context 名；`None` = 全局。Qraft 的 `useShortcut` 目前是 window 级（`App.tsx:460-487`），映射成 `Some("Qraft")` 全局 + 工具内 `Some("Qraft > Editor")` 局部两层。
- 焦点：`cx.focus_handle()`（`app.rs:3268`）建 handle，元素 `.track_focus(&handle)`；`FocusHandle::focus(window,cx)` 主动聚焦，`window.focused(cx)` 读当前（`root.rs:400` 用法）。对话框栈已接管"还焦点"，业务代码只在新面板打开时抢焦点。
- Tab 焦点环：需要元素支持 `tab_stop`/`tab_index`（`Checkbox::tab_stop` `checkbox.rs:131`、`Input::tab_index` `input/input.rs:420`、`Switch` `switch.rs:126`）；容器级没有"tab 组"，靠 `tab_index` 排序或自己写 keymap。
- 快捷键冲突：后注册覆盖先注册（同 context）；Qraft 现状是"后注册的 useShortcut 覆盖 + Esc 分支按优先级 if/else"（`App.tsx:471-487`），迁移后建议保留**单一 `ClosePanel` action** + 内部优先级链，避免多个 `Esc` binding 互相遮挡。
- `Esc` 语义要与对话框/输入框协作：Argus 的规则是"弹窗、菜单与已聚焦的输入框优先处理按键"（`docs/architecture/frontend.md`）。落地为：`ClosePanel` 先查 `window.has_active_dialog(cx)`（`window_ext.rs:109`）→ 再查 `has_focused_input`（`141`）→ 最后走视图回退。
- 键位提示渲染：`Kbd::new(Keystroke)`（`kbd.rs:33`）或 `Kbd::binding_for_action(action, cx)`（`kbd.rs:60`）从 keymap 反查 → 菜单/命令面板的快捷键 label 用它，不要手写 "Ctrl+Shift+P"。

#### 映射表

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| Action 定义 | `apps/desktop-tauri/src/hooks/useShortcut.ts`（字符串 id + handler） | `gpui_kit::actions!(qraft, [ToggleSidebar, OpenSettings, ...])` `gpui-kit-0.11.0/src/lib.rs:53-81` | 用 facade 宏；不要 derive gpui::Action（`lib.rs:47-51`） | M0 |
| 注册 | `useShortcut(id, fn)` 各处 | `cx.bind_keys(impl IntoIterator<Item=KeyBinding>)` `app.rs:2839` | 启动时一次性注册全部；运行期改键位需重绑 | M0 |
| KeyBinding | `apps/desktop-tauri/src/lib/shortcuts.ts`（字符串表） | `KeyBinding::new(stroke, action, Some(context))` `gpui-pre-0.3.14/src/keymap.rs`（行号**待验证**） | context 名要与 `.key_context("...")` 一致，否则不触发 | M0 |
| 全局快捷键 | `App.tsx:460-465`（toggle_sidebar/settings/switch_tool/open_history/global_search） | `Some("Qraft")` 全局 context | 五个 action 一一对应 | M1 |
| Esc 关面板 | `App.tsx:471-487`（priority if/else） | 单 action + `has_active_dialog`/`has_focused_input` 链 `window_ext.rs:109,141` | 现在靠 Monaco focus 特判（`:482-484`），迁移后改成 input 判断 | M1 |
| Editor 内 Esc 放行 | `:482-484`（`closest('.monaco-editor')`） | `window.focused_input(cx)` `window_ext.rs:139` 或 key context 分层 | 编辑器内 Esc 属于编辑器（关查找条） | M5 |
| FocusHandle | ref + autoFocus | `cx.focus_handle()` `app.rs:3268`、`.track_focus(&handle)` | 一个 Entity 一个 handle；跨 Entity 用 `WeakEntity` | M1 |
| 初始焦点 | autoFocus / focus() | `handle.focus(window, cx)`；dialog 场景**只在首次 build** 设（`window_ext.rs:52-56`） | 无条件 set 会抢走嵌套对话框焦点 | M2 |
| Tab 焦点环 | 浏览器原生 | `Checkbox::tab_stop(bool)` `checkbox.rs:131`、`tab_index(isize)` `checkbox.rs:137/input.rs:420/switch.rs:132` | 无自动 tab 组；按视觉顺序给 index | M2 |
| 键位提示 | 手写 "Ctrl+Shift+P"（`useShortcut` 表） | `Kbd::new(Keystroke)` `kbd.rs:33`、`binding_for_action` `kbd.rs:60` | 从 keymap 反查，避免文案与绑定漂移 | M2 |
| 工具内局部键 | 各工具自己 `useShortcut` | `.key_context("Qraft > ToolName")` + `Some("Qraft > ToolName")` binding | 局部优先于全局（GPUI keymap 层级，**待验证**具体规则） | M3 |
| 冲突处理 | 后注册覆盖 | 同 context 后者覆盖；不同 context 靠层级 | 建一张 `SHORTCUT-###` 台账表，CI 查重复 stroke | M2 |

---

### 9. 浮层族

#### 结论

- 五个浮层各有归属：`Tooltip`（`tooltip.rs:40`）、`HoverCard`（`hover_card.rs:19`）、`Popover`（`popover.rs:108`）、`Notification`（`notification.rs:114`）、`Sheet`（`sheet.rs:58`），另有 `Command`（`command/command.rs:60`）做命令面板。
- **Tooltip** 是"文字 + 可选快捷键 + 可选 action"：`Tooltip::new(text)`（`49`）、`.action(&dyn Action, Option<&str>)`（`75`）、`.key_binding(Option<Kbd>)`（`87`）；挂到元素上用 `.tooltip(...)` 或 `ComponentTooltip::apply(el)`（`284-286`）。Qraft 的全局 title 层（`global-title-tooltip`）应映射为**自研 tooltip overlay**（`root.rs:622-697` 那一套 press/hover 状态机）而不是 Radix 的 `title` 属性模拟。
- **HoverCard** 才有 `open_delay/close_delay`（`hover_card.rs:96,102`）；Tooltip 的延迟由 `Root` 层的 press listener 控制。**延迟敏感的这一档踩过坑**：GPUI `background_executor().timer` 在 UI 忙时晚数百毫秒（Argus AGENTS.md 第 7 条），悬停卡片要用原生定时器。
- **Popover** 是唯一带完整定位系统的：`anchor(Anchor)`（`162`）、`offset(Pixels)`（`169`）、`arrow(bool)`（`177`）、`open/default_open`（`215/205`）、`on_open_change`（`225`）、`trigger/trigger_style`（`189/238`）、`overlay_closable`（`244`）、`track_focus(&FocusHandle)`（`279`）。
- **Notification/Toast** 走 `WindowExt::push_notification(note, cx)`（`window_ext.rs:118`）+ `Notification::{info,success,warning,error,title,autohide,placement,delivery,action,on_click,on_close}`（`notification.rs:203-347`）。`delivery(NotificationDelivery)`（`297`）可只上系统通知（`.system()` `306`）/系统+应用内（`316`）。
- **Sheet** 是侧边抽屉：`Sheet::new(window, cx)`（`sheet.rs:75`）+ `.title/.footer/.size(DefiniteLength)/.resizable/.overlay/.overlay_closable/.on_close`（`93-129`）；`open_sheet_at(placement, cx, build)`（`window_ext.rs:30`）指定左右。Qraft 的"历史面板"适合 Sheet（`App.tsx:526-528` 现在是 view）。
- **投影惯例**：菜单/下拉/悬浮提示/通知用背景+边框分层、**显式关投影**；对话框保留遮罩+投影（Argus `docs/design/window.md`）。组件库默认与这条相反（Popover/Tooltip 都带 shadow，`popover.rs:101`/`tooltip.rs:125`），要逐个关：Popover 用 `appearance(false)`，Tooltip 需 `.shadow(vec![])` 覆盖（**待验证** Tooltip 是否吃 Styled::shadow，`tooltip.rs:93 impl Styled`）。
- 关投影的动机是**渲染环境兼容**：部分 NVIDIA 设备在半透明页面上画浮层投影会出现亮色光晕（Argus `window.md` 记录：RTX 4080 SUPER、4K、150%、HDR 关）。Qraft 若放弃 Mica/透明底，这条可放宽为"视觉统一"。
- **动画**：菜单/子菜单关闭直接消失、无退场动画；下拉 167ms 减速展开 / 83ms 匀速收起（Argus `window.md`）。GPUI 侧对应 `dialog::entrance`（`dialog/entrance.rs`）与 `popover` 的 delta 曲线（`popover.rs:55-64` 注释解释为何阴影也要随动画）。

#### 映射表

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| Tooltip | `apps/desktop-tauri/src/components/ui/tooltip.tsx:35` | `Tooltip::new(text)` `tooltip.rs:49`、`.action().key_binding()` `75,87` | 组件库默认 `.shadow_md()`（`125`），Argus 要关投影得覆盖 | M2 |
| 全局 title 层 | `apps/desktop-tauri/src/components/ui/global-title-tooltip.tsx`（`main.tsx` 挂载） | 自研 overlay：`root.rs:622-697`（tooltip_overlay / press_tooltip_trigger） | Radix 的 title 接管不存在，要自己实现 hover 状态机 | M2 |
| HoverCard | 无 | `HoverCard::new(id)` `hover_card.rs:42`、`.open_delay/close_delay(Duration)` `96,102` | 延迟用原生定时器（Argus AGENTS.md 坑 7） | M3 |
| Popover | `apps/desktop-tauri/src/components/ui/popover.tsx:29` | `Popover::new(id)` `popover.rs:108`、`.anchor/.offset/.arrow` `162,169,177` | 默认带 ring+shadow，关投影用 `.appearance(false)`（`270`） | M2 |
| Popover 受控 | `open/onOpenChange` | `.open(bool)` `.on_open_change(f)` `popover.rs:215,225` | `default_open`（`205`）是非受控版，Qraft 用受控 | M2 |
| Popover 焦点 | Radix 内建 | `.track_focus(&FocusHandle)` `popover.rs:279` | 不设则关闭后焦点不回原位 | M2 |
| 遮罩点击关闭 | Radix DismissableLayer | `.overlay_closable(bool)` `popover.rs:244` | 与 Tooltip 的 click-through 语义不同 | M2 |
| Toast | `apps/desktop-tauri/src/components/ui/sonner.tsx:86`（`App.tsx:564`） | `WindowExt::push_notification` `window_ext.rs:118`；`Notification::with_type/.title/.autohide` `notification.rs:264,250,321` | `Notification::info/success/warning/error`（`203-224`）四档直接映射 | M2 |
| Toast 去重 | 同一 key 覆盖 | `.id1::<T>(key)` `notification.rs:242` | 用 `id1` 避免重复堆叠 | M2 |
| 系统通知 | 无 | `.system()` `.in_app_and_system()` `.delivery(..)` `notification.rs:306,316,297` | 长时间任务完成时可用；需平台通知权限（**待验证** Windows 行为） | M8 |
| 通知清理 | `toast.dismiss()` | `.dismiss(window,cx)` `notification.rs:357`、`clear_notifications` `window_ext.rs:128` | 退出/切工具清场 | M2 |
| Sheet | `HistoryPanel`（view 切换，`App.tsx:526-528`） | `Sheet::new` `sheet.rs:75`、`open_sheet_at(Placement, cx, build)` `window_ext.rs:30` | 右侧 320–400px；`.size(DefiniteLength)`（`105`） | M2 |
| CommandPalette | `apps/desktop-tauri/src/components/CommandPalette.tsx` | `Command::new(&Entity<CommandState>)` `command/command.rs:75`；`.items/.group/.searchable/.on_confirm/.on_cancel` `97,104,116,169,180` | `CommandState` 构造行号**待验证**（`command/state.rs`） | M2 |
| 搜索面板 | `apps/desktop-tauri/src/components/SearchDialog.tsx` | 同 Command 或 dialog+Input | 交互不同（搜索=结果列表+跳转） | M2 |
| 剪贴板探测条 | `apps/desktop-tauri/src/components/layout/ClipboardDetectBar.tsx` | `Notification` 或顶部 `div` 常驻条 | 现在是 main 内一行（`App.tsx:505`），不是浮层 | M2 |
| 浮层投影惯例 | `globals.css`（`shadow-*` 已默认关闭） | Popover `appearance(false)`；Tooltip 需覆盖 `.shadow_md()` `tooltip.rs:125` | 逐个关，没有全局开关（`ThemeConfig.shadow` 是给 Button/Input 的，`schema.rs:79`） | M2 |

---

### 10. 布局与尺寸

#### 结论

- 布局是 `div()` 的 flex 族 + `px()/pct()/rems()` 数值：`flex`、`flex_row`、`flex_col`、`items_center`、`justify_between`、`gap_1`、`p_3`、`size_full`、`h(px(32.))`、`w(pct(100.))`。**没有 className，没有 `cn()`**——所有条件样式靠 `if` 分支或 `.map()`（`title_bar.rs:392-403` 的写法）。
- 关键尺寸直接写字面量：32px 标题栏（Qraft）、224/56px 侧栏（`Sidebar.tsx:402` 的 `w-56`、`:338` 的 `w-14`）、46×32 窗控（`globals.css:2029-2041`）。建议建 `const SIDEBAR_W: f32 = 224.; const SIDEBAR_COLLAPSED: f32 = 56.; const TITLEBAR_H: f32 = 32.;` 集中在 `layout/dims.rs`。
- 三栏骨架：`div().flex().flex_col().size_full()` → 标题栏 `flex_shrink_0` → `div().flex().flex_1().min_h_0()` → 侧栏 `flex_shrink_0` + 主区 `flex_1().min_w_0()`。**`min_h_0`/`min_w_0` 必须带**，否则长内容撑破（Qraft CSS 同款 `min-h-0`/`min-w-0`，`App.tsx:500,502,510-528`）。
- 页面保活：Qraft 用 `display:none` 保留四个页面的 DOM/state（`App.tsx:506-528`）。GPUI 对应做法是把每个页面做成 Entity 常驻、只在渲染树里 `if view == X { child }` 挂一个——Entity 不 drop 状态就不丢。**没有 `display:none`**。
- 分栏：`h_resizable(id)` / `v_resizable(id)`（`resizable.rs:29,34`）+ `ResizablePanelGroup`（`lib.rs:114` 导出）。Qraft 的 `ResizablePanelGroup`（`ui/resizable.tsx:98`）语义一致，注意组件库的尺寸单位与默认 min 值。
- 滚动：`overflow_y_scroll()` + `ScrollHandle`；`component::scroll::scrollable` 提供样式化滚动条。**溢出内边距会被算成可滚动范围**（Argus AGENTS.md 坑 5），需要边界时读 `ScrollHandle::bounds()`。
- Sidebar：`Sidebar::new(id)`（`sidebar/mod.rs:250`）+ `.side(Side)`（`266`）+ `.collapsible(SidebarCollapsible)`（`276`）+ `.collapsed(bool)`（`282`）+ `.header/.footer/.child/.children`（`288-306`）；折叠按钮 `SidebarToggleButton`（`314`）+ `.on_click`（`356`）。Qraft 的 224↔56 切换用 `.collapsed(bool)` 驱动，宽度差异由内容自己定（组件库不强制 56）。
- Tab 条：`TabBar::new(id)`（`tab/tab_bar.rs:68`）、`.max_width(Pixels)`（`133`）、`.track_scroll(&ScrollHandle)`（`143`）；工具配置栏的分段控件用 `TabBar::segmented()`（`107`）+ `Tab::new().label(..)`（`tab/tab.rs:623,628`）。
- `grid_layout` / `dock` 模块存在（`gpui-component/src/lib.rs:51,48`），但 Qraft 是纯 flex 布局，不需要。

#### 映射表

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| 根容器 | `App.tsx:498`（`flex h-screen w-screen flex-col overflow-hidden`） | `div().flex().flex_col().size_full().overflow_hidden()` | `h-screen/w-screen` → `size_full()` | M1 |
| 三栏 | `App.tsx:500-502` | `div().flex().flex_1().min_h_0()` + 侧栏 `.flex_shrink_0()` + main `.flex_1().min_w_0()` | `min_h_0/min_w_0` 不可省 | M1 |
| 标题栏占位 | `Titlebar.tsx:56`（`flex-shrink-0`） | `.h(px(32.)).flex_shrink_0()` | 高度常量集中定义 | M1 |
| 侧栏展开 | `Sidebar.tsx:402`（`w-56` = 224px） | `.w(px(224.))` + `Sidebar::collapsed(false)`（`sidebar/mod.rs:282`） | 组件库不强制宽度，宽度由容器给 | M1 |
| 侧栏折叠 | `Sidebar.tsx:338`（`w-14` = 56px） | `.w(px(56.))` + `Sidebar::collapsed(true)` | 折叠态只留图标，`.gap_1().py_2()` 对齐 `globals.css` | M1 |
| 折叠按钮 | `Sidebar.tsx:343`（汉堡） | `SidebarToggleButton::new().side(Side::Left).on_click(f)` `sidebar/mod.rs:323,335,356` | 或用自绘 Icon 按钮 | M1 |
| 页面保活 | `App.tsx:506-528`（`display:none` + `cn(...,'hidden')`） | Entity 常驻 + 条件挂载 | GPUI 无 display:none，靠 Entity 生命周期保状态 | M1 |
| 分栏 | `ui/resizable.tsx:98`、`ResizablePanel defaultSize` | `h_resizable(id)` / `v_resizable(id)` `resizable.rs:29,34` | 面板尺寸/最小尺寸配置 API **待验证**（`rg -n "impl ResizablePanelGroup" gpui-base-0.11.0/src/resizable*`） | M3 |
| 滚动区 | `ui/scroll-area.tsx:136`、`.overflow-auto` | `overflow_y_scroll()` + `ScrollHandle`；`scroll/scrollable.rs` | 溢出内边距会被算进滚动范围（Argus AGENTS.md 坑 5） | M1 |
| 空态居中 | `Base64Codec.tsx` dropzone（双向居中契约） | 容器 `.flex_1().min_h_0()` + 内容 `.flex().items_center().justify_center().size_full()` | 必须 `size_full` + `justify_center`，否则只水平居中 | M3 |
| 工具标题栏 | `flex h-[26px] ... px-2`（AGENTS.md 主区契约） | `.h(px(26.)).flex().items_center().justify_between().px(px(8.))` | 26px 这类小数高度直接 `px(26.)` | M3 |
| 配置栏 caption 列 | `ConfigRow` 96px 定宽 | `.w(px(96.)).flex_shrink_0()` | 96px 是产品契约，写进常量 | M3 |
| 分段控件 | `Tabs/TabsList h-7 w-fit`（AGENTS.md） | `TabBar::segmented()` `tab/tab_bar.rs:107` + `.max_width()` `133` | `w-fit` 无对应，用 `flex_shrink_0` 或 `.w_auto()` | M1 |
| 表格 | `ui/table.tsx:94` | `component::table`（`lib.rs:91` 声明） | 虚拟滚动用 `VirtualList`（`lib.rs:122`） | M4 |
| 窗口最小尺寸 | `tauri.conf.json` | `WindowOptions::window_min_size` `platform.rs:2762`（`Size<Pixels>`） | 640×480 沿用（Argus window.md 同值） | M0 |
| 百分比 | `h-full w-full` | `pct(100.)` / `.size_full()` | `pct()` 在 `Bounds` 语义外不支持嵌套百分比参考父级（**待验证**） | M1 |

---

### 11. 多窗口 / popout / 窗口状态 / DPI

#### 结论

- 每个窗口独立 `open_window`（`lib.rs:181`），独立 Root、独立对话框栈、独立主题响应。跨窗口共享状态只能靠 **Entity + 事件** 或后台任务/通道，没有 React 的 context/store 自动穿透。
- 推荐模型：`AppState` 做成 `Entity<QraftGlobal>`（持有 favorites/recents/theme 等），各窗口持有 `Entity<QraftGlobal>` 的克隆 + `cx.subscribe`；`WeakEntity`（见 §2 概念）用于回调里避免循环引用。
- 窗口 bounds 持久化：`WindowOptions::window_bounds: Option<WindowBounds>`（`platform.rs:2695`，`Some(WindowBounds)` 会同时给出状态和 restore 尺寸）；读回当前用 `window.bounds()`（**待验证**行号：`rg -n "pub fn bounds\(" gpui-pre-0.3.14/src/window.rs`）；写盘沿用 Tauri 版 `.window-state.json` 的 JSON 结构与路径（`crates/qraft-tauri/src/lib.rs:147-152`、`qraft-runtime/src/paths.rs:104-108`）。
- popout 六个窗口（`SHELL-###`）：每个都要自己的 `WindowOptions`（尺寸来自 `CatalogEntry.popoutSize`，缺省 900×640）+ `TitleBar::window_options()`；**不要**共用主窗口的方案常量。
- DPI：`Window::scale_factor()`（`window.rs:3494`）；逻辑像素单位就是 `Pixels`，布局写逻辑像素即可，不需要手动乘 scale。截图核对 100%/200% 时比对的是**逻辑布局**是否一致（位置/尺寸），不是物理像素。
- `WindowOptions::display_id`（`platform.rs:2753`）把窗口开在指定显示器；多显示器 popout 要传当前主窗口所在 display，否则会跳到主屏。
- macOS 原生 tab 分组：`tabbing_identifier`（`platform.rs:2772`）；Qraft 不需要（popout 是独立窗口）。
- 100%/200% 截图核对方法：`WindowKind::PopUp` 有 **7px 不可见边框**（Argus AGENTS.md 坑 3），必须按客户区算尺寸；验证时用 `window.bounds()` + `window.scale_factor()` 双读，或直接用 Argus `tools/window-probe`（`docs/development/gpui/verification.md`）抓图，不要用系统截图工具按窗口矩形裁。

#### 映射表

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| popout 开窗 | `apps/desktop-tauri/src/lib/popout-window.tsx`（Tauri WebviewWindow） | `gpui_kit::open_window(options, cx, build)` `lib.rs:181` | 每窗口一套 Root/对话框栈 | M2 |
| 窗口尺寸 | `CatalogEntry.popoutSize`（900×640 缺省，AGENTS.md） | `WindowOptions::window_bounds` `platform.rs:2695` | `WindowBounds` 带状态（maximized 等）与恢复尺寸 | M2 |
| 窗口标题 | `popout-window.tsx` 设 title | `TitlebarOptions::title: Option<SharedString>` `platform.rs:2915-2917` | 自绘标题栏时不显示系统 title，仍建议设（任务栏用） | M2 |
| 窗口分组 | — | `app_id: Option<String>` `platform.rs:2759` | Linux 任务栏分组；macOS 忽略 | M2 |
| 指定显示器 | — | `display_id: Option<DisplayId>` `platform.rs:2753` | 不传会用活动窗口的显示器（`2751-2753` 注释） | M2 |
| bounds 持久化 | `crates/qraft-tauri/src/shell/window_state.rs` | `window.bounds()`（**待验证** `window.rs`）+ `window_bounds` | 沿用既有 JSON 契约（AGENTS.md 已发布数据契约） | M2 |
| 跨窗状态 | zustand 全局 store | `Entity<AppState>` + `cx.subscribe` + `WeakEntity` | 无自动穿透；改主题要 `Theme::change` 刷新全部窗口（`theme/mod.rs:408-418`） | M2 |
| 跨窗事件 | `emit`/`listen`（Tauri event） | `cx.emit(...)` / `cx.subscribe`（gpui EventEmitter） | 类型化事件，不用字符串 topic | M2 |
| 单实例 | `tauri-plugin-single-instance` | 平台层（`gpui_platform`） | **待验证**：gpui-pre 是否提供单实例；否则自己在 main 加锁 | M8 |
| DPI | CSS 逻辑像素 | `Window::scale_factor()` `window.rs:3494` | 布局用逻辑像素，不要乘 scale | M1 |
| 客户区 vs 窗口矩形 | `window.innerSize()` | `window.bounds()` + 平台 7px 边框（Argus AGENTS.md 坑 3） | `WindowKind::PopUp` 尺寸要扣 14px | M9 |
| 截图核对 | 无 | `tools/window-probe` + `compare-shots.mjs`（Argus `docs/development/gpui/verification.md`） | 用 `settle`（无待绘制帧+连续三次 16ms）判空闲，别 sleep | M9 |
| 最大化/还原 | `useMaximized()`（`window-controls.tsx`） | `Window::zoom_window()` `window.rs:3385`、`is_maximized()`（**待验证**） | 图标切换要监听窗口状态变化 | M1 |
| 全屏 | F11 | `Window::toggle_fullscreen()` `window.rs:7180` | 全屏时标题栏 `ps(rems(0.75))` 特例（`title_bar.rs:472-478`） | M1 |

---

### 12. 无头 UI 测试

#### 结论

- 测试宏用 `#[gpui_kit::test]`（`gpui-kit-0.11.0/src/lib.rs:124-128`，`pub mod test` 需 `test-support` feature）；**不要** `use super::*`——glob 会把 GPUI 的 `test` 宏拖进来遮蔽标准 `#[test]`，报错 "recursion limit reached while expanding `#[test]`"，改逐项导入（Argus AGENTS.md 坑 1，`lib.rs:98-99` 注释同义）。
- 测试入口形态：`#[gpui_kit::test] fn t(cx: &mut TestAppContext)`，窗口用 `cx.add_window(...)` 或 `cx.update(|window, cx| ...)`（**待验证**精确签名：`rg -n "impl TestAppContext" -A40 ~/.cargo/registry/src/index.crates.io-*/gpui-pre-0.3.14/src/test_context.rs`；组件库自测可参考 `title_bar.rs:500-511` 的 import 组合）。
- 断言分四层：状态（Entity 读值）、焦点（`window.focused(cx)`）、布局几何（元素 bounds，用 `canvas().absolute().inset_0()` 当锚点而不是 `on_prepaint` 探针——Argus AGENTS.md 坑 6）、颜色（读 `Theme::global(cx).colors.*`，不要截图比色）。
- 组件库自带 `test_support()` 标记（如 `title_bar.rs:238` 的 `.test_support()`），配合 Argus 的 `TestSupportExt`（`lib.rs:215`）可做 fluent 观察；非 test 构建 inert。
- 拖拽模拟：Argus 的 `drag` 简写 = 悬停+按下+分步移动+松开（`verification.md`）；GPUI 测试里对应多次 `simulate_mouse_move`（**待验证**方法名）。
- 定时器：测试里 `cx.background_executor().timer(..)` 要走 `cx.advance_time`/`run_until_parked`（**待验证** API 名）；敏感延迟别在测试里用真实 sleep。
- 游戏规则：**布局几何断言优先于视觉快照**。Qraft 的 32px/224px/56px/46×32 全部可以写成纯几何断言，比截图稳。
- CI：`cargo test -p qraft-gpui --features test-support`；主题生成物的 golden 断言也放在这一层（§4）。

#### 映射表

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| 测试宏 | `vitest`（`*.test.tsx` 共置） | `#[gpui_kit::test]` `gpui-kit-0.11.0/src/lib.rs:127-128` | 逐项 import，禁 `use super::*`（`lib.rs:98-99`） | M0 |
| 测试上下文 | `@testing-library/react` `render()` | `TestAppContext`（`gpui-pre/src/test_context.rs`，行号**待验证**） | 一个 test 一个 app 上下文 | M0 |
| 挂窗口 | `render(<App/>)` | `cx.add_window(\|window, cx\| ...)`（**待验证**） | 参考 `title_bar.rs:500-511` 的测试模块 import | M0 |
| 点击 | `fireEvent.click` | `cx.simulate_click(..)`（**待验证**方法名） | 组件库大量 `.on_click` 断言靠它 | M2 |
| 键盘 | `fireEvent.keyDown` | `cx.simulate_keystrokes(..)` / `cx.dispatch_action(..)`（**待验证**） | 快捷键测试直接 dispatch action，绕开键盘层 | M2 |
| IME/文本输入 | `fireEvent.change` | `state.set_value(...)` 或 simulate 输入（**待验证**） | 组合态难测，优先测 value 变化 | M5 |
| 焦点断言 | `document.activeElement` | `window.focused(cx) == Some(handle)`（`root.rs:400` 用法） | 对话框关闭还焦点必测 | M2 |
| 布局几何 | `getBoundingClientRect()` | 元素 bounds（`canvas().absolute().inset_0()` 锚点，Argus AGENTS.md 坑 6） | 断言 32/224/56/46×32 | M1 |
| 颜色断言 | `getComputedStyle` | `Theme::global(cx).colors.{background,title_bar,sidebar}` | 比 token 值不比像素 | M0 |
| 主题生成物 | 无 | `tokens.golden.json` 对比（§4） | CI `--check` | M0 |
| 溢出/滚动 | jsdom 无语义 | `ScrollHandle::bounds()`（Argus AGENTS.md 坑 5） | 别用 `absolute().inset_0()` 探针放滚动容器里 | M3 |
| 空闲判定 | `await waitFor` | `settle`（`verification.md`） | 无待绘制帧 + 连续三次 16ms | M9 |
| 截图探针 | Playwright（无） | `tools/window-probe`（Argus） | `WindowKind::PopUp` 扣 7px 边框（坑 3） | M9 |

#### 测试骨架

```rust
#[cfg(test)]
mod tests {
    // 逐项导入（Argus AGENTS.md 坑 1：不要 use super::*）
    use super::{Qraft, TITLEBAR_H, SIDEBAR_W, SIDEBAR_COLLAPSED};
    use gpui::{px, TestAppContext};          // 精确路径待验证
    use gpui_kit::component::title_bar::TITLE_BAR_HEIGHT;

    #[gpui_kit::test]
    fn titlebar_is_32px_and_sidebar_is_224(cx: &mut TestAppContext) {
        let window = cx.add_window(|window, cx| cx.new(|cx| Qraft::new(window, cx))); // 待验证
        // 断言 1：标题栏高度 == 32（不是组件库的 TITLE_BAR_HEIGHT）
        // 断言 2：展开侧栏宽度 == 224、折叠 == 56
        // 断言 3：窗控区宽度之和 == 46 * 3
        let _ = (window, TITLE_BAR_HEIGHT, TITLEBAR_H, SIDEBAR_W, SIDEBAR_COLLAPSED, px(0.));
    }
}
```

---

### 13. 坑清单（每条注明来源）

| # | 坑 | 现象 / 后果 | 规避 | 来源 |
| --- | --- | --- | --- | --- |
| 1 | `#[gpui::test]` 被 glob 导入遮蔽标准 `#[test]` | 报 "recursion limit reached while expanding `#[test]`" | 测试模块逐项导入；`Duration` 写全路径 `std::time::Duration` | Argus AGENTS.md 坑 1；`gpui-kit lib.rs:98-99` 同义 |
| 2 | 一个元素只能设一次 hover 样式 | 开发构建断言 "hover style already set"，实例中止 | 合并成一次 `.hover(...)`，内部分支判断 | Argus AGENTS.md 坑 2 |
| 3 | `WindowKind::PopUp` 四周各 7px 不可见边框 | 按窗口矩形算尺寸 → 可见内容窄 14px、底部被裁 | 按客户区算；验证时扣 14px | Argus AGENTS.md 坑 3 |
| 4 | `img()` 百分比宽度按图片比例取高 | 撑破固定高度方框 | 给绝对宽高，不用 `w_full()` | Argus AGENTS.md 坑 4 |
| 5 | `overflow_y_scroll` 里放 `absolute().inset_0()` 探针 | 末尾内边距被算成溢出，出现不存在的滚动范围 | 边界读 `ScrollHandle::bounds()` | Argus AGENTS.md 坑 5 |
| 6 | `on_prepaint` 探针是文字流后的绝对子元素 | 量出的边界比元素低一个行高 | 测试锚点改 `canvas().absolute().inset_0()` | Argus AGENTS.md 坑 6 |
| 7 | `background_executor().timer` 晚数百毫秒 | 悬停卡片/提示/通知延迟不准 | 延迟敏感用原生 `SetTimer` | Argus AGENTS.md 坑 7 |
| 8 | 未缓存的视图不会刷新内部缓存视图 | 主题/数据变了但子视图不重绘 | `ViewElement::following` | Argus AGENTS.md 坑 8 |
| 9 | **对话框 builder 是 render 闭包** | 在 builder 里 `cx.new(InputState)` → 每次重建丢编辑状态/光标 | open 前建 Entity，builder 只捕获 | `window_ext.rs:40-56` |
| 10 | `open_dialog` 会先抢焦点 | 无条件在 builder 里 set focus → 抢走嵌套对话框焦点 | 只在首次 build 设，带 per-opening guard | `window_ext.rs:52-56` |
| 11 | 组件库标题栏高度写死 34px | 想改 32 改不动 | 自绘标题栏，只借 `WindowControlArea` + 配色 | `title_bar.rs:20,382-407` |
| 12 | 组件库注释说窗控 35px、代码是 34px | 按注释算布局会错 1px | 以代码为准 | `title_bar.rs:111-114` vs `:252` |
| 13 | Popover 默认阴影不可关（`pub(crate)`） | 与"菜单关投影"视觉规范冲突（NVIDIA 光晕） | `.appearance(false)` 自绘面板 | `popover.rs:101,270`；`styled.rs:59`；`menu/dropdown_menu.rs:112-113` |
| 14 | Tooltip 默认 `.shadow_md()` | 同上 | 覆盖 `.shadow(...)`（待验证是否对 Tooltip 生效） | `tooltip.rs:125` |
| 15 | 半透明 surface 会被自己的阴影染色 | 菜单边缘发暗 | `surface` 用不透明色 | Argus `theme.rs:227-232` |
| 16 | `color-mix()`/`oklch()` 无 GPUI 对应 | 主题色算不出来 | 生成期转 sRGB → `Hsla` | 本文件 §4（`gpui-pre/src/color.rs` 无 oklch，**待验证**） |
| 17 | `KeyBinding` context 名不匹配 | 快捷键静默不触发 | context 与 `.key_context("...")` 严格一致 | `app.rs:2839` + gpui keymap 语义（**待验证**） |
| 18 | `TabBar`/`Select` 尺寸参数类型不一致 | 编译错（`Pixels` vs `Length`/`DefiniteLength`） | 记牢：Select `menu_width` 收 `Length`（`select.rs:713`），Dialog `w()` 收 `Pixels`（`dialog/dialog.rs:517`），Sheet `size()` 收 `DefiniteLength`（`sheet.rs:105`） | 源码 |
| 19 | 输入框默认高度高于 `h-7` | 配置栏整行被撑高 2–4px | 一律显式 `.h(px(28.))` | `input/input.rs:353` + AGENTS.md 配置栏标准 |
| 20 | 组件库自带 rust-i18n | 菜单/对话框按钮文案停在英文 | 切语言时同步 `component::set_locale` | `gpui-component lib.rs:126,155-162` |
| 21 | macOS 双标题栏拖拽 | 双击最大化执行两次、标题栏点击延迟 | `app_owns_titlebar_drag: true` | `title_bar.rs:86-96` |
| 22 | 标题栏里嵌可聚焦控件 | 点击控件变成拖窗 | 控件按下时 `prevent_default`，标题栏侧 `should_move = !default_prevented()` | `title_bar.rs:419-433` |
| 23 | 拖窗后页面残留文本选区 | 选区跟随指针 | `on_mouse_down` 调 `GlobalState::suppress_text_selection(cx)` | `caption.rs:52-58` |
| 24 | 对话框开着时下层选区可被复制 | 安全性问题 | `open_dialog`/`close_dialog` 各调 `TextSelection::clear`（已内建） | `root.rs:423,468` |
| 25 | `open_window` 后忘了留 Entity | 无法广播/更新该窗口 | `open_window` 返回 `(handle, Entity)`，存进 `Vec` | `lib.rs:185-196` |
| 26 | 页面用 `display:none` 保活的思维 | GPUI 无 display:none | Entity 常驻 + 条件挂载 | `App.tsx:506-528` 对照 |
| 27 | a11y 文本 | 自行排版文字读屏读不到 / 重复读 | `window.report_a11y_text`；占位/测宽文字用 `with_a11y_text_hidden`；与相邻控件名重复的可见文字用 `Text::new_inaccessible` | Argus AGENTS.md |
| 28 | `plain()`/`plain_text()` 方框限制 | 不能挂监听/id/透明度 | 需要交互就用普通 `div()` | Argus AGENTS.md |
| 29 | 图标名随组件库版本改名 | 编译错（如 `history`、`trash-2`） | 只用组件库随附 Lucide 名称 | Argus AGENTS.md |
| 30 | 定时器精度导致"看不到的变化" | 截图/测试假绿 | 测试前先 `wait`（悬停/提示/通知/搜索都有延时） | Argus `verification.md` |

---

### 14. React → GPUI 组件映射总表（35 原语）

> 「自研补丁/注意点」列为空表示可直接映射。`UI-###` 台账 ID 由 01b 回填。

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| Button | `apps/desktop-tauri/src/components/ui/button.tsx:53` | `component::button::Button`（`gpui-component/src/button.rs`） | `.primary()/.label()/.icon()`；危险操作用 `ButtonVariant::Danger`（`dialog/dialog.rs:66` 引用） | M1 |
| ButtonGroup | `ui/button-group.tsx:128` | `component::button`（组容器**待验证**：`rg -n "ButtonGroup" gpui-component-0.11.0/src/button.rs`） | 无则用 `div().flex()` 包裹 | M3 |
| Input | `ui/input.tsx:22` | `input::Input` `input/input.rs:135` + `InputState` `gpui-base/src/input/input/mod.rs:10` | Entity 驱动；`.h(px(28.))` 覆盖默认高 | M1 |
| Textarea | `ui/textarea.tsx:21` | `input::Textarea` `input/textarea.rs:14` + `TextareaState`（`textarea/mod.rs:10`） | `set_auto_grow`（`13830`） | M1 |
| Select | `ui/select.tsx:142` | `select::Select` `select.rs:142` + `SelectState` `:127` | 需 `SearchableListDelegate` 实现 | M2 |
| Checkbox | `ui/checkbox.tsx:16` | `checkbox::Checkbox` `checkbox.rs:17` | `on_change` 收 `&bool` | M1 |
| Switch | `ui/switch.tsx:27` | `switch::Switch` `switch.rs:17` | 二选一语义禁用，用 TabBar 分段 | M1 |
| Label | `ui/label.tsx:19` | `component::label::Label`（`gpui-component/src/label.rs`） | 配置栏 caption 用 96px 容器 + Label | M1 |
| Separator | `ui/separator.tsx:24` | `component::separator`（`lib.rs:78` 声明） | — | M1 |
| Badge | `ui/badge.tsx:32` | `component::badge`（`lib.rs:33` 声明） | 状态徽标 | M1 |
| Alert | `ui/alert.tsx:54` | `component::alert`（`lib.rs:30` 声明） | 提示条 | M2 |
| Card | `ui/card.tsx:55` | `component::group_box`（`lib.rs:52`） | Card 语义用 group_box；**待验证** `card` 是否存在 | M1 |
| Accordion | `ui/accordion.tsx:54` | `component::accordion`（`lib.rs:29`） | 侧栏分类展开可用 | M3 |
| Tabs | `ui/tabs.tsx:55` | `tab::TabBar` `tab/tab_bar.rs:49` + `tab::Tab` `tab/tab.rs:535` | 分段用 `.segmented()`（`tab_bar.rs:107`） | M1 |
| Table | `ui/table.tsx:94` | `component::table`（`lib.rs:91`）+ `VirtualList`（`lib.rs:122`） | 历史面板 40+ 行必须虚拟滚动 | M4 |
| Tooltip | `ui/tooltip.tsx:35` | `tooltip::Tooltip` `tooltip.rs:40` | 默认阴影要覆盖（`125`） | M2 |
| Popover | `ui/popover.tsx:29` | `popover::Popover` `popover.rs:108` | `.track_focus` 必设（`279`） | M2 |
| Dialog | `ui/dialog.tsx:98` | `dialog::Dialog` `dialog/dialog.rs:323` + `WindowExt::open_dialog` `window_ext.rs:75` | builder 是 render closure | M2 |
| AlertDialog | `ui/alert-dialog.tsx:168` | `dialog::AlertDialog` + `WindowExt::open_alert_dialog` `window_ext.rs:101` | 破坏性确认 `.overlay_closable(false)`（`dialog.rs:545`） | M2 |
| DropdownMenu | `ui/dropdown-menu.tsx:169` | `menu::dropdown_menu::DropdownMenuPopover` `menu/dropdown_menu.rs:36` | 内部 `Popover::appearance(false)`（`112-113`） | M1 |
| ContextMenu | `ui/context-menu.tsx:171` | `menu::ContextMenu` `menu/context_menu.rs:57` + `PopupMenu` | 或系统原生菜单（Argus 做法） | M2 |
| Menubar | `ui/menubar.tsx:262` | `menu::app_menu_bar`（`menu/app_menu_bar.rs`，**待验证**用途）或自绘 `PopupMenu` 行 | 工具菜单栏自绘更可控 | M1 |
| Command | `ui/command.tsx:454` | `command::Command` `command/command.rs:60` + `CommandState`（`command/state.rs`） | `.on_confirm/.on_cancel` 接键盘 | M2 |
| ScrollArea | `ui/scroll-area.tsx:136` | `overflow_y_scroll()` + `ScrollHandle`；`scroll::scrollable` | 溢出内边距坑（§13 #5） | M1 |
| Resizable | `ui/resizable.tsx:98` | `resizable::{h_resizable, v_resizable}` `resizable.rs:29,34` | 面板 min/max API 待验证 | M3 |
| Progress | `ui/progress.tsx:23` | `component::progress`（`lib.rs:70`） | 长任务进度 | M2 |
| Breadcrumb | `ui/breadcrumb.tsx:116` | `component::breadcrumb`（`lib.rs:34`） | 工具分类路径 | M3 |
| Sonner(Toast) | `ui/sonner.tsx:86`（`App.tsx:564`） | `notification::Notification` `notification.rs:114` + `WindowExt::push_notification` `window_ext.rs:118` | `.id1` 去重（`notification.rs:242`） | M2 |
| ThemeModeToggle | `ui/theme-mode-toggle.tsx:42` | 自研：`Theme::change` `theme/mod.rs:408`、`sync_system_appearance` `:374` | 三态（亮/暗/跟随系统）自己维护 | M1 |
| 全局 title 层 | `ui/global-title-tooltip.tsx` + `main.tsx` 挂载 | 自研：`root.rs:622-697` tooltip overlay 状态机 | Radix title 接管要重写 | M2 |
| WindowControls | `ui/window-controls.tsx:93` | 自绘 + `WindowControlArea::{Min,Max,Close}` `window.rs:764` | 组件库 `WindowControls` 私有且 34px（`title_bar.rs:295`） | M1 |
| CodeEditor | `ui/code-editor.tsx:472`（Monaco） | `input::editor::Editor` + `EditorState`（`gpui-base/src/input/editor/mod.rs:105`） | 语法高亮走 `syntect`/tree-sitter feature（`gpui-kit Cargo.toml:74,84+`） | M5 |
| LineEditor | `ui/line-editor.tsx:62` | `input::Input` / `NumberInput` `input/number_input.rs:37` | 行号编辑器=Input+校验 | M3 |
| FontPicker | `ui/font-picker.tsx:102` | 自研：`SelectState` + 系统字体枚举 | 字体枚举要平台侧（**待验证**：`gpui_platform` 是否提供） | M2 |
| MonacoContextMenu | `ui/monaco-context-menu.tsx:194` | `menu::ContextMenu` + `PopupMenu` | 编辑器内优先用 Monaco 自己的菜单 | M5 |

---

### 附：待验证清单（M0 阶段逐条关闭）

| # | 待验证项 | 验证方法 |
| --- | --- | --- |
| V1 | `KeyBinding::new` 精确签名与行号 | ✅ 已核实：结构体在 `gpui-pre-0.3.14/src/keymap/binding.rs:10`（字段 `pub(crate)`）；`Keymap::new(Vec<KeyBinding>)` 在 `apps/desktop-tauri/src/keymap.rs:51`，动作绑定构造器 M0 探针确认 |
| V2 | `TestAppContext` / `add_window` / `simulate_click` / `simulate_keystrokes` 签名 | `rg -n "impl TestAppContext" -A60 .../gpui-pre-0.3.14/src/test_context.rs` |
| V3 | gpui 是否有 OKLCH 颜色类型 | ✅ 已核实：gpui-pre 无；gpui-component `theme/color.rs:149` 有 `oklch() -> Hsla` |
| V4 | `InputBaseState::set_value` 等写值 API | ✅ 已核实：`gpui-base-0.11.0/src/input/base/state.rs:1312` `pub fn set_value(...)` |
| V5 | `SearchInput` 是否存在 | `rg -n "pub struct" gpui-component-0.11.0/src/input/search.rs` |
| V6 | `ResizablePanelGroup` 面板尺寸/最小尺寸配置 | ✅ 部分：`gpui-base-0.11.0/src/resizable/panel.rs:38` `impl ResizablePanelGroup`（尺寸参数待读实现） |
| V7 | 窗口外观变化事件 API | `rg -n "on_appearance\|WindowAppearance" gpui-pre-0.3.14/src/window.rs` |
| V8 | `Window::bounds()` / `is_maximized()` 行号 | `rg -n "pub fn bounds\(|pub fn is_maximized" gpui-pre-0.3.14/src/window.rs` |
| V9 | local key context 的层级规则（局部优先全局） | `rg -n "key_context\|KeyContext" gpui-pre-0.3.14/src/keymap*.rs` |
| V10 | `Card` / `ButtonGroup` 是否在 gpui-component 中 | `ls gpui-component-0.11.0/src/{card,button}.rs` |
| V11 | 单实例应用支持 | `rg -n "single.instance\|SingleInstance" gpui-platform-*/src` |
| V12 | Tooltip 能否用 `.shadow(vec![])` 覆盖默认阴影 | 读 `tooltip.rs:93-130` 的 `impl Styled` 与 `.shadow_md()` 调用顺序 |


## 第二部分 数据与内容 API（表格 / 列表 / 树 / 代码编辑器 / diff / Markdown / 图像 / PDF / Office / 测量 / 滚动 / 拖拽 / 性能 / 无头测试）


> 本文件是 02 号迁移计划的分册，覆盖「表格 / 列表 / 树 / 编辑器 / diff / 富文本 / 图像 / PDF / Office / 拖拽 / 测试」十类数据展示与编辑能力。
> **证据基准**（2026-12-03 实读）：
> - GPUI 0.11 三包：`gpui-base-0.11.0`（基础类型/ARIA/文本引擎/输入态/plot/resizable/dock）、`gpui-pre-0.3.14`（渲染引擎：div/img/list/uniform_list/窗口/交互/文本系统/测试）、`gpui-component-0.11.0`（可用组件：table/input/text/tree/sidebar/diff/chart/highlighter）。
>   路径前缀 `~/.cargo/registry/src/index.crates.io-*/`，下文简写为 `base:` / `pre:` / `comp:`。
> - Argus 源：`C:\Develop\project\00_AI\Argus\src-gpui\src\frontend\`（下文简写 `argus:`）+ `Argus\src-gpui\AGENTS.md` + `Argus\docs\architecture\frontend.md`。
> - Qraft 源：`C:\Develop\project\00_AI\qraft\src\`（下文路径均相对仓库根）。
> **判定口径**：`重建` = 有能力但需自研模块；`直接替代` = 现成 API 语义对齐；`降级` = 功能缩水可接受；`砍掉` = 建议取舍。凡源码未逐行核对的 API 一律标注「待验证」并给验证命令。

---

### 1. 一页结论

#### 1.1 能力判定总览

| 域 | 结论 | 一句话依据 |
| --- | --- | --- |
| 表格（只读/虚拟/排序/选择/列宽） | **直接替代（80%）+ 重建（20%）** | `comp:table::{TableState,TableDelegate,DataTable}` 已提供列定义、行虚拟化、排序、行列/单元格选择、列宽调整与 fit；缺「粘性表头 + 单元格文本截断 + 内容测宽」的成品实现 |
| 虚拟列表（万级） | **直接替代** | `pre:elements/uniform_list.rs:22` 固定行高 + `base:virtual_list.rs:174` 变高测高，两档都齐 |
| 树 / 侧栏 | **重建（轻量）** | `base:tree.rs` 提供 `TreeItem/TreeEntry/TreeEvent` 扁平化模型，渲染组件在 `comp:tree.rs`；Qraft 的「懒加载目录树 + expandedDirs 持久化」不在 API 覆盖面内 |
| 代码编辑器 | **重建（最大缺口）** | GPUI 有完整 `EditorState`+`Editor`（行号/gutter/高亮/搜索/补全弹层），但 Monaco 的 LSP/多光标/折叠/minimap/命令面板需要逐项自研，见 §5 差距矩阵 |
| diff | **重建** | `comp:diff` 只读展示可用；Qraft 的「两侧可编辑 + 块级复制 + 可折叠 + 导出补丁」超出其能力 |
| Markdown 只读渲染 | **直接替代** | `base:text` 自带 markdown（crate `markdown 1.0.0`）解析 + `comp:text::TextView`（`compat.rs:40`），支持 `MarkdownExtensions` 扩展块 |
| Markdown 所见即所得编辑 | **降级** | 编辑接缝 `EditorSink` 是 `pub(crate)`（`base:text/editor_seam.rs:17`），外部无法接入编辑态 |
| Mermaid / KaTeX / HTML iframe | **砍掉 / 降级** | 无 JS 引擎、无 DOM、无内嵌 webview；只能预渲染 SVG/PNG 贴图 |
| 图片编解码 / 二维码 | **重建（Rust 侧）** | `img` 元素 + `RenderImage::new`（`pre:assets.rs:59`）；注册表已有 `image 0.25`、`qrcode 0.14.1`、`rqrr 0.7.1`、`resvg 0.45/0.46` |
| PDF | **重建（重）** | GPUI 无 PDF 能力；需 `pdfium-render` 或 mupdf 绑定，渲染/文本层/搜索/缩略图可做，标注编辑降级 |
| Office | **重建（只读）/ 砍掉（编辑）** | 注册表有 `calamine 0.26.1`（xlsx 只读）；docx 只读需自研或 docx-rs（版本待验证） |
| 拖放 | **直接替代 + 重建** | 内部拖拽 `on_drag`/`drop_listeners` 齐；OS 文件拖入由 `FileDropEvent`→内部 drag 自动翻译（`pre:window.rs:6175`） |
| 分栏 / Resizable | **直接替代** | `base:resizable/` + `comp:resizable`（具体 API 待验证，见 §11） |
| 无头测试 | **可用但需自建断言层** | `TestAppContext::build_with_text_system`（`test_context.rs:161`）可做真实文本几何断言；无可跨平台 GUI 视觉测试 |

#### 1.2 必须自研的模块（按工作量降序）

1. **代码编辑器壳层**：命令面板、多光标、折叠状态机、查找替换 UI、LSP 客户端、缩略图、编码/EOL/缩进切换、右键菜单分区（Qraft `CodeEditor` 40 个 props，见 §5.3）。
2. **PDF 渲染管线**：页面栅格化 → `RenderImage`、文本层命中测试、搜索、缩略图、表单。
3. **Office 渲染管线**：xlsx（calamine → 网格）、docx（zip+XML → 富文本流）、pptx（降级/砍）。
4. **diff 交互层**：两侧可编辑 + 块级复制/接受/导出补丁。
5. **Markdown 编辑态**：源码模式编辑器 + 预览分栏（WYSIWYG 降级）。
6. **图像/视频管线**：抽帧（需 ffmpeg sidecar）、GIF 编码、像素矩阵、EXIF。

#### 1.3 注定降级（需在迁移计划里显式接受）

| 项 | 降级后形态 |
| --- | --- |
| Monaco 语法高亮保真度 | syntect（`comp:highlighter/syntect_backend.rs`）或 tree-sitter 着色；与 TextMate 语义着色有差距 |
| Monaco diff 大文件性能 | 自研 `similar` 行对齐，10 万行需分块/异步 |
| PDF 标注编辑 | 只读渲染 + 文本选择，标注降级或砍 |
| Office 编辑 | 只读预览 |
| Mermaid/KaTeX | 构建期预渲染图（或直接砍） |
| 跨平台 GUI 自动化测试 | 无（只有 headless 断言），视觉回归靠截帧基线 |

---

### 2. 表格

#### 2.1 结论

GPUI 0.11 的表格是**「委托驱动 + 行虚拟化」**模型，语义与 Qraft 现在的「DOM `<table>` + 前端切片」不同，但覆盖面足以替代 `json_array_table` / `folder_analyzer` 的结果表。缺口集中在**单元格文本截断与测量缓存**、**粘性表头行为**、**按内容测宽**三点，Argus 的实现正好是这三点的一手参考（可直接抄范式，不能直接抄代码——它依赖 Argus 的主题与 locale）。

#### 2.2 `table::Table` / `DataTable` / `TableDelegate` API

| API | 源码位置 | 语义 |
| --- | --- | --- |
| `pub trait TableDelegate: Sized + 'static` | `comp:table/delegate.rs:16` | 行/列/表头/单元格渲染与行为的唯一扩展点 |
| `columns_count(&self, cx: &App) -> usize` | `comp:table/delegate.rs:18` | 列数 |
| `rows_count(&self, cx: &App) -> usize` | `comp:table/delegate.rs:21` | 总行数（虚拟化据此计算滚动高度） |
| `column(col_ix, cx) -> Column` | `comp:table/delegate.rs:26` | 列定义（见 `column.rs`） |
| `perform_sort(...)` | `comp:table/delegate.rs:29` | 点击表头排序回调（委托实现就地重排后 `refresh`） |
| `fit_column(...)` | `comp:table/delegate.rs:54` | 「按内容适配列宽」钩子 |
| `render_header` / `render_th` / `render_group_th` | `comp:table/delegate.rs:64 / 102 / 81` | 表头整体 / 单列 / 分组表头 |
| `render_tr` / `render_td` | `comp:table/delegate.rs:114 / 135` | 行外壳 / 单元格 |
| `group_headers() -> Option<Vec<Vec<ColumnGroup>>>` | `comp:table/delegate.rs:75` | 多级表头 |
| `cell_label` / `row_label -> Option<SharedString>` | `comp:table/delegate.rs:149 / 159` | **无障碍文本上报**（屏幕阅读器读单元格） |
| `cell_text(row, col) -> String` | `comp:table/delegate.rs:284` | 纯文本导出/复制（适合 Ctrl+C 复制表格） |
| `move_column(...)` | `comp:table/delegate.rs:176` | 列拖拽换位 |
| `render_empty` / `loading` / `render_loading` | `comp:table/delegate.rs:186 / 200 / 207` | 空态 / 加载态 |
| `has_more` / `load_more_threshold` / `load_more` | `comp:table/delegate.rs:219 / 228 / 238` | 无限滚动加载更多 |
| `render_last_empty_col` | `comp:table/delegate.rs:241` | 末列补齐（表格铺满宽度） |
| `visible_rows_changed(rows: &Range<usize>)` / `visible_columns_changed` | `comp:table/delegate.rs:258 / 272` | **可见范围变化回调**（按需加载/按需计算，万级数据的关键钩子） |
| `context_menu(...)` | `comp:table/delegate.rs:124` | 右键菜单（列头/单元格） |
| `pub struct TableState<D: TableDelegate>` | `comp:table/state.rs:215` | 状态容器（Entity） |
| `TableState::new(delegate, window, cx)` | `comp:table/state.rs:313` | 构造 |
| `delegate()` / `delegate_mut()` | `comp:table/state.rs:355 / 360` | 访问委托 |
| `loop_selection` / `sortable` / `col_resizable` / `col_movable` | `comp:table/state.rs:365 / 383 / 377 / 371` | 行为开关 |
| `row_selectable` / `col_selectable` / `cell_selectable` / `select_on_modifier_click` / `row_header` | `comp:table/state.rs:389 / 402 / 424 / 396 / 439` | 选择模式开关 |
| `selection() -> TableSelection` | `comp:table/state.rs:523` | 选择态（`TableSelection::{None,Row,Column,Cell}` 见 `state.rs:64-75`） |
| `selected_row` / `set_selected_row` / `selected_col` / `selected_cell` / `set_selection` / `clear_selection` | `comp:table/state.rs:539 / 547 / 598 / 632 / 675 / 685` | 选择读写 |
| `scroll_to_row` / `scroll_to_col` | `comp:table/state.rs:450 / 457` | 定位滚动 |
| `visible_range() -> &TableVisibleRange`（`.rows()`/`.cols()`） | `comp:table/state.rs:697`；`state.rs:138 / 143` | **当前可见行列范围**（虚拟化的可观测面，测试也用这个） |
| `headers(cx) -> Vec<String>` / `dump` / `dump_range` | `comp:table/state.rs:705 / 722 / 733` | 表头与整表导出（测试 golden 的天然入口） |
| `vertical_scroll_handle: UniformListScrollHandle` | `comp:table/state.rs:275` | 竖向滚动句柄（与 uniform_list 同型） |
| `col_width(col_ix) -> Option<Pixels>` / `fit_col(...)` | `comp:table/state.rs:1332 / 1344` | 列宽读取 / 自适应 |
| `impl Focusable for TableState<D>` / `EventEmitter<TableEvent>` | `comp:table/state.rs:2795 / 2803` | 键盘导航与事件 |
| `pub struct DataTable<D>` | `comp:table/data_table.rs:101` | 渲染元素（`RenderOnce`） |
| `DataTable::new(&Entity<TableState<D>>)` | `comp:table/data_table.rs:113` | 绑定状态 |
| `stripe` / `bordered` / `header_row_height` / `fixed_cols_border` | `comp:table/data_table.rs:129 / 143 / 154 / 165` | 外观（`header_row_height` 即粘性表头高度控制点） |
| `scrollbar_visible(vertical, horizontal)` / `scrollbar_mode` | `comp:table/data_table.rs:171 / 185` | 滚动条策略 |
| `pub struct Column` | `comp:table/column.rs:10` | 列定义 |
| `Column::width / resizable / movable / sortable / sort` | `comp:table/column.rs:159 / 185 / 191 / 110 / 102` | 列宽与排序绑定 |
| `enum ColumnSort` | `comp:table/column.rs:287` | 升/降序标记 |
| `ColumnGroup` | `comp:table/column.rs:56` | 多级表头分组 |
| ARIA 元素树（`Table` / `TableRow` / `TableCaption`；表头与单元格由宏 `table_part!`(:14) / `table_cell!`(:220) 生成） | `base:table.rs:69 / 162 / 285`；计数 `row_count:94` / `column_count:101` | 无障碍语义（`comp:table/table.rs:5-12` 直接包它） |
| 样式化轻表 `Table`/`TableHeader`/`TableBody` | `comp:table/table.rs:42 / 161 / 233` | 小数据量、无虚拟化时的组合式表格 |

**行虚拟化实现证据**：`comp:table/state.rs:19-20` 引入 `uniform_list` + `UniformListScrollHandle`；`:321` 初始化句柄；`:2215` 注释「Leaf row: apply the spacer virtualization pattern」；`:2112` 注释「Header leaf-column virtualization」→ **行与列均做虚拟化**，粘性表头由 state 内单独绘制头部实现（`header_row_height` 为其高度入口）。

**文本测量 / 截断**：GPUI 无链式 `truncate()`（grep `gpui-pre` 的 `Styled` 无此方法；`base:plot/label.rs:83` 有 `truncate_text_to_width` 可参考算法）。表格单元格文本需自研：`measure` + 省略号（Argus 的 `cell_text.rs:417 truncate()` 即此做法的成熟实现）。

#### 2.3 Argus 表格范式（可复用做法，不可直接搬代码）

| 范式 | Argus 位置 | 复用要点 |
| --- | --- | --- |
| 委托实现 | `argus:tables/delegate.rs:140`（`impl TableDelegate for NativeTable`） | 与 GPUI 原生 trait 同构，迁移时几乎 1:1 改写委托 |
| 行数虚拟化 | `argus:tables/delegate.rs:215 rows_count`；`AGENTS.md:18`（`uniform_list` 虚拟化 + 独立缓存区域 `RegionKind::HistoryTable`） | 只报总行数，渲染按 `visible_rows_changed` 拉取 |
| 排序 | `argus:tables/delegate.rs:221 perform_sort` | 排序在委托内做（含分组/固定行重排），不变更数据源顺序 |
| 表头 | `argus:tables/delegate.rs:419 render_th`；`argus:tables/header.rs:6 HeaderPayload / :15 HeaderDrag` | 表头自绘 + 拖拽换列；右端留 `HEADER_INSET` 对齐单元格（列宽错位的经典坑） |
| 单元格 | `argus:tables/delegate.rs:648 render_td`（右键记录 `context_column`）、`:663 render_tr`（选择/分组标题/固定行/双击折叠） | 右键命中列、行级状态机都在委托内闭包完成；`ClickEvent::click_count` 处理双击（含 3/4 次点击的折叠补偿） |
| 列语义 | `argus:tables/schema.rs:6 CellKind`、`:41 Track{Fixed,Flex,Fit,Fill}`、`:55 Field{key,label,kind,track,end}` | 列 = 语义种类 + 宽度轨道，天然支持「数字右对齐、末列填充」 |
| **按内容测宽** | `argus:tables/widths.rs:51 Natural / :70 AutoWidths / :81 Contents / :382 Share`（1158 行） | 万级表格的列宽自适应要缓存每列内容宽度分布，不能每帧测量 |
| **单元格文本缓存** | `argus:tables/cell_text.rs:210 CachedInlineText`、`:218 cached_inline_text`、`:383 cell_text`、`:417 truncate`；形状缓存 `:66 get` / `:94 insert` / `:112 clear` / `:123 release` | `TextLayout`/`shape` 缓存键 = 文本 + 字号 + 颜色 + 字体（`hsla_bits:18`、`length_sig:22`）；缩放后 `sync_metrics:56` 整体失效 |
| 缓存代际 | `AGENTS.md:10`（`cells::CellValues` 的 `StyleKey` + `value_gen`/`name_gen`/`style_epoch` 代际戳；离开表格页 `release_detached` 回收） | 主题/字号/语言/单位变化时用代际戳一次性失效，避免逐条比对 |
| 表格本体 | `argus:tables/body.rs:129 TableBody`（随父视图渲染、不自存状态，`AGENTS.md:19` 的 `ViewElement::following`） | 表格视图轻量化，状态放 `TableState`/上层 |
| 分组/悬浮 | `argus:tables/groups.rs:27 Tone / :60 Group / :261 Overlay / :280 GroupView` | 分组标题与吸顶覆盖层需独立绘制层（`AGENTS.md:65`：从框架顶部排版 `FromFrameTop`） |
| 悬停提示 | `AGENTS.md:17`（指针停 250ms 后通知表格重绘；`tips`） | 提示是「主动请求重绘」而非 hover 样式，避免每帧判定 |
| 滚动期绘制 | `AGENTS.md:13`（`ScrollHandle::gliding()` 期间自行请求隔离帧；`scrollbar::Scrollbar`） | 悬浮表头/定位行在平滑滚动时需逐帧对齐，且与测试 `scrollTrace` 一致 |

#### 2.4 Qraft 表格使用点映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力（源码位置） | 结论 | 实现要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| JSON 数组表格（排序 + 2000 行截断） | `apps/desktop-tauri/src/tools/JsonArrayTable.tsx:29`（`RENDER_LIMIT = 2000`）、`:36-37`（sortCol/sortDir）、`:61-66`（`sortTable` + `slice(0, RENDER_LIMIT)` 后直接渲染 DOM table） | `TableState`+`TableDelegate`（`comp:table/state.rs:215`、`delegate.rs:16`）；行虚拟化 `state.rs:2215` | **重建** | 删掉 2000 行截断，改为 `rows_count` 全量 + 虚拟化；排序走 `perform_sort`（`delegate.rs:29`）；列按 JSON key 动态生成 `Column`；超宽单元格按 `dense` 模式截断 + tooltip | M2 |
| 文件夹分析结果表 | `apps/desktop-tauri/src/tools/folder-analyzer/ScanResultsPanel.tsx:15`（shadcn `@/components/ui/table`）、`:81`（`scan-table-wrap` 滚动容器） | 同上；列宽 `column.rs:159`、`fit_col`（`state.rs:1344`） | **重建** | 结果行数可达十万级 → 必须虚拟化 + `visible_rows_changed`（`delegate.rs:258`）增量格式化文件大小 | M2 |
| Excel/CSV 数据网格 | `apps/desktop-tauri/src/tools/office/xlsxModel.ts`（工作表模型，经 `OfficeEditor.tsx` 渲染） | `TableState` 列/行选择（`state.rs:402/424`）、`ColumnSort`（`column.rs:287`） | **降级** | 只读网格（不做编辑/公式），列头 + 虚拟化；单元格宽高固定、文本截断 | M3 |
| 文本对比行表 | `apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:102` | 见 §6（专用 diff 组件） | 重建 | 不用通用表格，两栏同步滚动列表 | M3 |
| 历史 / 最近列表 | `apps/desktop-tauri/src/components/HistoryPanel.tsx:3`、`:23`（`useVirtualizer`）、`:26`（行高 56）、`:27`（`overscan: 8`） | `uniform_list`（`pre:elements/uniform_list.rs:22`） | 重建（见 §3） | 固定行高直接 uniform_list | M1 |
| IP 解析结果表 | —（Qraft 现状为多行文本/键值面板，非表格；若后续要表格化） | 同上 | 待定 | 不阻塞迁移 | M4 |
| 表格无障碍 | 无（DOM 天然可读） | `cell_label`/`row_label`（`delegate.rs:149/159`）+ `base:table.rs:69` ARIA | **重建** | 每个委托实现必须补 label，否则屏幕阅读器只读数字 | M2 |

---

### 3. 虚拟列表

#### 3.1 结论

万级数据有两条正路，二选一即可，无需自研：

- **固定行高 → `uniform_list`**（性能最好，滚动偏移可精确计算）；
- **变高行 → `base:virtual_list`**（带测高缓存，代价是滚动条位置会随测量漂移）。

`ScrollHandle` 是两者共用的「外部控制/观测」句柄。Qraft 现在用 `@tanstack/react-virtual`（3 处）都能一一对号。

#### 3.2 API 对照

| API | 源码位置 | 差异/用途 |
| --- | --- | --- |
| `pub fn uniform_list<R>(...)` | `pre:elements/uniform_list.rs:22` | 固定行高列表构造器；只渲染可见区间 |
| `pub struct UniformListScrollHandle(...)` | `pre:elements/uniform_list.rs:80` | uniform_list 专用滚动句柄（可 `scroll_to_item`） |
| `pub enum ScrollStrategy` | `pre:elements/uniform_list.rs:84` | 滚动定位策略（顶/中/底/最近边） |
| `pub struct ListState(...)` | `pre:elements/list.rs:54` | 高自由度列表状态（对齐方式、overlay） |
| `pub enum ListAlignment { Top, Bottom }` | `pre:elements/list.rs:149` | 聊天/日志类「贴底」与常规「贴顶」 |
| `pub enum ListSizingBehavior` | `pre:elements/list.rs:173` | 尺寸行为（`Size`/`Definite`，影响父容器测量） |
| `pub struct VirtualListScrollHandle` | `base:virtual_list.rs:42` | 变高列表句柄 |
| `VirtualListScrollHandle::new / base_handle / scroll_to_item(ix, strategy) / scroll_to_bottom` | `base:virtual_list.rs:89 / 102 / 107 / 123` | 与 `ScrollHandle` 互操作（`base_handle`） |
| `pub fn v_virtual_list / h_virtual_list / virtual_list` | `base:virtual_list.rs:139 / 160 / 174` | 逐项测量（带高度缓存），单项或自定义元素 |
| `pub struct VirtualList`；`track_scroll`；`with_sizing_behavior`；`with_item_to_measure_index` | `base:virtual_list.rs:216 / 240 / 247 / 253` | 元素式构造；可指定「测量锚点项」修正滚动条 |
| `ListSettings` 主题化配置 | `base:list_settings.rs`（文件存在，字段待验证） | 列表行距/密度的全局设置（是否含 overscan 待验证） |
| `pub struct ScrollHandle(Rc<RefCell<ScrollHandleState>>)` | `pre:elements/div.rs:4347` | 任意滚动容器的偏移读写/观测；`offset()`/`set_offset()` 等具体方法待验证（见 §附） |
| 滚动条绘制 `scrollbar::Scrollbar` / `ScrollBounce` | `base:scrollbar.rs` / `base:scroll_bounce.rs` | 滚动条与回弹（Argus `AGENTS.md:13` 用其 `gliding()`） |

**`uniform_list` vs `component::virtual_list` 一句话**：前者在渲染引擎层（`pre:`），零主题依赖、固定行高、最快；后者在基础组件层（`base:`/`comp:`），变高、可主题化、支持测量锚点。`comp:list` 是组合视觉 API（List/ListItem），**不是**虚拟化容器（是否内部复用 virtual_list 待验证）；要万级滚动一律用 `virtual_list`/`uniform_list`。

#### 3.3 滚动性能要点

1. 列表容器只 `overflow_y_scroll` + `track_scroll(&handle)`，不要在外层再包一层 `overflow`（双重滚动会让命中测试与 `ScrollHandle::offset` 不一致）。
2. 行内元素 `id` 必须稳定（列表重建时若 id 变化会丢滚动锚点），Argus 用 `div().id(("native-row", index))` 形式（`argus:tables/delegate.rs:750`）。
3. 变高列表（diff 行、markdown 段落）优先 `virtual_list` 而不是 `ListState`——后者的 overlay 语义更复杂。
4. 平滑滚动/悬浮吸顶场景：照 Argus `AGENTS.md:13`，在 `gliding()` 期间主动请求隔离帧，避免「滚动中悬浮层漂移一个设备像素」。

#### 3.4 Qraft 列表映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力（源码位置） | 结论 | 实现要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| 历史面板（固定 56px 行） | `apps/desktop-tauri/src/components/HistoryPanel.tsx:3`（`@tanstack/react-virtual`）、`:26`（`estimateSize: () => 56`）、`:27`（`overscan: 8`） | `uniform_list`（`pre:elements/uniform_list.rs:22`）+ `UniformListScrollHandle` | **直接替代** | 56px → `row_height`；overscan 用默认；分组标题用「非等高 hack → 改 `virtual_list`」 | M1 |
| 重复检测结果（固定 30px 行，万级） | `apps/desktop-tauri/src/tools/DuplicateDetector.tsx:20`、`:508`（注释：上万行仍流畅）、`:521`（`useVirtualizer`）、`:524`（`estimateSize: () => 30`） | `uniform_list` + 尺寸缓存（`cell_text` 范式） | **直接替代** | 30px 固定行 → uniform_list；行内高亮片段用 `Rope`/`SharedString` 预切片，禁止每帧重新 split | M2 |
| 文本对比结果列表 | `apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx`（Monaco diff 内部虚拟滚动） | `virtual_list`（`base:virtual_list.rs:174`） | **重建** | 见 §6：行高随换行变化 → 变高列表 + 行测量缓存 | M3 |
| 搜索/全局搜索列表 | `apps/desktop-tauri/src/lib/search-index.ts` 消费方（结果面板，待定位具体组件） | `uniform_list` / `virtual_list` | 直接替代 | 结果带高亮区间时按 `RangeHighlight` 复用文本布局（`base:text/range_highlight.rs`） | M2 |
| 文件树/侧栏列表 | `apps/desktop-tauri/src/tools/code-editor-workspace/FolderTreeSection.tsx:233`（递归 `renderChildren`） | 扁平化 + `uniform_list`（见 §4） | 重建 | 目录项固定行高，天然适合 uniform_list | M2 |

---

### 4. 树 / 侧栏 / 列表选择

#### 4.1 结论

GPUI 的树提供的是**「扁平化条目 + 深度」数据模型**（`TreeItem`/`TreeEntry`），不是 React 那种可组合的递归树；Qraft 的目录树是「懒加载 + 展开集合持久化」，两者需要一层 `flatten(visible_items)` 适配器。侧栏（`comp:sidebar`）是视觉壳，不负责持久化。

#### 4.2 API

| API | 源码位置 | 语义 |
| --- | --- | --- |
| `base::tree::init(cx)` | `base:tree.rs:21` | 注册主题/行为 |
| `pub struct TreeItem`；构造入口 | `base:tree.rs:42`；`:100` 处有一个 `new(id, label)`（归属类型待验证） | 节点（id + 标签，可带图标/禁用态，字段待验证） |
| `pub struct TreeEntry`；`TreeEntry::new(item, depth)` | `base:tree.rs:51`；`:57` | **扁平化后的可见行**（深度用于缩进） |
| `TreeEntry::item / depth / is_root / is_folder / is_expanded / is_disabled` | `base:tree.rs:62 / 67 / 72 / 77 / 82 / 87` | 渲染与交互判断 |
| `pub enum TreeEvent` | `base:tree.rs:94` | 展开/折叠/选中事件 |
| 树组件（渲染层） | `comp:tree.rs`（单文件，API 待验证） | 实际绘制与键盘导航 |
| 侧栏组件 | `comp:sidebar/`（目录，API 待验证） | 侧栏壳（标题/折叠/宽度） |
| 键盘焦点 | `impl Focusable for TableState<D>`（`comp:table/state.rs:2795`）为范式；`focus_handle` 系列在 `pre:interactive.rs` | 树/列表的方向键导航需自带 `FocusHandle` 与 `KeyBinding` |
| 点击计数 | `ClickEvent::click_count`（Argus 用法见 `argus:tables/delegate.rs:724-740`） | 双击折叠/展开分组（GPUI 不区分「双击」事件，靠计数） |

#### 4.3 Qraft 映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力（源码位置） | 结论 | 实现要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| 文件树（懒加载 + 展开集合持久化） | `apps/desktop-tauri/src/tools/code-editor-workspace/FolderTreeSection.tsx:49`（`expandedDirs`）、`:61`（`refreshKey` 清缓存）、`:167-175`（effect 按 expandedDirs 预取）、`:233-234`（`renderChildren(dirPath, depth)` 递归） | `TreeEntry` 扁平模型（`base:tree.rs:51-87`）+ `uniform_list` | **重建** | 自研 `flatten_tree(roots, expanded) -> Vec<TreeEntry>`；展开集合仍存 workspace store；预取由 `visible_rows_changed` 驱动（`comp:table/delegate.rs:258` 同款思路） | M2 |
| 编辑器左侧栏（工具/文件列表） | `apps/desktop-tauri/src/tools/code-editor-workspace/EditorLeftSidebar.tsx` | `comp:sidebar`（待验证）+ `uniform_list` | 重建（轻） | 侧栏只做布局壳，列表用列表组件 | M2 |
| 侧栏宽度拖拽 | `apps/desktop-tauri/src/tools/code-editor-workspace/SidebarResizeHandle.tsx` | `resizable`（§11） | 直接替代 | 见 §11 | M2 |
| 列表选择（多选/范围选） | Qraft 各列表内自管 `selectedId`/`Set` | `TableState::set_selection`（`state.rs:675`）+ `select_on_modifier_click`（`:396`）；列表层需自研 | 重建 | 选择态放上层 `Entity`，列表只读；Shift/Ctrl 语义在 `on_mouse_down` 里判 modifier | M2 |
| 目录拖拽移动 | `apps/desktop-tauri/src/tools/code-editor-workspace/fileOps.ts` / `TreeOperationDialogs.tsx` | `on_drag`（§12） | 重建 | 拖拽源 `on_drag` + 目标 `drop_listeners`，落点在行中缝/行内区分上下移 | M3 |

---

### 5. 代码编辑器（最大缺口）

#### 5.1 结论

GPUI 0.11 **有**一个可用的代码编辑器内核：`input::EditorState`（文本/选择/撤销/搜索/补全状态）+ `editor::Editor`（绘制元素，含行号 gutter、只读、上下文菜单、粘贴回调）+ `highlighter`（syntect 与 tree-sitter 两种后端）。它**没有**的是：Monaco 级的 LSP、多光标、折叠、minimap、命令面板、diff-editor 联动。

**判定**：Qraft 的 `CodeEditor` 组件契约可覆盖约 **70%**（只读查看 + 基础编辑 + 行号 + 搜索）；剩余 30% 必须自研，其中「多光标 / 折叠 / 查找替换 UI / LSP」是硬缺口。

#### 5.2 内核 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `EditorState`（文本、选择、undo、搜索、completion 状态机） | `comp:input/state.rs`（文件存在，导出见 `comp:input/mod.rs`） | 所有编辑状态的中心；`Editor` 只是渲染器 |
| `pub fn Editor::new(state: &Entity<EditorState>)` | `comp:input/editor.rs:41` | 构造 |
| `Editor::gutter_style(GutterStyle)` | `comp:input/editor.rs:63` | 行号 gutter 样式 |
| `Editor::h(height)` / `appearance` / `bordered` / `disabled` / `tab_index` | `comp:input/editor.rs:68 / 73 / 78 / 83 / 98` | 布局与外观 |
| `Editor::readonly(bool)` | `comp:input/editor.rs:93` | 只读模式（查看器场景直接用） |
| `Editor::role(...)` / `aria_label(...)` | `comp:input/editor.rs:103 / 108` | 无障碍 |
| `Editor::context_menu(...)` | `comp:input/editor.rs:119` | 右键菜单（Qraft 的 `contextMenuSections` 需在此扩展） |
| `Editor::on_paste(...)` | `comp:input/editor.rs:133` | 粘贴拦截（编码/大文件保护） |
| `pub struct GutterStyle`；`impl EditorLineNumberRenderer for GutterStyle` | `comp:input/gutter_style.rs:14 / 22` | 行号渲染器接口（自研行号样式从这里接） |
| `GutterStyle::with_gap / with_line_number_color / with_active_line_number_color / with_line_number_font_family / with_line_number_font_size` | `comp:input/gutter_style.rs:117 / 129 / 141 / 153 / 165` | 行号样式项 |
| 搜索态 | `comp:input/search.rs`（文件存在） | 查找/替换的底层状态（**UI 需自研**） |
| 补全弹层 | `comp:input/popovers/completion_menu.rs` | 补全菜单组件（LSP 数据源需自研） |
| 诊断/hover 弹层 | `comp:input/popovers/{diagnostic_popover.rs,hover_popover.rs}` | 诊断展示 |
| 语法上下文/语言配置 | `comp:input/{syntax_context.rs,language_config.rs}` | 语言注入点（Qraft 的 40+ 语言映射） |
| 高亮：syntect 后端 | `comp:highlighter/syntect_backend.rs` | 主题色来自 syntect `.tmTheme` |
| 高亮：tree-sitter 语言 | `comp:highlighter/languages/` + `languages.rs` | 精确高亮，需为每种语言链 tree-sitter grammar |
| 高亮注册表 | `comp:highlighter/registry.rs` / `highlighter.rs` / `input_adapter.rs` | 语言→高亮器解析 |
| 文本缓冲 `Rope`/`RopeLines` | `ropey = 2.0.0-beta.1`（`base:Cargo.toml`，注册表已有） | 10 万行文本的标准结构 |
| 行号/折叠等视图状态 | `comp:input/{mod.rs,state.rs}`（折叠 API 待验证） | 见 §附 |
| 富文本/IM 输入 | `pre:` `EntityInputHandler`（`window.handle_input(InputEvent)`） | IME 组合输入的底层通道 |

#### 5.3 Qraft `CodeEditor` props 契约逐项映射

> props 定义：`apps/desktop-tauri/src/components/ui/code-editor.tsx:155`（`CodeEditorProps`），下列行号为该文件内各字段所在行。

| props（行号） | 语义 | GPUI 对位 | 判定 |
| --- | --- | --- | --- |
| `value`(:157) / `onChange`(:159) | 受控文本 | `EditorState` + `Editor`；变更需事件回传 | 重建（薄壳） |
| `language`(:161) | 语言 id | `input::language_config` + `highlighter::registry` | 重建（映射表） |
| `readOnly`(:163) | 只读 | `Editor::readonly`（`editor.rs:93`） | 直接替代 |
| `folding`(:169) | 折叠 | 无成品折叠 API（待验证） | **自研** |
| `placeholder`(:171) | 占位文本 | `EditorState` 空态渲染 | 重建（轻） |
| `className`(:173) | 样式 | `Styled` | 直接替代 |
| `minimap`(:175) | 缩略图 | 无 | **自研**（或砍） |
| `title`(:177) / `header`(:183) / `actions`(:185) | 标题栏插槽 | 自研壳层组件 | 重建（轻） |
| `showStatusBar`(:193) / `statusBarRight`(:195) / `sizeBytes`(:201) / `showCharCount`(:203) | 状态栏 | 自研 | 重建（轻） |
| `showPaste`(:187) / `showOpenFile`(:189) / `showClear`(:191) | 工具栏按钮 | 自研 | 重建（轻） |
| `lineNumbers`(:208) | 行号开关 | `GutterStyle`（`gutter_style.rs:14`） | 直接替代 |
| `overviewRulerLanes`(:216) | 概览标尺 | 无 | 自研 / 砍 |
| `searchAnchor`(:218) | 搜索定位锚点 | 自研（App 级搜索索引） | 重建（轻） |
| `onMount`(:220) | 实例钩子 | 无对位（GPUI 用 `Entity` 引用替代） | 降级 |
| `fixedTheme`(:226) | 固定主题 | `highlighter` 主题 | 直接替代 |
| `wordWrap`(:231) / `onToggleWordWrap`(:236) | 折行 | `EditorState` 软换行（待验证） | 重建（轻） |
| `embedded`(:254) | 内嵌样式 | `Styled` | 直接替代 |
| `encoding`(:259) / `onEncodingChange`(:264) / `onEncodingReopen`(:269) / `onEncodingSave`(:274) / `encodingReopenAvailable`(:279) | 编码（GBK/UTF-8…） | Qraft 已有 Rust `text_encoding`；GPUI 侧只需 UI + 重载 | 重建（薄） |
| `onEolChange`(:285) | 换行符 | `EditorState`（EOL 待验证） | 重建（薄） |
| `contextMenuSections`(:290) | 右键菜单分区 | `Editor::context_menu`（`editor.rs:119`） | 重建（扩展菜单项） |
| `modelKey`(:298) | 多标签共享 model | 自研 `editorModelRegistry`（Qraft 已有同名 TS 模块） | 重建 |
| `indent`(:307) / `onIndentChange`(:312) / `hasOverride`(:317) | 缩进风格（2/4/Tab） | `input::language_config` + 自研缩进行为 | 重建 |
| `disableJsonValidate`(:327) | 关闭 JSON 校验 | 自研诊断（LSP/自研 validator） | 降级 |
| `onFileLoad`(:332) / `acceptFileDrop`(:338) | 拖放装入文件 | `ExternalPaths`（§12） | 重建（薄） |

#### 5.4 Monaco 能力差距矩阵

| 能力 | Monaco（Qraft 现状） | GPUI 0.11 | 差距 | 处置 |
| --- | --- | --- | --- | --- |
| 语法高亮 | TextMate grammar + 语义着色，40+ 语言 | syntect/tree-sitter（`comp:highlighter/*`） | 语言覆盖面与语义着色弱 | **降级**，按常用语言优先接 tree-sitter |
| 查找替换 | 内置 `Ctrl+F`/`Ctrl+H`，正则/全词/区分大小写 | `input/search.rs` 有状态，无 UI | 缺 UI 与正则 | **重建**（M2，工作量小） |
| 多光标 | 内置（Alt+Click / Ctrl+D） | 无 | **硬缺口** | 自研（或砍 Ctrl+D） |
| 折叠 | 内置（语言感知） | 无成品 | **硬缺口** | 自研行范围折叠（M3） |
| minimap | 内置 | 无 | 缺 | 砍 / M4 自研 |
| 行号 | 内置 | `GutterStyle`（`gutter_style.rs:14`） | 无 | **直接替代** |
| 括号匹配 | 内置 | 无 | 缺 | 自研（简单配对，成本低） |
| 自动补全 | 内置 + LSP | `completion_menu.rs` 有 UI，无数据源 | 缺 provider | 重建（单词级补全 M2；LSP M4） |
| LSP | 内置客户端 | 无 | **硬缺口** | 自研（进程管理 + JSON-RPC + 诊断映射，M4/M5） |
| 大文件（10 万行） | 虚拟化 + 只读大文件模式 | `Rope` + 虚拟列表可承载；GPUI 无「大文件只读」成品 | 需自研分块加载 | 重建（复用 Qraft `LargeFileViewer` 策略，见 5.5） |
| IME 中文输入 | 成熟 | `EntityInputHandler` 通道存在，正确性待验证 | 风险点 | 待验证 + 专项测试 |
| 右键菜单 | 完整（含编辑器动作） | `Editor::context_menu`（`editor.rs:119`） | 需补菜单项 | 重建（薄） |
| 快捷键 | 完整 keybinding 体系 | GPUI `KeyBinding`/`key_dispatch` 完整 | 无 | 直接替代 |
| 主题 | 多套 Monaco 主题 | `highlighter` 主题 + 全局 theme | 无 | 直接替代 |

#### 5.5 大文件（10 万行）策略

Qraft 已有成熟方案可直接平移语义：
- 现状：`apps/desktop-tauri/src/tools/code-editor-workspace/LargeFileViewer.tsx:8`（注释：行内容按需 `fs_read_file_lines` 拉取行窗口）、`:75`（`createWindowCachePool(CACHE_WINDOWS, CACHE_FILES)`）、`:200-232`（按 `visibleUnits` 计算窗口并预取）；扫描侧 `useLargeFileScan.ts` + Rust `commands/fs_large_file.rs`（行索引 + 锚点窗口）。
- GPUI 侧：**保留「行索引 + 行窗口缓存池」**，渲染换 `virtual_list`（变高/固定行高皆可），滚动时对未命中窗口发异步请求；命中缓存直接出元素。只读模式下 `Editor::readonly`（`editor.rs:93`）足够；可编辑模式需 `Rope` 全量载入（10 万行内可接受，超过则拒绝编辑）。

#### 5.6 自研模块拆分建议（`apps/desktop-tauri/src/editor/`）

| 文件 | 职责 | 依赖 |
| --- | --- | --- |
| `mod.rs` | 对外门面：`CodeEditor` 组件（对齐 Qraft 40 props 契约）、初始化与语言注册 | 下列全部 |
| `buffer.rs` | `Rope` 包装：行索引、增量编辑、编码/EOL 归一、保存脏标记 | `ropey` |
| `language.rs` | 扩展名/文件名 → 语言 id → 高亮器 + 缩进规则表（平移 Qraft `languageMap.ts`/`fileIcons.ts`） | `highlighter::registry` |
| `highlight.rs` | 高亮缓存（按可见行区间 + 代际戳失效，仿 Argus `cell_text` 缓存） | `highlighter` |
| `gutter.rs` | 行号、当前行、诊断标记、折叠三角 | `GutterStyle` |
| `fold.rs` | 折叠区间状态机 + 折叠后行映射 | 自研 |
| `search.rs` | 查找/替换（正则开关、全词、大小写）+ 匹配高亮 | `input/search` |
| `cursor.rs` | 多光标集合、选择、列编辑 | 自研 |
| `commands.rs` | keybinding 表：上下移动/缩进/注释/格式化/命令面板 | `pre:key_dispatch` |
| `context_menu.rs` | 右键菜单分区（平移 Qraft `MonacoMenuSection`） | `Editor::context_menu` |
| `encoding.rs` | 编码探测/转换 UI（复用 Rust `text_encoding`） | Qraft 后端 |
| `status_bar.rs` | 行列、字符数、字节数、语言、缩进、EOL | 自研 |
| `lsp.rs`（M4/M5） | LSP 客户端：进程、JSON-RPC、诊断/补全/跳转 | 自研 |

---

### 6. diff

#### 6.1 结论

`comp:diff` 是**只读差异展示**组件（Unified/Split 两种布局），没有 Qraft 那套「worker 计算 + 可折叠 + 块级复制 + 导出补丁 + 两侧可编辑」的交互层。Qraft 的 `text_compare` 因此是**重建**，但可分层：底层 diff 算法用 `similar`（注册表已有 `similar-2.7.0`），中层用 `virtual_list`，上层自研块操作。

#### 6.2 能力对照

| 能力 | Qraft 现状（file:line） | GPUI 0.11 | 判定 |
| --- | --- | --- | --- |
| 行对齐算法 | `apps/desktop-tauri/src/components/text-diff/diff-service.ts:69`（`new Worker('./diff.worker.ts')`，jsdiff 跑在 worker）；`monaco-diff-service.ts`（Monaco diff 计算行区间映射） | 无内置 diff 算法；`similar` crate 可用（`similar-2.7.0` 在注册表） | **重建** |
| 并排渲染 | `apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:102`（`TextDiffViewProps`）+ `monaco-diff-service.ts:160`（`renderSideBySide: true`） | `comp:diff` 提供只读 Split/Unified | 重建（UI 自研，可借组件） |
| 内联（Inline）模式 | `TextDiffViewProps.defaultInline`（`TextDiffView.tsx:118`） | `comp:diff` 支持 Unified（待验证具体开关） | 重建 / 部分替代 |
| 折叠相同块 | 有（展开上下文） | 无 | **自研** |
| 块级复制到对侧 | `TextDiffViewProps.onCopyBlock`（`TextDiffView.tsx:130`） | 无 | **自研** |
| 差异快照/导出补丁 | `onDiffSnapshot`（`TextDiffView.tsx:136`）+ 调用方导出 | 无 | **自研** |
| 两侧可编辑 | 两侧都是可编辑 Monaco | `comp:diff` 只读 | **自研** |
| 统计（+x/-y）与导航 | 有 | 无 | 自研（薄） |
| 忽略空白/大小写/EOL | props（`ignoreWhitespace`/`ignoreCase`/`ignoreEol`） | 需在算法层支持 | 自研（`similar` 可后处理） |
| 虚拟滚动 | Monaco 内部 | `virtual_list`（`base:virtual_list.rs:174`） | 直接替代 |

#### 6.3 `text_compare` 复刻方案

1. **算法层**：`similar`（Myers/Patience）在后台任务（GPUI `background_executor`）计算 `Vec<DiffBlock{old_range,new_range,kind}>`；超过阈值（如 2 万行）降级为「仅统计 + 分块 lazy 计算」。
2. **渲染层**：左右两栏各自 `virtual_list`，行高随换行变化；同步滚动由一个 `ScrollHandle`（`pre:elements/div.rs:4347`）驱动，另一侧 `set_offset` 跟随；折叠块用「摘要行」替代实际行，行映射表 ∝ 折叠状态。
3. **交互层**：块级复制（`onCopyBlock` 语义）在 gutter 中点绘制浮动按钮；导出补丁由快照（`onDiffSnapshot`）→ 统一 diff 文本。
4. **与编辑器关系**：`text_compare` 的「并排可编辑」= 两个 `editor::Editor` + 差异装饰层，Qraft 现有 `TextDiffView` 的双侧 chrome（`TextDiffSideChrome`，`TextDiffView.tsx:91`）全部保留为自研壳层。

---

### 7. Markdown / 富文本

#### 7.1 结论

- **只读渲染：直接替代**。`base:text` 自带 markdown 解析（依赖 crate `markdown 1.0.0`，非 pulldown-cmark）与 HTML（`html5ever 0.27` + `markup5ever_rcdom`），`comp:text::TextView::markdown(id, text)`（`compat.rs:68`）/`html`（`:79`）。
- **所见即所得编辑：不可行**。编辑接缝 `pub(crate) trait EditorSink`（`base:text/editor_seam.rs:17`）在 crate 内，外部只能 `set_text`/`push_str`（`state.rs:352 / 391`），没有编辑态。
- **Mermaid / KaTeX / HTML iframe：砍掉或降级**。GPUI 无 JS 引擎、无 DOM、无内嵌 webview。

#### 7.2 只读渲染 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `TextViewState::markdown(text, cx)` | `base:text/state.rs:192` | 解析 markdown 入状态 |
| `TextViewState::html(...)` | `base:text/state.rs:197` | 解析 HTML（已 sanitize 由调用方负责） |
| `TextViewState::set_text` / `push_str` | `base:text/state.rs:352 / 391` | 更新内容（流式输出可用 `push_str`） |
| `selectable` / `selection_format` / `scrollable` / `is_clamped` | `base:text/state.rs:298 / 310 / 326 / 342` | 只读交互开关 |
| `rendered_text` / `set_range_highlights` / `reveal_range` | `base:text/state.rs:674 / 722 / 758` | 搜索命中/定位 |
| `bounds` / `list_state` | `base:text/state.rs:880 / 885` | 布局观测（测试断言可用） |
| `pub struct TextView`；`TextView::new(&Entity<TextViewState>)` | `comp:text/compat.rs:40 / 58` | 渲染元素 |
| `TextView::markdown(id, text)` / `html(id, text)` | `comp:text/compat.rs:68 / 79` | 一步渲染 |
| `style / selectable / inline_code_style / list_style / blockquote_style / selection_format / scrollable / stream_fade / motion / max_lines / code_block_actions / table_actions / on_link_click` | `comp:text/compat.rs:102 / 107 / 114 / 121 / 127 / 132 / 137 / 147 / 153 / 158 / 163 / 172 / 181` | 样式与行为定制 |
| `MarkdownExtensions`（解析插件） | `base:text/markdown_ext.rs:249` | 见下表 |
| `MarkdownPlugin` trait / `MarkdownNode` / `MarkdownParseContext` | `base:text/markdown_ext.rs:48 / 111 / 81` | 自定义块节点 |
| `BlockNode::render_with_id` / `render` | `base:text/markdown_ext.rs:224 / 240` | 自定义块渲染 |

**`MarkdownExtensions` 能力**（这决定 Qraft 的 front matter / alert / 任务列表能否渲染）：

| 方法 | 位置 | 用途 |
| --- | --- | --- |
| `parser_revision` | `markdown_ext.rs:266` | 插件缓存失效 |
| `frontmatter` | `markdown_ext.rs:277` | YAML front matter（Qraft markdown 编辑器有此需求） |
| `mdx` | `markdown_ext.rs:287` | MDX 语法开关 |
| `raw_html(bool)` | `markdown_ext.rs:300` | 原始 HTML 透传开关（默认关闭更安全） |
| `block_parser<F>` | `markdown_ext.rs:307` | 注册自定义块解析器 |
| `block_renderer<F,E>(name, renderer)` | `markdown_ext.rs:319` | 注册自定义块渲染器 |
| `block_surface<F>(name, render)` | `markdown_ext.rs:369` | 块级自定义绘制面 |
| `plugin<P>` | `markdown_ext.rs:385` | 组合插件 |
| `RenderContext::with_code_block_highlighter / with_image_source / on_link_click / with_foreground_ranges / with_markdown_extensions` | `base:text/editor_host.rs:84 / 93 / 102 / 158 / 165` | 代码高亮、图片源、链接点击、搜索高亮、插件注入 |
| `MarkdownNode::{new, name, as_text, as_markdown, source_range, accessibility_name, accessibility_label}` | `markdown_ext.rs:120 / 137 / 142 / 147 / 152 / 157 / 161` | 自定义节点 API |

#### 7.3 Qraft `markdown-editor` 迁移方案

现状：`apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:19-27`（tiptap：`@tiptap/react` + StarterKit + TaskList/TaskItem + Table 系列 + Placeholder）；`extensions.ts`；`markdown-doc.ts`；`tiptap-spike.test.ts` 覆盖往返；测试里 mock 了 `renderMermaidIn` 与 KaTeX 渲染（全前端、依赖 DOM）。

| 能力 | Qraft 现状 | GPUI 0.11 | 判定 | 方案 |
| --- | --- | --- | --- | --- |
| Markdown 源码编辑 | tiptap 所见即所得 | `editor::Editor`（`comp:input/editor.rs:41`） | 重建 | 编辑器 + 预览分栏（Typora 的「源码 ↔ 预览」二选一，不是 WYSIWYG） |
| 实时预览 | ProseMirror 渲染 | `TextView::markdown`（`compat.rs:68`） | 直接替代 | 分栏预览；滚动同步用行号映射 |
| Front matter | tiptap-markdown 会吃掉 front matter（代码注释已标注红线，`MarkdownEditor.tsx:12`） | `MarkdownExtensions::frontmatter`（`markdown_ext.rs:277`） | 直接替代 | 自定义 block 渲染为只读块 |
| 表格 | tiptap table 扩展 | `MarkdownExtensions::block_surface`（`markdown_ext.rs:369`）+ `TableData`（`base:text` 导出） | 重建 | 只读渲染走内置；编辑态用 §2 表格组件 |
| 任务列表 | TaskList 扩展 | `TaskToggleEvent`（`comp:text/mod.rs` 再导出） | 重建 | 自定义块 + 点击切勾 |
| Mermaid | 前端 `mermaid` 库（`../markdown-mermaid`） | 无 JS 引擎 | **砍掉 / 降级** | 构建期或外部 CLI 预渲染 SVG → 内嵌（`resvg` 可栅格化），或直接不渲染 |
| KaTeX 公式 | 前端 katex | 无 JS 引擎 | **砍掉 / 降级** | 公式预渲染为 SVG/PNG；纯文本降级兜底 |
| HTML 内嵌 | DOMPurify + `dangerouslySetInnerHTML` | `TextView::html`（`compat.rs:79`） | 降级 | 只读、无脚本、无 iframe；`raw_html(false)` 更安全 |
| 导出/往返 | `markdown-doc.ts` 序列化 | 无 | 重建 | 源码即真相（源码模式天然无损，反而解决 tiptap 吃格式问题） |

> **决策建议**：`markdown_editor` 从「所见即所得编辑器」降级为「源码编辑器 + 预览」。这条降级同时消除 tiptap 的格式丢失风险（`MarkdownEditor.tsx:12` 注释里的数据安全红线），是收益大于损失的一次降级。

---

### 8. 图片 / 图表 / 二维码

#### 8.1 结论

图片显示、SVG 栅格化、二维码生成/识别、像素处理在 Rust 侧全部有 crate（注册表已存在）；GPUI 只负责「把 RGBA 显示出来」。**WebView 专属能力（canvas 重编码、`<video>` 抽帧、EXIF 解析、`ImageData` 矩阵）必须迁移到 Rust 或砍掉。**

#### 8.2 API / crate

| 能力 | 源码位置 | 说明 |
| --- | --- | --- |
| `img(path_or_url)` / `img(Arc<RenderImage>)` | `pre:img.rs`（`elements/img.rs`） | 图片元素，支持从文件路径或内存图像 |
| `pub struct RenderImage`；`RenderImage::new(data: impl Into<SmallVec<[Frame; 1]>>)` | `pre:assets.rs:43 / 59-61` | 内存图像（RGBA `Frame`）→ 交给 `img()` 显示 |
| `RenderImageParams` | `pre:assets.rs:37` | 渲染参数（缩放/填充） |
| `RenderImage::into_bytes` | `pre:assets.rs:71` | 反向导出字节 |
| 图像解码 crate | `image 0.25.x`（`base:Cargo.toml` 可选依赖；注册表 `image-0.25.9/0.25.10`） | PNG/JPEG/WebP/GIF 解码编码 |
| SVG 栅格化 | `resvg-0.45.1 / 0.46.0`（注册表已有） | 二维码 SVG、Markdown 图、图标栅格化 |
| 二维码生成/识别 | `qrcode-0.14.1` / `rqrr-0.7.1`（注册表已有） | 全 Rust，无需 JS |
| 图表 | `base:plot/`（`plot/label.rs:83 truncate_text_to_width` 等）+ `comp:chart/` | 折线/柱状等图表绘制（API 待验证） |
| 像素处理 | 自定义 `Vec<u8>` RGBA 矩阵 + `image` crate | 缩放/滤镜/色盲模拟 |

#### 8.3 Qraft 映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力（源码位置） | 结论 | 实现要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| 图片格式转换（含缩放/背景合成） | `apps/desktop-tauri/src/tools/ImageConverter.tsx:2`（canvas 重编码）、`:172`（`canvas` 转换）、`:181-184`（`createElement('canvas')` + `getContext('2d')`） | `image 0.25` + `resvg` + `RenderImage::new`（`pre:assets.rs:59`） | **重建** | Rust 侧解码→缩放（`image::imageops`）→编码；预览用 `img(Arc<RenderImage>)`；GIF→WebP 同理 | M2 |
| 二维码生成 | `apps/desktop-tauri/src/tools/QrcodeTool.tsx:18`（`import QRCode from 'qrcode'`）、`:40-42`（canvas 读取图片尺寸做对比图） | `qrcode-0.14.1` 生成 + `resvg` 出 SVG/PNG + `img` 预览 | **重建** | 生成走 Rust（Rust 版已存在 `qrcode` crate，无 IPC 往返延迟问题）；预览直接 `img` | M2 |
| 二维码识别（截图解析） | 前端 `jsQR`（同类库） | `rqrr-0.7.1` | 重建 | Rust 解码，返回文本 + 定位框坐标供叠加绘制 | M2 |
| 色盲模拟（像素矩阵） | `apps/desktop-tauri/src/tools/ColorBlindnessSimulator.tsx:2`（canvas 像素级颜色矩阵）、`:109-115`（`getImageData(0,0,w,h)`） | 自研 RGBA 矩阵 + `RenderImage` | **重建** | Rust 逐像素矩阵后回传 RGBA，预览用 `img`；滑动对比用双图层 | M3 |
| PNG 压缩 | `apps/desktop-tauri/src/tools/PngCompressor.tsx:34`（`invokeCommand`）、`:128/:168`（`png_compress` 命令） | 已是 Rust（`apps/desktop-tauri/src-tauri` `media/png`），GPUI 侧直接调 crate | 直接替代 | 去掉 IPC 层，直接函数调用 + `background_executor` | M1 |
| 图片元数据（EXIF/尺寸/色彩） | 前端解析（`image_metadata` 工具） | Rust `image` + EXIF crate（版本待验证） | 降级 | 只读展示；不保证全 EXIF 标签 | M3 |
| 视频转 GIF | `apps/desktop-tauri/src/tools/VideoToGif.tsx:4-6`（前端 `<video>` 抽帧 + canvas `drawImage` 取 RGBA，Rust `gif_encode` 编码）、`:35-38`（`invokeCommand`） | 无 `<video>`；抽帧需外部 ffmpeg sidecar | **降级 / 砍** | 方案 A：内置 ffmpeg 二进制抽帧（体积 +40MB）；方案 B：仅支持已导出的帧序列；建议 M4 再评估 | M4 |
| 图表（folder_analyzer 占比图等） | ECharts/自绘 SVG（前端） | `comp:chart` / `base:plot`（待验证 API） | 重建 / 直接替代 | 简单柱状/环形自绘 div；复杂图表用 plot | M3 |
| 图标（SVG） | lucide-react | `svg()` 元素 + `resvg` | 直接替代 | 内联 SVG（Qraft 图标可转 `include_str!` 静态资源） | M1 |

---

### 9. PDF / Office

#### 9.1 结论

GPUI 生态**没有** PDF/Office 渲染组件，两者都是「重建」。PDF 是重资产（渲染引擎），Office 只读可做、编辑建议砍。

#### 9.2 PDF 方案对比

| 维度 | `pdfium-render`（PDFium 绑定） | `mupdf`（MuPDF 绑定） |
| --- | --- | --- |
| 渲染 | 需打包 `pdfium` 动态库（Win: `pdfium.dll`，~5MB/平台） | 需构建/打包 MuPDF（静态库，体积更大） |
| 文本层/选择 | 提供文本页提取与字符框，够做选择与搜索 | 同样提供，且结构化能力更强 |
| 标注 | PDFium 有表单/标注 API（受限） | MuPDF 标注 API 更完整 |
| 搜索 | 需自研（文本层 + 区间高亮） | 同 |
| 缩略图 | 低 DPI 渲染（快） | 同 |
| 性能 | 单页渲染毫秒级，适合滚动式按页虚拟化 | 相近，首次加载更重 |
| 打包/许可 | PDFium：BSD-3（可商用）；crate `pdfium-render` 需预置动态库 → 构建脚本复杂 | MuPDF：**AGPL/商业双许可**（AGPL 传染性强，Qraft 若闭源分发须买商业许可） |
| 版本 | 不在本机 registry（待验证：`cargo add pdfium-render --dry-run`） | 不在本机（待验证） |

**建议**：选 **pdfium-render**（许可无风险、体积可控）。若许可/体积不可接受，则 PDF 能力整体降级为「只抽文本/元数据」。

#### 9.3 Office 方案

| 格式 | 方案 | 结论 |
| --- | --- | --- |
| `.xlsx` | `calamine 0.26.1`（注册表已有）只读取值 + 自研网格 | **重建（只读）** |
| `.docx` | zip + `quick-xml` 自研流式抽取（段落/表格/样式），或 `docx-rs`（crate 不在本机，版本待验证） | **重建（只读）** |
| `.pptx` | 建议**砍掉**（渲染成本远高于收益）；保留「导出为图片」降级 | 砍 |
| 预览保真 | 无法访问系统 Office/无 webview → 版式、字体、浮层必然有差异 | **降级已注定** |

#### 9.4 Qraft 映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力 | 结论 | 实现要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| PDF 阅读/编辑 | `apps/desktop-tauri/src/tools/pdf/PdfEditor.tsx`、`pdfOps.ts`、`pdfOverlay.ts`、`pdfForm.ts`、`pdfDocsStore.ts`（pdf.js） | 无内置 | **重建** | pdfium 渲染到 `RenderImage`；页面虚拟化（同 §3 `virtual_list`）；文本层选择 + 搜索；表单/标注降级 | M3 |
| PDF 缩略图/目录 | 同上（pdf.js outline） | 无 | 重建 | 低 DPI 批量渲染 + 缓存池 | M3 |
| XLSX 只读 | `apps/desktop-tauri/src/tools/office/xlsxModel.ts` + `OfficeEditor.tsx` | `calamine` | 重建 | 表/行/列 → `TableState`（§2），公式只读值 | M3 |
| DOCX 只读 | `apps/desktop-tauri/src/tools/office/docxRender.ts`、`docxEdit.ts` | 无 | 重建/降级 | 段落 + 内联样式映射到 `TextView` 的富文本流；复杂版式降级 | M3 |
| PPTX | `apps/desktop-tauri/src/tools/office/pptxModel.ts` | 无 | **砍掉** | 只保留「导入为缩略图」的降级路径 | M5 |
| Office 编辑 | docx/xlsx 编辑 | 无 | **砍掉** | 只读预览 + 提示用户用外部应用 | M5 |

---

### 10. 文本测量 / 字体 / 截断

#### 10.1 结论

文本度量能力完整（`TextSystem` + `TextLayout` 缓存），**字体注册是运行时 API**（可加载 mono 字体），**但没有现成的「省略号截断」链式 API**，需要自研一次（复用 `base:plot/label.rs:83` 的思路）。

#### 10.2 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `TextSystem::add_fonts(&mut self, fonts: Vec<Cow<'static,[u8]>>)` | `pre:text_system.rs:301` | 运行时字体注册 |
| `TextSystem::get_font_for_id` / `resolve_font` | `pre:text_system.rs:335 / 351` | 字体解析 |
| `TextSystem::bounding_box(...)` | `pre:text_system.rs:379` | 文本测量（宽高） |
| `PlatformTextSystem::add_fonts(&self, ...)` | `pre:platform.rs:1632`（默认实现 `:1680`） | 平台级字体加载入口 |
| `Styled::text_size` / `font_family` / `font` / `line_height` / `text_color` | `pre:styled.rs:538 / 708 / 720 / 740 / 514` | 排版属性 |
| `truncate_text_to_width(...)`（参考实现） | `base:plot/label.rs:83` | 截断算法样板 |
| 富文本测量/布局缓存 | `base:text/state.rs`（`TextViewState` 内部布局）、`pre:text_system/line_layout.rs` | 段落布局结果可复用 |
| 无障碍文本上报 | `comp:table/delegate.rs:149 cell_label` / `:159 row_label`；`base:table.rs:69` ARIA；`base:a11y_disabled.rs` | 屏幕阅读器文本 |

#### 10.3 Qraft 字体/字号设置映射

| 能力 | Qraft 现状 | GPUI 0.11 | 判定 | 要点 |
| --- | --- | --- | --- | --- |
| 全局 UI 字体族/字号 | `apps/desktop-tauri/src/store/config` + `globals.css` 字体 token（跟随设置） | `theme.font_family` + `Styled::font_family`（`styled.rs:708`） | 直接替代 | 启动时 `add_fonts` 注册打包字体 |
| 编辑器 mono 字体 | Monaco 配置 `fontFamily/fontSize` | `add_fonts`（`text_system.rs:301`）+ `font_family` + `text_size` + `line_height` | 直接替代 | 自研 `GutterStyle::with_line_number_font_family`（`gutter_style.rs:153`）对齐行号大小 |
| 等宽/比例混排（AGENTS.md 字体分工） | CSS `font-mono` 仅编辑器/技术只读 | 元素级 `font_family` | 直接替代 | 遵守现有分工：编辑/哈希/IP 用 mono，其余 UI 字体 |
| 行高/行距 | Monaco `lineHeight` | `line_height`（`styled.rs:740`） | 直接替代 | 行高变化需失效文本布局缓存（代际戳） |
| 截断 + 省略号 | CSS `truncate` | 无链式 API | **自研** | `measure → 二分截断 → 追加 "…"`；缓存键同 Argus `cell_text.rs:18/22` |

---

### 11. 滚动 / Resizable / 分栏

#### 11.1 结论

滚动与分栏都有底层构件；Qraft 的 `ResizablePanelGroup`（AGENTS.md 规定全仓库统一左右分栏）可用 `resizable` 直接替代，语义差异主要在「百分比尺寸」与「像素尺寸」的表达。

#### 11.2 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `pub struct ScrollHandle(...)` | `pre:elements/div.rs:4347` | 滚动容器句柄 |
| `overflow_y_scroll` / `overflow_x_scroll` / `scrollbar_width` 等 | `pre:elements/div.rs`（`Styled` 扩展，具体行号待验证） | 滚动容器样式 |
| `track_scroll(&ScrollHandle)` | `pre:elements/div.rs`（同上，待验证行号） | 绑定句柄 |
| `Scrollbar` / `ScrollbarMode` / `ScrollBounce` | `base:scrollbar.rs`、`base:scroll_bounce.rs` | 滚动条绘制与回弹 |
| resizable 面板 | `base:resizable/`（目录）、`comp:resizable/` | 可拖拽分栏（API 待验证：`ResizablePanel`/`ResizablePanelGroup` 拆分比例的类型） |
| dock（多面板停靠） | `base:dock/`、`comp:dock/` | 编辑器类布局（可替代 Qraft 的「侧栏 + 主区 + 底部面板」） |
| `list_settings`（列表行距/overscan 全局） | `base:list_settings.rs` | 与滚动性能相关 |

#### 11.3 Qraft 映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力 | 结论 | 要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| 左右分栏（工具主区统一契约） | `ResizablePanelGroup orientation="horizontal"`（AGENTS.md 规定；`react-resizable-panels`） | `resizable`（`base:resizable/`） | **直接替代** | Qraft 用字符串百分比（`defaultSize="50"`），GPUI 需换算为 flex 比例；`minSize` 对应最小像素 | M1 |
| 侧栏宽度拖拽 | `apps/desktop-tauri/src/tools/code-editor-workspace/SidebarResizeHandle.tsx` | resizable 单面板 | 直接替代 | 宽度持久化到 workspace store | M2 |
| 满高滚动区（结果面板） | AGENTS.md「outline」+ `min-h-0 flex-1 overflow-auto`（禁 Radix ScrollArea） | `overflow_y_scroll` + `ScrollHandle` | 直接替代 | 无 Radix 包裹问题，天然正确 | M1 |
| 空态双向居中 | AGENTS.md 空态规范（`items-center justify-center`） | `flex().items_center().justify_center()` | 直接替代 | 无 table 包裹塌缩问题 | M1 |
| 底部状态栏 | 各面板 `border-t px-2 py-0.5 text-xs` | `comp:status_bar`（存在，API 待验证）或自绘 | 直接替代 | | M2 |
| 多面板停靠（编辑器工作台） | `EditorWorkbench.tsx`（自研布局） | `dock`（可选） | 重建/可选 | 先自研固定布局，dock 作为后续增强 | M4 |

---

### 12. 拖拽

#### 12.1 结论

GPUI 的拖拽是**「值 + 拖拽视图」**模型：`on_drag(value, constructor)` 产生拖拽，目标侧通过 `drop_listeners` 接收；**OS 文件拖入被自动翻译成内部 drag**（`pre:window.rs:6175`），因此「拖文件到工具」可以直接实现，不需要 Tauri 的 `fs_authorize_dropped_paths` 授权链——但需要重新定义安全边界。

#### 12.2 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `on_drag<T, W>(value: T, constructor: impl Fn(&T, Point<Pixels>, &mut Window, &mut App) -> Entity<W>)` | `pre:elements/div.rs:639`（注释 `:634`：imperative API，等价于 `StatefulInteractiveElement::on_drag`） | 拖起 |
| `external_drag_payload<T>` | `pre:elements/div.rs:665` | 拖出窗口时给平台的 payload |
| `on_drag_move` | `pre:elements/div.rs:691` | 拖拽移动回调 |
| `drop_listeners: Vec<(TypeId, DropListener)>` | `pre:elements/div.rs:2269`（注册 `:593`，派发 `:3007-3021`） | 放置目标 |
| `on_file_drop_exit` | `pre:elements/div.rs:338` | 文件拖入退出 |
| `pub struct ExternalPaths(pub SmallVec<[PathBuf; 2]>)` | `pre:interactive.rs:715` | OS 文件拖入的载荷 |
| `pub enum FileDropEvent { Entered{position,paths}, Pending{position}, Submit{position}, Exited, Ended }` | `pre:interactive.rs:758` | 原生文件拖放事件 |
| 平台事件转内部拖拽 | `pre:window.rs:6175-6200` | `Entered` → `AnyDrag`（value = `ExternalPaths`），`Submit` → MouseUp |

#### 12.3 Qraft 映射

| 能力 | Qraft 现状（file:line） | GPUI 0.11 能力 | 结论 | 要点 | 里程碑 |
| --- | --- | --- | --- | --- | --- |
| 拖文件到工具（图片/PDF/代码编辑器） | `acceptFileDrop` props（`code-editor.tsx:338`）；Tauri `fs_authorize_dropped_paths`（`crates/qraft-tauri/src/lib.rs:283`） | `ExternalPaths`（`interactive.rs:715`）+ `FileDropEvent`（`:758`）+ `on_file_drop_exit`（`div.rs:338`） | **重建（薄）** | 收到 `ExternalPaths` 后直接读文件；权限模型改为「进程内读」→ 需保留路径校验（拒绝符号链接/超长路径） | M2 |
| 拖拽分栏 | 拖拽手柄（`react-resizable-panels` 内置） | `resizable`（§11） | 直接替代 | | M1 |
| 拖拽 tab 重排 | `EditorTabsBar.tsx` / `TabContextMenu.tsx` | `on_drag` + drop | 重建 | 拖拽值 = tab id；目标行中缝判定 | M3 |
| 拖拽目录移动 | `fileOps.ts` + `TreeOperationDialogs.tsx` | `on_drag` + drop | 重建 | 禁止拖入自身子树（需祖先判定） | M3 |
| 拖出到桌面 | Tauri 原生支持 | `external_drag_payload`（`div.rs:665`） | 降级/重建 | 平台支持度待验证 | M5 |
| 拖拽悬停高亮 | CSS `:hover`/`drag-over` | drop listener + 自管状态 | 重建（薄） | 高亮态放 Entity 状态 | M2 |

---

### 13. 性能范式

#### 13.1 结论

GPUI 的渲染粒度是 **Entity → 元素树 diff**：状态变更后 `cx.notify()` 触发该 Entity 子树重绘，而不是 React 的整树 diff。因此性能工作集中在**三件事**：常量行高虚拟化、文本布局/形状缓存、按代际戳失效。

#### 13.2 范式清单（Argus 验证过 + GPUI 原生）

| 范式 | 依据 | 做法 |
| --- | --- | --- |
| 行虚拟化 | `comp:table/state.rs:2215`（spacer 虚拟化）、`argus:AGENTS.md:18`（历史表 `uniform_list` 虚拟化并独立为缓存区域） | 只渲染可见行 + overscan；`rows_count` 报总量 |
| 列虚拟化 | `comp:table/state.rs:2112`（header leaf-column virtualization） | 宽表只渲染可见列 |
| 文本/形状缓存 | `argus:tables/cell_text.rs:210-417`（`CachedInlineText` + shape 池）、`AGENTS.md:10`（代际戳 `value_gen/name_gen/style_epoch`） | 缓存键 = 文本 + 字号 + 颜色 + 字体；主题/缩放变化整体失效 |
| 区域重绘 | `argus:AGENTS.md:18`（`RegionKind::HistoryTable`、`Desktop::notify_snapshot`） | 只通知内容变化的区域，不整窗刷新 |
| 视图轻量化 | `argus:AGENTS.md:19`（`ViewElement::following`：`TableBody` 随表格渲染、不自存状态） | 表格/列表本体无状态，状态在 `TableState` |
| 悬停不重绘 | `argus:AGENTS.md:17`（`hover_fills_in_place`：只改底色不重绘，需主动请求） | 悬停态避免触发布局 |
| 滚动期隔离帧 | `argus:AGENTS.md:13`（`ScrollHandle::gliding()` 期间自行请求隔离帧） | 平滑滚动时悬浮层与正文同帧 |
| 避免每帧布局 | `argus:AGENTS.md:23`（不在每帧复制快照/重建表格） | 数据快照按事件更新，渲染只读 |

#### 13.3 基准建议（迁移验收指标）

| 场景 | 指标 | 方法 |
| --- | --- | --- |
| 万级列表（10k 行，固定行高） | 滚动 60fps 不掉帧；首帧 < 100ms | `uniform_list` + 帧计时（`Window::on_frame`） |
| 变高列表（diff 5000 行） | 滚动 60fps；测高缓存命中率 > 95% | `virtual_list` + 命中计数 |
| 表格（10k 行 × 12 列） | 滚动 60fps；`visible_rows_changed` 每次 ≤ 1 | `TableState` + 计数 |
| 编辑器（10 万行只读） | 打开 < 300ms；滚动 60fps；内存 < 300MB | 行窗口缓存池（§5.5） |
| 编辑器（1 万行可编辑） | 输入延迟 < 16ms | 高亮只重算可见行 |
| 文本测量 | 同文本同字号重复测量 < 1µs（缓存命中） | 缓存命中率断言 |

---

### 14. 无头测试

#### 14.1 结论

GPUI 提供进程内无头测试（`TestAppContext` + `#[gpui::test]`），可断言几何、行数、滚动偏移、焦点；**无跨平台视觉回归**（`VisualTestContext` 仅 macOS，`HeadlessAppContext` 可截帧但无 GPU 一致性保证）。Qraft 现有 Vitest 断言以 DOM 语义为主（`data-testid`、文本内容），迁移后需改成「委托状态 + 可见范围」断言。

#### 14.2 API

| API | 源码位置 | 说明 |
| --- | --- | --- |
| `#[gpui::test]` | `gpui-pre-macros`（crate 存在） | 测试宏（初始化 App + 断言上下文） |
| `TestAppContext::build_with_text_system(dispatcher, fn_name, platform_text_system)` | `pre:app/test_context.rs:161` | **真实文本整形**（几何断言必需） |
| `add_window(build_window)` / `open_window` | `pre:app/test_context.rs:298 / 366` | 建窗并拿到 `WindowHandle<V>` |
| `disable_accessibility()` / `skip_drawing()` | `pre:app/test_context.rs:201 / 208` | 关无障碍/跳绘制（加速） |
| `pub struct VisualTestContext` | `pre:app/test_context.rs:882` | 视觉测试上下文（macOS） |
| `HeadlessAppContext`（`capture_screenshot`） | `pre:app/headless_app_context.rs` | 无 GPU 截帧 |
| 事件模拟 | `pre:app/test_context.rs`（`simulate_click`/`simulate_input`/`simulate_keystroke` 等，具体列表待验证） | 模拟鼠标/键盘/输入 |
| IME 提交 | `window.handle_input(InputEvent)`（`pre:window.rs`） | 组合输入测试通道（待验证） |

#### 14.3 测试骨架（可直接作为迁移验收模板）

```rust
use gpui::TestAppContext;
use gpui_base::TestPlatformTextSystem; // 具体类型名待验证：build_with_text_system 的第三个参数

#[gpui::test]
async fn table_rows_and_visible_range(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
    });

    let state = cx.update(|cx| {
        let delegate = JsonTableDelegate::new(sample_rows(10_000));
        cx.new(|cx| TableState::new(delegate, cx))
    });

    let handle = cx.add_window(|window, cx| DataTable::new(&state));
    handle.update(cx, |_, _, cx| {
        // 1) 行数（虚拟化的总量口径）
        assert_eq!(state.read(cx).delegate().rows_count(cx), 10_000);
        // 2) 虚拟化：可见行数远小于总量
        let visible = state.read(cx).visible_range().rows().clone();
        assert!(visible.len() < 64, "virtualized window too large: {visible:?}");
        // 3) 值/往返（dump 是稳定的 golden 入口）
        assert_eq!(state.read(cx).headers(cx)[0], "id");
        assert_eq!(state.read(cx).dump_range(0..2, cx).1[0][0], "row-0");
    });

    // 4) 排序：perform_sort 后顺序变化
    handle.update(cx, |_, window, cx| {
        state.update(cx, |state, cx| {
            state.delegate_mut().perform_sort(0, window, cx);
            assert_eq!(state.dump(cx).1[0][0], "row-0");
        });
    });

    // 5) 选择：键盘/点击后的选择态
    handle.update(cx, |_, _, cx| {
        state.update(cx, |state, cx| {
            state.set_selected_row(3, cx);
            assert_eq!(state.selection(), TableSelection::Row(3));
        });
    });
}

#[gpui::test]
async fn uniform_list_scroll_and_range(cx: &mut TestAppContext) {
    // 断言滚动偏移与渲染行区间：scroll_to_item 后 handle.offset() 变化
    // 具体断言依赖 UniformListScrollHandle 的读接口（待验证方法名）
}

#[gpui::test]
async fn editor_line_numbers_and_readonly_geometry(cx: &mut TestAppContext) {
    // 1) 只读 Editor 能被键盘输入影响？readonly 下不应变
    // 2) GutterStyle 行号宽度随行数变化（1 行 vs 10000 行）
    // 3) TextViewState::bounds 断言文本几何（真实文本系统下可精确断言）
}
```

**断言口径对照**（Qraft DOM 断言 → GPUI 断言）：

| Qraft 断言 | 迁移后断言 |
| --- | --- |
| `screen.getByTestId('x')` | Entity 上的 `id` / `ElementId`（需在实现里保留稳定 id） |
| `toHaveTextContent('rows: 10000')` | `delegate.rows_count(cx)` / `state.dump(cx)` |
| `fireEvent.scroll(...)` | `handle.scroll_to_item(ix, ScrollStrategy::Top)` + `offset()` |
| 焦点 `document.activeElement` | `focus_handle.is_focused(window)` |
| 轮询 `waitFor` | 无（GPUI 测试同步推进；`cx.run_until_parked()` 类 API 待验证） |
| Monaco textarea shim | `EditorState` 的文本读写（`state.text()`，具体方法待验证） |

---

### 15. 自研 / 降级清单

| # | 能力 | 判定 | 影响面 | 里程碑 |
| --- | --- | --- | --- | --- |
| 1 | 表格（委托 + 虚拟化 + 排序 + 选择 + 列宽） | **直接替代** | `JsonArrayTable`、`folder-analyzer/ScanResultsPanel`、`office/xlsxModel` | M2 |
| 2 | 单元格文本测量/截断/内容测宽 | **重建**（小） | 所有表格/列表 | M2 |
| 3 | 虚拟列表（万级） | **直接替代** | `HistoryPanel`、`DuplicateDetector`、搜索结果 | M1 |
| 4 | 树 + 懒加载 + 展开持久化 | **重建** | `FolderTreeSection`、`EditorLeftSidebar` | M2 |
| 5 | 代码编辑器壳（props 契约 40 项） | **重建** | `components/ui/code-editor.tsx` 全部消费方（约 20+ 工具） | M2 |
| 6 | 查找替换 UI | **重建** | 编辑器、diff | M2 |
| 7 | 多光标 / 折叠 / minimap | **重建 / 砍** | 编辑器高级用例 | M3–M4 |
| 8 | 自动补全 / LSP | **重建（重）** | 编辑器 | M4–M5 |
| 9 | 大文件只读查看（10 万行） | **重建（中）** | `LargeFileViewer.tsx` | M2 |
| 10 | diff（只读 + 块操作 + 可编辑并排） | **重建** | `text_compare`、`FileCompareView` | M3 |
| 11 | Markdown 只读渲染 | **直接替代** | 预览、文档面板 | M1 |
| 12 | Markdown 编辑（WYSIWYG） | **降级**（源码 + 预览） | `markdown-editor` | M3 |
| 13 | Mermaid / KaTeX | **砍掉 / 降级**（预渲染） | markdown 预览 | M4 |
| 14 | 图片编解码 / 转换 / 色盲矩阵 | **重建（中）** | `ImageConverter`、`ColorBlindnessSimulator` | M2–M3 |
| 15 | 二维码生成/识别 | **重建（小）** | `QrcodeTool` | M2 |
| 16 | 视频转 GIF | **降级 / 砍**（需 ffmpeg sidecar） | `VideoToGif` | M4 |
| 17 | PDF 渲染/搜索/缩略图 | **重建（重）** | `pdf/*` | M3 |
| 18 | PDF 标注/表单编辑 | **降级** | `pdfForm.ts`、`pdfOverlay.ts` | M4 |
| 19 | Office 只读（xlsx/docx） | **重建（中）** | `office/*` | M3 |
| 20 | Office 编辑 / pptx | **砍掉** | `office/*` | M5 |
| 21 | 拖放文件（OS → 工具） | **重建（薄）** | 全部 `acceptFileDrop` 消费方 | M2 |
| 22 | 分栏 / Resizable | **直接替代** | 全仓库工具主区 | M1 |
| 23 | 无头测试基座 | **直接替代 + 自建断言层** | 全仓库测试 | M1 |

#### 里程碑建议

- **M1（基座）**：virtual_list/uniform_list、Resizable、TextView 只读、测试骨架、字体注册、theme 映射。
- **M2（表格 + 编辑器壳 + 列表）**：§2 表格委托、§3 列表、§4 树、§5.1 编辑器壳（只读+基础编辑）、截断/测量缓存、拖放。
- **M3（diff + 富文本 + 图像 + PDF/Office 只读）**：§6、§7、§8、§9（pdfium + calamine）。
- **M4（高级编辑）**：多光标、折叠、LSP、PDF 标注降级、ffmpeg。
- **M5（收尾）**：pptx 砍掉收尾、拖出窗口、dock 可选增强。

---

### 附：待验证清单（附验证命令）

| # | 待验证项 | 验证命令 / 方法 |
| --- | --- | --- |
| 1 | `comp:tree.rs` / `comp:sidebar/` 的实际构造函数与 API | `grep -n "pub fn \|pub struct" ~/.cargo/registry/src/*/gpui-component-0.11.0/src/tree.rs`；`ls .../src/sidebar/` |
| 2 | `resizable` 的 `ResizablePanelGroup` 对位 API | `grep -rn "pub struct\|pub fn " .../gpui-base-0.11.0/src/resizable/` |
| 3 | `component::list` 是否内部虚拟化 | 读 `.../gpui-component-0.11.0/src/list/`；或看 `virtual_list` 是否为唯一虚拟化入口 |
| 4 | `ScrollHandle` 的完整方法（offset/set_offset/viewport） | `grep -n "pub fn " .../gpui-pre-0.3.14/src/elements/div.rs | sed -n '/4347/,/4600/p'` |
| 5 | `TableState` 粘性表头实现与 `header_row_height` 行为 | 读 `comp:table/state.rs:2100-2230` |
| 6 | `EditorState` 的文本读写/软换行/EOL/折叠 API | `grep -n "pub fn " .../gpui-component-0.11.0/src/input/state.rs` |
| 7 | IME 组合输入的测试提交路径 | `grep -rn "handle_input\|EntityInputHandler" .../gpui-pre-0.3.14/src/app/test_context.rs` |
| 8 | `pdfium-render` / `mupdf` / `docx-rs` / EXIF crate 的版本与许可 | `cargo search pdfium-render`、`cargo add --dry-run`（需联网） |
| 9 | syntect vs tree-sitter 高亮质量与语言覆盖 | 用 Qraft 的 20 个代表语言做截图对比 |
| 10 | `TestAppContext` 事件模拟方法清单 | `grep -n "pub fn simulate" .../gpui-pre-0.3.14/src/app/test_context.rs` |
| 11 | `comp:diff` 的 Split/Unified 开关与是否支持行内高亮 | `grep -n "pub fn \|pub struct" .../gpui-component-0.11.0/src/diff/` |
| 12 | `plot`/`chart` 的公开 API | `grep -rn "pub fn \|pub struct" .../gpui-base-0.11.0/src/plot/ .../gpui-component-0.11.0/src/chart/` |
| 13 | 视频抽帧是否必须 ffmpeg（GPUI 无 video 解码） | 确认 `image`/`gif` crate 不提供容器解复用；评估 ffmpeg sidecar 体积 |
| 14 | `build_with_text_system` 的第三个参数真实类型 | 读 `pre:app/test_context.rs:150-175` |
| 15 | `TextSystem::add_fonts` / `PlatformTextSystem::add_fonts` 的完整签名与返回类型 | `grep -n "fn add_fonts" -A4 .../gpui-pre-0.3.14/src/text_system.rs .../gpui-pre-0.3.14/src/platform.rs` |
| 16 | `TreeItem` 的构造方法与字段（图标/禁用/自定义数据） | `sed -n '40,115p' .../gpui-base-0.11.0/src/tree.rs` |
| 17 | `EditorState` 是否支持软换行、EOL(LF/CRLF)、折叠区间 | `grep -n "soft_wrap\|line_wrap\|eol\|fold" .../gpui-component-0.11.0/src/input/*.rs` |

