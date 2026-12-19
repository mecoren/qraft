# 02a · 壳层与交互：React/Tauri → GPUI Kit 0.11 API 映射与坑

> 范围：应用/窗口模型、32px 自绘标题栏、主题 token、对话框栈、菜单、输入与 IME、焦点/快捷键、浮层族、布局尺寸、多窗口/popout/DPI、无头测试、坑清单、35 原语总表。
> 不含：工具业务实现（见 03–07）、i18n 生成（见 02b）、系统集成（见 08）。
> 证据口径：所有 API 位置写作 `crate-版本/src/文件.rs:行`；`gpui-pre-0.3.14` 就是 Cargo 里被 rename 成 `gpui` 的那个 crate（`gpui-kit-0.11.0/Cargo.toml:275-277`）。凡未在源码中定位到的条目一律标 **待验证** 并给出验证命令。

---

## 1. 一页结论：GPUI 壳层必须抄对的 10 条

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

## 2. 应用 / 窗口模型

### 结论

- 入口三件套固定：`gpui_kit::application()` → `.run(|cx| { init(cx); open_window(...) })`（`gpui-kit-0.11.0/src/lib.rs:34-38` 官方 doc 示例，可直接照抄）。
- 退出/关闭流程**由应用自己拥有**：`open_window` doc 明确写 "Applications own quit/close actions and confirmation flows"（`lib.rs:176-178`），组件库不接管。
- 关窗有三层：`window.remove_window()`（真关，`window.rs:2742`）、`App::quit()`（退出应用，`app.rs:1349`）、`Window::on_window_should_close(...)`（拦截系统关闭请求，`window.rs:7410`）。Qraft 的"popout 关闭只关该窗口、主窗口关闭要确认"分别落在第一和第三个。
- 异步：`App::background_executor()`（`app.rs:383`）+ `cx.spawn_in(window, async move |this, cx| ...)`（组件库到处这么用，如 `root.rs:489-504`）。UI 线程阻塞没有任何补救手段，长任务必须走后台执行器。
- `cx.open_window` 返回 `Result<WindowHandle<V>>`（`app.rs:1645`）；`open_window` 包装版返回 `(AnyWindowHandle, Entity<V>)`，**要留住 Entity 才能跨窗口通信**（`lib.rs:185`）。
- 窗口尺寸/最小尺寸/DPI 都在 `WindowOptions`（`gpui-pre-0.3.14/src/platform.rs:2691-2776`），没有单独的 `WindowBuilder`。
- 窗口内状态用 `window.use_state(cx, |_, cx| ...)`（`window.rs:4792`），TitleBar 自己就这么存拖拽状态（`title_bar.rs:373-377`）；跨帧 UI 状态优先放 Entity 而不是 use_state（Argus 的经验：`Desktop` 用内联子结构持有状态，不加热路径 Entity 间接层）。
- 延迟初始化/延后绘制用 `Window::defer(cx, f)`（`window.rs:2975`），Argus 的 caption 按钮就靠 `deferred(...)` 与标题文字分层（`caption.rs:76`）。

### 映射表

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

### 最小启动骨架（可编译风格，`// 伪` 标注处需按 01b 台账补）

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

        cx.bind_keys([ /* §8 的 KeyBinding 列表 */ ]);         // app.rs:2439
        let _ = (handle, qraft);
    });
}
```

---

## 3. 32px 自绘标题栏

### 结论

- 组件库的默认标题栏是 **34px**（`title_bar.rs:20`），Qraft 要 **32px** → 必须自绘或用 `TitleBar::new().h(...)` 之外的自定义 div；`TitleBar` 的 style 只能 refine 内层 div，高度常量写死在 `382-407` 的 `.h(TITLE_BAR_HEIGHT)`，**改不了**。结论：Qraft 参考 Argus `caption.rs:39-84` 的 `title_row()` 自己写，组件库只借 `WindowControlArea` 和配色。
- 内边距：macOS 左 80px（让出红绿灯，`title_bar.rs:21-24`）；Qraft CSS 是 78px（`apps/desktop-tauri/src/styles/globals.css:1893-1895`），可直接沿用 78 或对齐 80，**两者会差 2px**，需在 M9 截图对照里定稿。
- Windows 窗控按钮尺寸：组件库实际 34×34（`title_bar.rs:252`，宽高都用 `TITLE_BAR_HEIGHT`）；Qraft 现状 46×32（`globals.css:2029-2041`，`apps/desktop-tauri/src/components/ui/window-controls.tsx:93`）；Argus 也是 46×32（`caption.rs:14-15`）。**Qraft 保持 46×32**，不要用组件库的 `WindowControls`（它按 34px 方按钮画）。
- 拖拽：两种实现二选一 —— (a) 组件库式，整条标题栏注册 `WindowControlArea::Drag`（`title_bar.rs:462-471`），鼠标按下时若控件未 `prevent_default` 则 `should_move = true`（`419-433`），移动时 `window.start_window_move()`（`440-454`）；(b) Argus 式，`on_mouse_down(Left)` 只调 `GlobalState::suppress_text_selection(cx)` 防止拖出文本选区的鬼影（`caption.rs:52-58`）。推荐 (a)，因为 (a) 顺带解决"拖拽中不要选中文本"。
- 双击最大化：Windows 由原生 caption 区处理；macOS 显式 `window.titlebar_double_click()`（`title_bar.rs:411-413`）；Linux `window.zoom_window()`（`408-410`）。Qraft 现在完全依赖 Tauri 内置（`Titlebar.tsx:6-10` 注释），迁移后**三个平台都要显式写**。
- 中心标题必须绝对定位：Qraft `.titlebar-center` 用 `position:absolute; left:50%; transform:translateX(-50%)` + `pointer-events:none`（`globals.css:1970-1983`）。GPUI 里用 `div().absolute().left_0().right_0().flex().justify_center().pointer_events_none()` 包一层，子元素再 `.pointer_events_auto`（`globals.css:1980-1983` 的 `> * {pointer-events:auto}` 对应用法）。
- 标题文字不能被拖拽/选中：`text_ellipsis()` + `min_w_0()` + `overflow_hidden()`；Argus 用 `.min_w_0().flex_grow(1.)` 撑满拖拽区（`caption.rs:59-67`）。
- popout 变体：popout 窗口只需 `TitleBar::window_options()` 的 `titlebar: Some(...)` 一致 + 左侧不显示工具菜单栏（`Titlebar.tsx:48-49` 的 `hasMenus` 条件）+ 窗控按钮三件套保留；**不需要**第二套窗口类。

### 映射表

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

## 4. 主题 token 映射

### 结论

- Qraft 的 7 套主题不是 7 个 palettes 而是 **同一套 token 名 × 4 个色相 × 亮/暗**：`globals.css:46-53`（hue 264）、`202-209`（220）、`270-277`（25）、`338-345`（162）、`406-412`（另一套）+ `.dark` 变体（`133-140`）。映射到 GPUI 就是**一个 `Theme` + 7 组 `ThemeConfig`**，切换时 `Theme::change(mode, ..)` 后覆盖 token。
- 注入方式（Argus 已验证）：`Theme::change(mode, Some(window), cx)` → 取 palette → `let theme = Theme::global_mut(cx)` → `let mut tokens = theme.semantic_tokens()` → 逐字段赋色 → `theme.apply_semantic_tokens(&tokens)` → 再直接改 `theme.colors.*` 覆盖组件私有角色（`Argus/src-gpui/src/frontend/theme.rs:206-262`）。
- 语义层只覆盖 16 个 token（`background/foreground/surface/surface_foreground/primary/primary_foreground/secondary/secondary_foreground/muted/muted_foreground/accent/accent_foreground/destructive/destructive_foreground/border/input/ring`，见 `theme.rs:225-253` 实际赋值项），其余 60+ 个 `ThemeColor` 字段必须直接写 `theme.colors.*`（`theme/theme_color.rs:61`）。
- 圆角/字体/间距走 token 而非散落数字：`Theme::{radius,radius_lg,window_radius,font_size,mono_font_size}`（`theme/mod.rs:162-231`）、`radius_tokens()`（`595`）、`spacing_tokens()`（`606`）、`typography_tokens()`（`610`）。Qraft 的 `--radius-sm` 等要落进 `ThemeConfig.radius`（默认 6，`schema.rs:70`）与 `radius.lg`（默认 8，`schema.rs:73`）。
- 强调色：Qraft 每个 palette 用 `--primary`（= `sidebar-primary`），GPUI 侧落到 `tokens.colors.primary` / `primary_foreground`；**没有"blue 主题"这种第二套强调色机制**，强调色就是 primary 本身（Argus 额外支持用户自定义 accent：`theme.rs:235-241` 在 palette 之后覆盖 primary）。
- **OKLCH 已有现成换算（2026-12-03 核实，修正本节旧判断）**：gpui-pre 只有 `rgb()/rgba()`（`gpui-pre-0.3.14/src/color.rs:14/20`），但 gpui-component 0.11 提供 `theme::color::oklch(lightness: f32, chroma: f32, hue: f32) -> Hsla`（`gpui-component-0.11.0/src/theme/color.rs:149`，OKLab→linear sRGB→sRGB，逐通道裁剪，无 alpha）。因此生成期**不必自研 OKLab 公式**：生成 `oklch(L, C, H)` 常量即可，含 `/ N%` 的 token 生成 alpha 并套 `Colorize::opacity(a)`；`color-mix()` 仍需生成期按 CSS 规则求值（Qraft 的 `--sidebar-layer` 等 token 涉及）。兜底：M0 抽样与 WebView2 实测差 >1 个 8bit 步进时切 `--srgb` 生成模式（登记 DIFF-THEME-02）。
- 生成方案：`scripts/gpui-theme.ts`（输入 `apps/desktop-tauri/src/styles/globals.css`）→ 输出 `apps/desktop-gpui/src/theme/tokens.rs` + `tokens.golden.json`；CI 以 `--check` 模式跑 diff。校验抽样三处：`--background`、`--primary`、`--sidebar-layer`（后者本身是 `color-mix`，`globals.css:92`），断言 Rust 常量与 golden 相等。
- 暗/亮切换：`Theme::change` 接受 `impl Into<ThemeMode>`（`theme/mod.rs:408`），`ThemeMode::from(WindowAppearance)` 已实现（`856-863`），系统跟随用 `Theme::sync_system_appearance(window, cx)`（`374`）。写在 `on_window_should_close` 旁边监听外观变化即可（**待验证**：外观变化事件的具体 API，`rg -n "on_appearance|WindowAppearance" gpui-pre-0.3.14/src/window.rs`）。
- 组件库文案语言是全局 rust-i18n（`gpui-component-0.11.0/src/lib.rs:126,155-162`），切换 Qraft 语言时必须同步 `gpui_kit::component::set_locale("zh-CN")`，否则菜单/对话框里的 "OK/Cancel" 是英文。

### 映射表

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

### 生成脚本契约

```
输入  apps/desktop-tauri/src/styles/globals.css            # :root[data-palette=X] 与 .dark 块里的 oklch()/color-mix()
处理  oklch→sRGB（culori 或内联 12 行实现）；color-mix(in srgb, A p%, B) → 加权平均
输出  apps/desktop-gpui/src/theme/tokens.rs   # pub const PALETTES: [Palette; 7]，每项 { light: RawPalette, dark: RawPalette }
      apps/desktop-gpui/src/theme/tokens.golden.json
校验  cargo test -p qraft-gpui theme::golden   # 抽样 --background/--primary/--sidebar-layer 三点
      pnpm gpui-theme --check                  # CI 里 diff 生成物，防手改
```

---

## 5. 对话框栈

### 结论

- 三种入口：`WindowExt::open_dialog(cx, build)` / `open_alert_dialog`（`window_ext.rs:75,101`）、`WindowState::open_dialog`（`root.rs:392`）、`window.close_dialog/close_all_dialogs`（`window_ext.rs:112,115`）。日常只用 trait 版。
- **"同时只开一个"不是框架强制**，`active_dialogs` 是 `Vec`（`root.rs:414`）——框架支持嵌套栈，Qraft 的"只开一个"是产品规则，映射成"设置/关于/重命名共用一个 `ModalKind` 枚举槽位，打开前先 `close_dialog`"（照 01b 台账的 DIA-### 逐条落）。
- **Esc 只关顶层**由 `close_dialog_internal` 的 `rposition(|dialog| !dialog.closing)` 保证（`root.rs:435-438`）：只找最后一个未在退场的对话框，天然是栈顶。
- **焦点归还自动**：`open_dialog` 存旧 focus handle（`root.rs:400-409`），`close_dialog` 恢复（`464-470`）；有退出动画时用 `defer_close_dialog`（`472-508`），且"动画期间开了新对话框就不恢复焦点"（`498-501`）。这条直接对 Qraft 的"关闭设置面板后焦点回原按钮"。
- **遮罩**：`Dialog::overlay(bool)` / `overlay_closable(bool)`（`dialog/dialog.rs:537,545`），默认点遮罩可关；Qraft 的"点遮罩关闭设置"保持 true，"破坏性确认框"设 false。
- **投影保留**：对话框用 `dialog_shadow(visibility)`（`dialog/dialog.rs:354,913`），且遮罩 + 投影是 Argus 明确保留的一档（`Argus/docs/design/window.md` 浮层与投影段）。
- **键盘**：`Dialog::keyboard(bool)`（`551`）控制对话框是否吃键盘；`close_button(bool)`（`494`）控制右上角 X；`centered()`（`507`）居中；`w/width/max_w`（`517/525/531`）定宽。
- **`DialogButtonProps` 是"页脚按钮组"的唯一正路**：`ok_text/ok_variant/cancel_text/cancel_variant/show_cancel/on_ok/on_cancel`（`dialog/dialog.rs:60-103`），接 `button_props(...)`（`449`）；自己拼 `footer()`（`433`）会丢按钮序与默认样式。
- **最重的坑**：`open_dialog` 的 build 闭包是 **render closure**，图层重建会重跑；`InputState`/子 Entity 必须在 open 前建好（`window_ext.rs:40-56`），并且"初始焦点只在 builder 第一次调用时设"（`52-56`）。Qraft 的重命名输入框、命令面板输入框全部踩这条。

### 映射表（DIA-### 待 01b 回填）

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

## 6. 菜单 / 右键菜单

### 结论

- 顶层菜单不是独立组件，而是 `PopupMenu` 的 `Vec<PopupMenuItem>`：`PopupMenuItem::{new, element, submenu, separator, label, icon, action, disabled, checked, on_click, link}`（`menu/popup_menu.rs:77-220`）。子菜单是 `PopupMenuItem::submenu(label, Entity<PopupMenu>)`（`108`）——**子菜单必须是 Entity**，不是闭包。
- 两个使用姿势：(a) 结构式 `.menu(label, Box<dyn Action>)` 一串便捷法（`483-643`），适合工具菜单栏；(b) 数据式 `PopupMenu::build(...)`（`372`）+ `.item(...)`（`748`），适合"分类动态菜单"（01b 的 `SHELL-###` 工具菜单栏正是这种）。
- 快捷键 label：`PopupMenuItem::action(...)`（`151`）自动从 keymap 取 keystroke 显示；手动要 label 时用 `.element(...)` 自绘 `Kbd`（`kbd.rs:33`）。
- 禁用/选中/危险：`.disabled(bool)`（`167`）、`.checked(bool)`（`186`，带勾选标记，配合 `.check_side(Side)` `471`）；**没有 "danger" 变体**——危险项靠自绘 `element` + `theme.colors.danger` 文字色，或统一不加特殊色（Qraft 现状也没有）。
- 右键菜单：`ContextMenu::new(id, element)`（`menu/context_menu.rs:57`），包住任意元素后 `on_right_click` 弹 `PopupMenu`；Argus 走的是**系统原生**右键菜单（`AGENTS.md` 明说，且显示前 `SetForegroundWindow`）——两条路 Qraft 都要评估，工具内 Monaco 右键菜单建议自绘（`monaco-context-menu.tsx:194`）。
- 浮层惯例：菜单容器由 `Popover::appearance(false)` 交出背景/边框/投影（`menu/dropdown_menu.rs:112-113`），面板自己画；这与 Argus"菜单关投影"一致，**但组件库默认仍会画 ring/shadow**（`popover.rs:101`），要彻底关得自绘容器。
- 菜单导航（方向键/Esc/进子菜单）由 `PopupMenu` 的 `action_context(FocusHandle)`（`387`）+ 全局 keymap 提供，不需要自己写；`scrollable(bool)`（`465`）、`max_h`（`459`）用于长工具列表。
- 候选坑：`PopupMenu` 的 `min_w/max_w/max_h` 收 `Pixels`（`445-459`），菜单宽度不能按内容自适应到超过 max_w，Qraft 工具名很长（如"文件夹分析器"）要 `max_w(px(320.))` + `text_ellipsis`。

### 映射表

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

## 7. 输入与 IME

### 结论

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

### 映射表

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

## 8. 焦点 / 键盘 / 快捷键

### 结论

- Action 用 `gpui_kit::actions!` 宏定义（`lib.rs:53-81`），**不要**直接 `#[derive(gpui::Action)]`——facade 场景下 `gpui::Action` 路径不解析（`lib.rs:47-51` 注释原文）。
- 注册：`cx.bind_keys([KeyBinding::new("ctrl-shift-p", TogglePalette, Some("Qraft"))])`（`app.rs:2439`）；`KeyBinding::new` 在 `keymap.rs`（`rg -n "impl KeyBinding" -A20 .../keymap.rs` 可定位精确行，本文件**待验证**行号）。
- 全局 vs 局部：`KeyBinding::new(stroke, action, context: Option<&str>)` 的第三个参数是 context 名；`None` = 全局。Qraft 的 `useShortcut` 目前是 window 级（`App.tsx:460-487`），映射成 `Some("Qraft")` 全局 + 工具内 `Some("Qraft > Editor")` 局部两层。
- 焦点：`cx.focus_handle()`（`app.rs:3268`）建 handle，元素 `.track_focus(&handle)`；`FocusHandle::focus(window,cx)` 主动聚焦，`window.focused(cx)` 读当前（`root.rs:400` 用法）。对话框栈已接管"还焦点"，业务代码只在新面板打开时抢焦点。
- Tab 焦点环：需要元素支持 `tab_stop`/`tab_index`（`Checkbox::tab_stop` `checkbox.rs:131`、`Input::tab_index` `input/input.rs:420`、`Switch` `switch.rs:126`）；容器级没有"tab 组"，靠 `tab_index` 排序或自己写 keymap。
- 快捷键冲突：后注册覆盖先注册（同 context）；Qraft 现状是"后注册的 useShortcut 覆盖 + Esc 分支按优先级 if/else"（`App.tsx:471-487`），迁移后建议保留**单一 `ClosePanel` action** + 内部优先级链，避免多个 `Esc` binding 互相遮挡。
- `Esc` 语义要与对话框/输入框协作：Argus 的规则是"弹窗、菜单与已聚焦的输入框优先处理按键"（`docs/architecture/frontend.md`）。落地为：`ClosePanel` 先查 `window.has_active_dialog(cx)`（`window_ext.rs:109`）→ 再查 `has_focused_input`（`141`）→ 最后走视图回退。
- 键位提示渲染：`Kbd::new(Keystroke)`（`kbd.rs:33`）或 `Kbd::binding_for_action(action, cx)`（`kbd.rs:60`）从 keymap 反查 → 菜单/命令面板的快捷键 label 用它，不要手写 "Ctrl+Shift+P"。

### 映射表

| 主题 | Qraft 现状（file:line） | GPUI 0.11 API（源码位置） | 写法/坑 | 里程碑 |
| --- | --- | --- | --- | --- |
| Action 定义 | `apps/desktop-tauri/src/hooks/useShortcut.ts`（字符串 id + handler） | `gpui_kit::actions!(qraft, [ToggleSidebar, OpenSettings, ...])` `gpui-kit-0.11.0/src/lib.rs:53-81` | 用 facade 宏；不要 derive gpui::Action（`lib.rs:47-51`） | M0 |
| 注册 | `useShortcut(id, fn)` 各处 | `cx.bind_keys(impl IntoIterator<Item=KeyBinding>)` `app.rs:2439` | 启动时一次性注册全部；运行期改键位需重绑 | M0 |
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

## 9. 浮层族

### 结论

- 五个浮层各有归属：`Tooltip`（`tooltip.rs:40`）、`HoverCard`（`hover_card.rs:19`）、`Popover`（`popover.rs:108`）、`Notification`（`notification.rs:114`）、`Sheet`（`sheet.rs:58`），另有 `Command`（`command/command.rs:60`）做命令面板。
- **Tooltip** 是"文字 + 可选快捷键 + 可选 action"：`Tooltip::new(text)`（`49`）、`.action(&dyn Action, Option<&str>)`（`75`）、`.key_binding(Option<Kbd>)`（`87`）；挂到元素上用 `.tooltip(...)` 或 `ComponentTooltip::apply(el)`（`284-286`）。Qraft 的全局 title 层（`global-title-tooltip`）应映射为**自研 tooltip overlay**（`root.rs:622-697` 那一套 press/hover 状态机）而不是 Radix 的 `title` 属性模拟。
- **HoverCard** 才有 `open_delay/close_delay`（`hover_card.rs:96,102`）；Tooltip 的延迟由 `Root` 层的 press listener 控制。**延迟敏感的这一档踩过坑**：GPUI `background_executor().timer` 在 UI 忙时晚数百毫秒（Argus AGENTS.md 第 7 条），悬停卡片要用原生定时器。
- **Popover** 是唯一带完整定位系统的：`anchor(Anchor)`（`162`）、`offset(Pixels)`（`169`）、`arrow(bool)`（`177`）、`open/default_open`（`215/205`）、`on_open_change`（`225`）、`trigger/trigger_style`（`189/238`）、`overlay_closable`（`244`）、`track_focus(&FocusHandle)`（`279`）。
- **Notification/Toast** 走 `WindowExt::push_notification(note, cx)`（`window_ext.rs:118`）+ `Notification::{info,success,warning,error,title,autohide,placement,delivery,action,on_click,on_close}`（`notification.rs:203-347`）。`delivery(NotificationDelivery)`（`297`）可只上系统通知（`.system()` `306`）/系统+应用内（`316`）。
- **Sheet** 是侧边抽屉：`Sheet::new(window, cx)`（`sheet.rs:75`）+ `.title/.footer/.size(DefiniteLength)/.resizable/.overlay/.overlay_closable/.on_close`（`93-129`）；`open_sheet_at(placement, cx, build)`（`window_ext.rs:30`）指定左右。Qraft 的"历史面板"适合 Sheet（`App.tsx:526-528` 现在是 view）。
- **投影惯例**：菜单/下拉/悬浮提示/通知用背景+边框分层、**显式关投影**；对话框保留遮罩+投影（Argus `docs/design/window.md`）。组件库默认与这条相反（Popover/Tooltip 都带 shadow，`popover.rs:101`/`tooltip.rs:125`），要逐个关：Popover 用 `appearance(false)`，Tooltip 需 `.shadow(vec![])` 覆盖（**待验证** Tooltip 是否吃 Styled::shadow，`tooltip.rs:93 impl Styled`）。
- 关投影的动机是**渲染环境兼容**：部分 NVIDIA 设备在半透明页面上画浮层投影会出现亮色光晕（Argus `window.md` 记录：RTX 4080 SUPER、4K、150%、HDR 关）。Qraft 若放弃 Mica/透明底，这条可放宽为"视觉统一"。
- **动画**：菜单/子菜单关闭直接消失、无退场动画；下拉 167ms 减速展开 / 83ms 匀速收起（Argus `window.md`）。GPUI 侧对应 `dialog::entrance`（`dialog/entrance.rs`）与 `popover` 的 delta 曲线（`popover.rs:55-64` 注释解释为何阴影也要随动画）。

### 映射表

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

## 10. 布局与尺寸

### 结论

- 布局是 `div()` 的 flex 族 + `px()/pct()/rems()` 数值：`flex`、`flex_row`、`flex_col`、`items_center`、`justify_between`、`gap_1`、`p_3`、`size_full`、`h(px(32.))`、`w(pct(100.))`。**没有 className，没有 `cn()`**——所有条件样式靠 `if` 分支或 `.map()`（`title_bar.rs:392-403` 的写法）。
- 关键尺寸直接写字面量：32px 标题栏（Qraft）、224/56px 侧栏（`Sidebar.tsx:402` 的 `w-56`、`:338` 的 `w-14`）、46×32 窗控（`globals.css:2029-2041`）。建议建 `const SIDEBAR_W: f32 = 224.; const SIDEBAR_COLLAPSED: f32 = 56.; const TITLEBAR_H: f32 = 32.;` 集中在 `layout/dims.rs`。
- 三栏骨架：`div().flex().flex_col().size_full()` → 标题栏 `flex_shrink_0` → `div().flex().flex_1().min_h_0()` → 侧栏 `flex_shrink_0` + 主区 `flex_1().min_w_0()`。**`min_h_0`/`min_w_0` 必须带**，否则长内容撑破（Qraft CSS 同款 `min-h-0`/`min-w-0`，`App.tsx:500,502,510-528`）。
- 页面保活：Qraft 用 `display:none` 保留四个页面的 DOM/state（`App.tsx:506-528`）。GPUI 对应做法是把每个页面做成 Entity 常驻、只在渲染树里 `if view == X { child }` 挂一个——Entity 不 drop 状态就不丢。**没有 `display:none`**。
- 分栏：`h_resizable(id)` / `v_resizable(id)`（`resizable.rs:29,34`）+ `ResizablePanelGroup`（`lib.rs:114` 导出）。Qraft 的 `ResizablePanelGroup`（`ui/resizable.tsx:98`）语义一致，注意组件库的尺寸单位与默认 min 值。
- 滚动：`overflow_y_scroll()` + `ScrollHandle`；`component::scroll::scrollable` 提供样式化滚动条。**溢出内边距会被算成可滚动范围**（Argus AGENTS.md 坑 5），需要边界时读 `ScrollHandle::bounds()`。
- Sidebar：`Sidebar::new(id)`（`sidebar/mod.rs:250`）+ `.side(Side)`（`266`）+ `.collapsible(SidebarCollapsible)`（`276`）+ `.collapsed(bool)`（`282`）+ `.header/.footer/.child/.children`（`288-306`）；折叠按钮 `SidebarToggleButton`（`314`）+ `.on_click`（`356`）。Qraft 的 224↔56 切换用 `.collapsed(bool)` 驱动，宽度差异由内容自己定（组件库不强制 56）。
- Tab 条：`TabBar::new(id)`（`tab/tab_bar.rs:68`）、`.max_width(Pixels)`（`133`）、`.track_scroll(&ScrollHandle)`（`143`）；工具配置栏的分段控件用 `TabBar::segmented()`（`107`）+ `Tab::new().label(..)`（`tab/tab.rs:623,628`）。
- `grid_layout` / `dock` 模块存在（`gpui-component/src/lib.rs:51,48`），但 Qraft 是纯 flex 布局，不需要。

### 映射表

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

## 11. 多窗口 / popout / 窗口状态 / DPI

### 结论

- 每个窗口独立 `open_window`（`lib.rs:181`），独立 Root、独立对话框栈、独立主题响应。跨窗口共享状态只能靠 **Entity + 事件** 或后台任务/通道，没有 React 的 context/store 自动穿透。
- 推荐模型：`AppState` 做成 `Entity<QraftGlobal>`（持有 favorites/recents/theme 等），各窗口持有 `Entity<QraftGlobal>` 的克隆 + `cx.subscribe`；`WeakEntity`（见 §2 概念）用于回调里避免循环引用。
- 窗口 bounds 持久化：`WindowOptions::window_bounds: Option<WindowBounds>`（`platform.rs:2695`，`Some(WindowBounds)` 会同时给出状态和 restore 尺寸）；读回当前用 `window.bounds()`（**待验证**行号：`rg -n "pub fn bounds\(" gpui-pre-0.3.14/src/window.rs`）；写盘沿用 Rust 侧 `crates/qraft-tauri/src/shell/window_state.rs` 的 JSON 结构（已发布数据契约，别改格式）。
- popout 六个窗口（`SHELL-###`）：每个都要自己的 `WindowOptions`（尺寸来自 `CatalogEntry.popoutSize`，缺省 900×640）+ `TitleBar::window_options()`；**不要**共用主窗口的方案常量。
- DPI：`Window::scale_factor()`（`window.rs:3494`）；逻辑像素单位就是 `Pixels`，布局写逻辑像素即可，不需要手动乘 scale。截图核对 100%/200% 时比对的是**逻辑布局**是否一致（位置/尺寸），不是物理像素。
- `WindowOptions::display_id`（`platform.rs:2753`）把窗口开在指定显示器；多显示器 popout 要传当前主窗口所在 display，否则会跳到主屏。
- macOS 原生 tab 分组：`tabbing_identifier`（`platform.rs:2772`）；Qraft 不需要（popout 是独立窗口）。
- 100%/200% 截图核对方法：`WindowKind::PopUp` 有 **7px 不可见边框**（Argus AGENTS.md 坑 3），必须按客户区算尺寸；验证时用 `window.bounds()` + `window.scale_factor()` 双读，或直接用 Argus `tools/window-probe`（`docs/development/gpui/verification.md`）抓图，不要用系统截图工具按窗口矩形裁。

### 映射表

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

## 12. 无头 UI 测试

### 结论

- 测试宏用 `#[gpui_kit::test]`（`gpui-kit-0.11.0/src/lib.rs:124-128`，`pub mod test` 需 `test-support` feature）；**不要** `use super::*`——glob 会把 GPUI 的 `test` 宏拖进来遮蔽标准 `#[test]`，报错 "recursion limit reached while expanding `#[test]`"，改逐项导入（Argus AGENTS.md 坑 1，`lib.rs:98-99` 注释同义）。
- 测试入口形态：`#[gpui_kit::test] fn t(cx: &mut TestAppContext)`，窗口用 `cx.add_window(...)` 或 `cx.update(|window, cx| ...)`（**待验证**精确签名：`rg -n "impl TestAppContext" -A40 ~/.cargo/registry/src/index.crates.io-*/gpui-pre-0.3.14/src/test_context.rs`；组件库自测可参考 `title_bar.rs:500-511` 的 import 组合）。
- 断言分四层：状态（Entity 读值）、焦点（`window.focused(cx)`）、布局几何（元素 bounds，用 `canvas().absolute().inset_0()` 当锚点而不是 `on_prepaint` 探针——Argus AGENTS.md 坑 6）、颜色（读 `Theme::global(cx).colors.*`，不要截图比色）。
- 组件库自带 `test_support()` 标记（如 `title_bar.rs:238` 的 `.test_support()`），配合 Argus 的 `TestSupportExt`（`lib.rs:215`）可做 fluent 观察；非 test 构建 inert。
- 拖拽模拟：Argus 的 `drag` 简写 = 悬停+按下+分步移动+松开（`verification.md`）；GPUI 测试里对应多次 `simulate_mouse_move`（**待验证**方法名）。
- 定时器：测试里 `cx.background_executor().timer(..)` 要走 `cx.advance_time`/`run_until_parked`（**待验证** API 名）；敏感延迟别在测试里用真实 sleep。
- 游戏规则：**布局几何断言优先于视觉快照**。Qraft 的 32px/224px/56px/46×32 全部可以写成纯几何断言，比截图稳。
- CI：`cargo test -p qraft-gpui --features test-support`；主题生成物的 golden 断言也放在这一层（§4）。

### 映射表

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

### 测试骨架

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

## 13. 坑清单（每条注明来源）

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
| 17 | `KeyBinding` context 名不匹配 | 快捷键静默不触发 | context 与 `.key_context("...")` 严格一致 | `app.rs:2439` + gpui keymap 语义（**待验证**） |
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

## 14. React → GPUI 组件映射总表（35 原语）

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

## 附：待验证清单（M0 阶段逐条关闭）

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
