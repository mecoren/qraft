# 03b · 系统能力 → GPUI service 层映射

> 适用：M8「系统集成与发布」的实施与验收。本文只写**命令 / 事件 / 路径 / API 级**映射与坑，不重复 `00-master-plan.md` §4.7 的能力取舍与 §7 的双壳策略。
>
> 证据约定：`file:line` 均为本仓库 `<repo>/<path>` 或本机 `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/<crate>-<ver>/...` 实际读取所得；GPUI 相关行号以 **gpui-pre 0.3.14** 为准（`gpui-kit 0.11.0` 的 `Cargo.toml` 把 `gpui-pre` 钉在 `=0.3.14`，见 §8.1），`.spec.md` 已核实清单之外的 API 若未读到源码一律标「待核实」。

## 0. 系统能力总览

Qraft 实测**存在**的系统能力共 13 类（不含托盘 / 全局热键 / 开机自启 / 系统通知 / 深链——这五项在 `Cargo.toml` 与 `apps/desktop-tauri/src-tauri/src/main.rs` 中均无插件与调用，见 §9 `SYS-041`）。

| # | 能力 | Tauri 实现（plugin + file:line） | GPUI 目标（crate / 模块） | 里程碑 | 状态 | 详见 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 单实例 | `tauri-plugin-single-instance 2`（`Cargo.toml:24`）+ `lib.rs:90-104` | 自研 `services/system/single_instance.rs`（`windows` crate：`CreateMutexW`/`FindWindowW`/`WM_COPYDATA`） | M8 | 待实现 | §1 |
| 2 | 文件关联 | `tauri.conf.json:46-229`（26 组 / 40 扩展名）+ `windows/installer.nsi:719-725` + `windows/installer-hooks.nsh:20-81` | 安装器脚本沿用 NSIS；运行时只消费 argv（`services/system/file_open.rs`） | M8 | 待实现 | §2 |
| 3 | 拖放（外部→应用） | `lib.rs:358-392` + `shell/file_open.rs:401-440` + `commands/fs.rs:998-1037` | `on_drop::<ExternalPaths>`（gpui-pre 已实测存在）→ 同一 `ScopedPaths` 授权表 | M1 窗口级 / M8 完整 | 待实现 | §2 |
| 4 | 窗口状态 | `tauri-plugin-window-state 2`（`Cargo.toml:22`）+ `lib.rs:106-112` | 自研 `window_state.rs`，读写同格式 `.window-state.json` | M1 | 待实现 | §3 |
| 5 | 多窗口（每工具一窗，非固定 6 个） | `lib.rs:205-228`（关闭握手）、`lib.rs:356-361`（销毁回传）、`apps/desktop-tauri/src/lib/popout-window.ts:78-113` | `gpui::open_window`（`gpui-kit-0.11.0/src/lib.rs:181-196`）+ 自研窗口注册表 | M2 / M6 | 待实现 | §3 |
| 6 | 自绘标题栏 | `apps/desktop-tauri/src/components/layout/Titlebar.tsx:56/65`、`apps/desktop-tauri/src/components/ui/window-controls.tsx`、`globals.css:1879` | `component::title_bar` + `WindowControlArea`（`gpui-pre/src/elements/div.rs:773`） | M1 | 待实现 | §3 |
| 7 | 更新器 | `tauri-plugin-updater 2`（`Cargo.toml:21`）+ `tauri.conf.json:267-274` + `commands/app.rs:204-355` | 首版 `services/system/updater.rs`（`ureq` + `semver` + 打开下载页）；自动安装 M8 后半 | M8 | 降级 | §4 |
| 8 | 剪贴板 | `tauri-plugin-clipboard-manager 2`（`Cargo.toml:19`）+ `commands/clipboard.rs:17-70` | `App::read_from_clipboard` / `write_to_clipboard`（gpui-pre 原生） | M2 / M8 | 待实现 | §5 |
| 9 | 系统对话框 | `tauri-plugin-dialog 2`（`Cargo.toml:18`）+ `commands/fs.rs:598-620/753-800/858-880` | `rfd 0.17`（`%TEMP%` 下已缓存 0.17.2）+ 后台线程 + `AsyncApp` | M2 | 待实现 | §5 |
| 10 | Shell 打开 | `tauri-plugin-shell 2`（`Cargo.toml:20`）+ `commands/app.rs:76-109` | `ShellExecuteW` / `Command`（`services/system/shell_open.rs`） | M2 | 待实现 | §5 |
| 11 | 字体枚举 | `commands/font.rs:36-136`（DirectWrite） | **GPUI 内置** `TextSystem::all_font_names()`（`gpui-pre/src/text_system.rs:290`） | M2 | 待实现 | §5 |
| 12 | 背景材质（Mica） | `window-vibrancy 0.8`（`Cargo.toml:82`）+ `lib.rs:195-205` | `WindowBackgroundAppearance::MicaBackdrop`（`gpui-pre/src/platform.rs:2989`） | M1 | 待实现 | §7 |
| 13 | 数据路径 | `lib.rs:119-129`（`app_config_dir`/`app_data_dir`） | `services/system/paths.rs` 硬编码 `%APPDATA%\cn.wait.qraft` | M1 | 待实现 | §6 |

---

## 1. 单实例与启动参数

### 1.1 Tauri 现状（逐行）

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-001 | 命名互斥抢主实例 | `apps/desktop-tauri/src-tauri/src/main.rs:90`；`tauri-plugin-single-instance-2.4.5/src/platform_impl/windows.rs:66-80` | `CreateMutexW(null, TRUE, "{identifier}-sim")`，`GetLastError()==ERROR_ALREADY_EXISTS` 判第二实例 | 同语义 `CreateMutexW`，名字改 `cn.wait.qraft-gpui-sim` | M8 | 待实现 |
| SYS-002 | 第二实例 argv 转发 | `windows.rs:82-118` | `FindWindowW("{id}-siw")` → `WM_COPYDATA`（`dwData=1542`）传 `cwd` 与 argv 的拼接串（`\0` 结尾） | 同协议可复用；或改命名管道，见 1.3 | M8 | 待实现 |
| SYS-003 | 激活第一实例窗口 | `apps/desktop-tauri/src-tauri/src/main.rs:92-96` | 回调里 `unminimize()` + `show()` + `set_focus()` | （转到第一实例并聚焦相关窗口） | M8 | 待实现 |
| SYS-004 | 双壳互斥隔离 | 同上（名字含 identifier，两壳同为 `cn.wait.qraft`） | **两壳共用同一 mutex 名 → 先启动者胜，另一个直接退出**，这是必须修的冲突 | mutex/class/window 名各带壳后缀 | M8 | 待实现 |

关键事实（必须照抄的语义，不是设计自由）：

1. 插件在 `lib.rs:90` 以 `init(|app, args, _cwd| …)` 注册；`args` 是**已剔除 argv[0] 的完整参数表**，`_cwd` 是第二实例的工作目录（`windows.rs` 里 `format!("{cwd}|{args}\0")` 的第一段）。
2. 回调只做两件事：恢复/聚焦主窗（`132-136`），以及把 argv 走 `open_files_from_args`（`139-143`）灌进与「冷启动」同一条链路。**没有把 argv 转成自定义事件，也没有 new-window 逻辑**——`.spec.md` 若写「转发事件」应以此为准。
3. 第一实例子进程退出路径是 `app.cleanup_before_exit()` + `process::exit(0)`（`windows.rs:112-116`），**不建 GPUI 应用、不读配置**。GPUI 侧必须在 `main` 开头、`gpui::Application::new` 之前完成抢锁与转发，否则用户会看到一帧闪烁。
4. 隐藏消息窗的样式是 `WS_EX_NOACTIVATE|TRANSPARENT|LAYERED|TOOLWINDOW` 且 `WS_POPUP`（`windows.rs:120-160`），不能直接照抄到 GPUI 的窗口列表里——它只做消息泵，不进 App 的窗口注册表。

### 1.2 冷启动 argv 链路（与第二实例同一条）

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-005 | `argv[1]` 取路径 | `shell/file_open.rs:207-217`（`extract_file_arg_from_args`）、`:218-227`（`is_openable_file`） | 只看 `args[1]`；只接受普通文件 | `classify_arg(&str) -> Option<PathBuf>` | M8 | 待实现 |
| SYS-006 | 启动窗口不闪 | `tauri.conf.json:25`（`visible:false`）+ `lib.rs:181-193` | 先 invisible 建窗，setup 里读 argv、登记 pending，再由前端 `pullPendingOpenFiles` 拉取 | 首帧前先算 `WindowOptions`，拿到 pending 再 `open_window` | M1 | 待实现 |
| SYS-007 | 启动兜底拉取 | `commands/app.rs:181-187`（`app_pull_open_files`）、`shell/file_open.rs:131-192`（`PendingOpenFiles`） | 事件可能早于前端注册，故留一个 pull 命令；`drain_all` 取空队列 | `OpenQueue::drain()`，同一份逻辑 | M8 | 待实现 |
| SYS-008 | macOS `Opened` | `lib.rs:338-357`（仅 `file://` → `open_files_from_args`） | 只处理 file URL，http(s) 直接丢 | 非 Windows 目标，M9 可选 | M9 | 降级 |

`PendingOpenFiles` 的元素是**已读好内容的**载荷而不是路径：`PendingOpenItem::{File{path,content,encoding}, TooLarge, Pdf, Office}`（`file_open.rs:105-129`）。这解释了一个容易照抄错的点——读取发生在**启动期主线程**，前端拿到的 `OpenFilePayload`（`file_open.rs:41-58`）已经带 `content`、`encoding`、`mtime_ms`、`drop_position`。GPUI 侧同样的取舍：`OpenQueue` 存已解码内容，避免 UI 线程做 IO。

### 1.3 GPUI 等价实现

```rust
// services/system/single_instance.rs
pub struct InstanceError(&'static str);
pub enum Acquire { Primary(InstanceGuard), Secondary(SecondInstance) }
pub fn acquire(app_id: &str) -> Result<Acquire, InstanceError>;
impl SecondInstance {
    /// 把 cwd + argv 投给第一实例；内部 SendMessageW(WM_COPYDATA) 后立即退出进程
    pub fn forward(&self, cwd: &Path, args: &[String]) -> Result<(), InstanceError>;
}
```

- 只在 `main` 里调用，抢到 `Primary` 才继续 `gpui::Application::new`；`Secondary` 分支 `forward` 后 `std::process::exit(0)`。
- 消息窗的 `WndProc` 在 GPUI 主线程里跑：收到 `WM_COPYDATA` 后必须 `cx.spawn_in`/`cx.defer` 把待办交给 GPUI 事件循环，**不能在 `WndProc` 里直接 `open_window`**（重入窗口创建）。
- 双壳：`CN.wait.qraft-gpui-sim` / `-sic` / `-siw`；`SYS-004` 的验收即「先起 `qraft.exe` 再起 `qraft-gpui.exe`，两者都活着，且各自打开自己的文件」。

### 1.4 时序（抢锁先于 GPUI，全程 main 线程）

```text
Process A (#1)                  Win32                       Process B (#2)
main() / acquire()  ────────► CreateMutexW(...-sim)          main() / acquire()
                                │ NEW → PRIMARY               │ ERROR_ALREADY_EXISTS
                                │                             ├─ FindWindowW(...-siw) → hwnd
                                │ 隐藏消息窗（WS_POPUP）◄─────┤─ SendMessageW(WM_COPYDATA, "cwd|arg")
                                │                             └─ process::exit(0)
                                WndProc → OpenQueue::push
                                └─ cx.defer → open_window / 聚焦主窗
```

三个约束：① 抢锁必须在 `Application::new` 之前（第二实例不建 GPUI 上下文）；② `WndProc` 里只入队，`open_window` 一律 `cx.defer`；③ 第二实例的 `cwd` 要一并带过来，`classify_arg` 解析相对路径依赖它。

---

## 2. 文件关联、拖放与路径授权

### 2.1 注册与元数据

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-009 | 关联元数据（26 组 / 40 扩展名） | `apps/desktop-tauri/src-tauri/tauri.conf.json:46-229` | 每组 `{ext[], name, description, role:"Editor", mimeType}`；覆盖 txt/json/md/csv/pdf/doc(x)/xls(x)/ppt(x)/log/xml/yaml/toml/ini/js/ts/tsx/py/rs/go/java/c/cpp/sh/sql/vue/svelte | 原样搬进 `qraft-gpui/tauri.conf.json`（Tauri 壳继续用 NSIS 打包），GPUI 侧**不改清单** | M8 | 待实现 |
| SYS-010 | NSIS 注册表写入 | `windows/installer.nsi:719-725`（`APP_ASSOCIATE`，`{{#each file_associations}}` 模板展开）、`:854-860`（`APP_UNASSOCIATE`） | 每扩展名一条 `HKCU\Software\Classes\.<ext>` + `OpenWithProgids`；卸载反注册 | 沿用同一模板，只换 `MAINBINARYNAME`（见 §7） | M8 | 待实现 |
| SYS-011 | 右键菜单 / 默认图标 / 全类型注册 | `windows/installer-hooks.nsh:34-81` | 注册 `*`、`Directory`、`Directory\Background` 的「用 Qraft 打开」；`Applications\Qraft.exe`；24 个类型图标；`SHChangeNotify(0x08000000)` 刷 shell | 逐条保留；新增 `qraft-gpui.exe` 的 `Applications\` 条目与独立 ProgId | M8 | 待实现 |
| SYS-012 | 单实例名与 ProgId 撞车 | `installer-hooks.nsh:20-24`、`installer.nsi:719-725` | ProgId = `Qraft.<ext>` 一类，按扩展名分 | **ProgId 前缀加 `QraftGpui.`**，否则两壳互相覆盖默认程序 | M8 | 待实现 |

`installer-nsi` 之外还有一层：`tauri.conf.json:44` 把 `icons/file-assoc` 打进 resources，`installer-hooks.nsh:30-32` 的 `_Qraft_AssocTypeIcon` 写 `Software\Classes\<FileClass>\DefaultIcon`，所以 `$INSTDIR\icons\file-assoc\*.ico` 是**运行时依赖**不是可选装饰。

### 2.2 拖放与授权（Qraft 最容易被漏掉的语义）

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-013 | 平台拖放事件 → 应用 | `lib.rs:358-392`（`WindowEvent::DragDrop(DragDropEvent::Drop)`） | 每窗口监听；`position` 是**物理像素**，用 `window.scale_factor()` 除成 CSS 像素再构造 `DropPosition` | `on_drop::<ExternalPaths>`：GPUI 已把 `FileDropEvent::Entered{paths,..}` 合成 `active_drag` 再派发到落点 hitbox（`gpui-pre/src/window.rs:6175-6208`），**无需 elementFromPoint** | M1 | 待实现 |
| SYS-014 | 落点分派（编辑器 / 媒体工具 / 普通） | `apps/desktop-tauri/src/App.tsx:225`（`resolveDropElement`）、`:292/320`；`apps/desktop-tauri/src/lib/open-file-routing.ts:55-93`（`isDropInsideEditorBox` / `isDropInsideToolBox` / `MEDIA_DROP_TOOL_IDS`） | WebView2 里没有 drop 事件目标信息，只能 `document.elementFromPoint` 反查 DOM | 在 `on_drop` 的闭包内直接拿到「哪个元素被命中」——hitbox 语义天然带目标 | M1 | 待实现 |
| SYS-015 | 拖放路径授权白名单 | `commands/fs.rs:44-96`（`AuthorizedPaths`）、`:998-1037`（`fs_authorize_dropped_paths`）、`:104-112`（`validate_path`） | 内存 `Mutex<HashSet<String>>`；命中规则是「精确相等 **或** `starts_with(root)` 子树」（`:79-93`），即授权目录会连带整棵子树 | 同名 `ScopedPaths`；语义保持一致（目录递归） | M1 | 待实现 |
| SYS-016 | 授权何时失效 | `commands/fs.rs:44`（进程内 `HashSet`，**无落盘**） | 进程退出即清空；对话框选中的路径在 `fs_open_dialog`（`:753-800`）/`fs_save_bytes`（`:609` 附近）/`fs_save_text_file_encoded` 里自动 `authorize()` | 同：仅进程生命周期，不持久化 | M1 | 待实现 |
| SYS-017 | 不可直接编辑的拖入物 | `shell/file_open.rs:249-258`（`app:open-file-unsupported`）、`:71-104`（`OpenFileUnsupported` 四种 kind）、`:105-129` | 过大 / PDF / Office / 错误四类，各带 `drop_position` 让前端在落点附近弹提示 | 同一 enum 迁到 GPUI（Tauri 无关，可直接下沉 `qraft-runtime`） | M8 | 待实现 |

要点：

- `AuthorizedPaths` 的 `is_path_allowed`（`fs.rs:79-93`）用**字符串前缀**判断，不规范化大小写与 `..`——这是现状，GPUI 侧若照抄必须同样「先 `authorize` 再 `canonicalize` 存」，否则 `C:\a` 授权后 `c:\A\x` 会被拒（Windows 路径大小写不敏感）。**建议实现时统一 `dunce::canonicalize` 再比较，并把差异登记到 §9（DIFF-SYS-02）。**
- 拖放授权命令 `fs_authorize_dropped_paths` 对不存在的路径**跳过而不是报错**（`fs.rs:1008-1010` `let Ok(meta) = std::fs::metadata(&p) else { continue; }`）。
- 只有 `fs_*` 系列在 `validate_path` 上证；`fs_reveal_in_explorer_inner`（`fs.rs:688`）与 `fs_read_pdf` 走各自的路径校验路径，GPUI 侧照抄时逐条对照，别一刀切。

### 2.3 拖放的授权时序（与 Tauri 壳同构）

1. 平台层投递 `PlatformInput::FileDrop`，GPUI 合成 `active_drag`（`gpui-pre/src/window.rs:6175-6208`）。
2. 命中注册了 `on_drop::<ExternalPaths>` 的元素（`elements/div.rs:1276-1281`），回调拿到 `&ExternalPaths`。
3. **先授权、再读盘**：`ScopedPaths::authorize` 逐条加入；`metadata` 失败直接跳过（语义对齐 `commands/fs.rs:1008-1010`）。
4. 交后台 Task 解码 → `OpenRequest`；超限/二进制 → `OpenFileUnsupported::TooLarge`。
5. 按扩展名分派 PDF / Office / 编辑器；若落点元素带工具 id，则预填到该工具（对齐 `open-file-routing.ts:87-93`）。
6. 提示位置用 GPUI 的 `Point<Pixels>` 直接透传，不再需要「物理像素 ÷ scale_factor」的换算（`lib.rs:370-381` 那段可以整段删掉）。


---

## 3. 窗口状态、主窗与 popout 多窗

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-018 | 状态文件格式 | `tauri-plugin-window-state-2.4.1/src/lib.rs:36`（`.window-state.json`）、`:46-60`（`StateFlags`）、`:88-104`（`WindowState` 字段） | 每 label 一个对象：`width/height/x/y/prev_x/prev_y/maximized/visible/decorated/fullscreen`；实测本机 `%APPDATA%\cn.wait.qraft\.window-state.json` 212 B | 同格式 `Map<String, WindowStateEntry>`，serde 字段名逐字一致 | M1 | 待实现 |
| SYS-019 | 保存时机 / 原子性 | `tauri-plugin-window-state/src/lib.rs:117-145` | `save_window_state` 在退出与窗口事件时整表序列化 `fs::write`，**非原子**（对比 `store/config.rs:260-261` 用 `atomicwrites`） | 改成 `atomicwrites` + `qraft.lock`，避免两壳同写损坏 | M1 | 待实现 |
| SYS-020 | 恢复时机 | `apps/desktop-tauri/src-tauri/src/main.rs:106-112`（Builder 阶段注册的注释） | 插件在 `on_window_ready` 恢复并 `show()`；主窗 `visible:false` 由插件负责显形 | `open_window` 前先读 entry 算 `WindowBounds`；`show` 由我们显式给 true | M1 | 待实现 |
| SYS-021 | 最大化前位置 | `tauri-plugin-window-state/src/lib.rs:88-104`（`prev_x/prev_y`） | 最大化时 x/y 被置为显示器原点，故另存「还原位置」 | `WindowBounds::Maximized(_)` 时要自己留 restore 值 | M1 | 待实现 |
| SYS-022 | popout 打开 | `popout-window.ts:52-56`（`isPopoutSupported = !!entry && !entry.special`）、`:78-113`（`getByLabel` 去重 + 新建）、`:26-30`（900×640 / 480×360）；`tool-catalog.ts:126` + `:496/516/566/589/615`（仅 5 个工具自定义尺寸，其余走默认） | `new WebviewWindow(label,{url,title,width,height,minWidth:480,minHeight:360,center:true,resizable:true,decorations:false,shadow:true})`；已存在则 unminimize+setFocus | `open_window(WindowOptions{ window_bounds: Windowed(centered), titlebar: appears_transparent, window_decorations: Client, window_min_size: 480×360, show:true })` | M2 / M6 | 待实现 |
| SYS-023 | 关闭握手 + 回写 | `apps/desktop-tauri/src-tauri/src/main.rs:205-228`（`CloseRequested` → `app:popout-close-requested`）、`:356-361`（`Destroyed` → `app:popout-closed`）、`apps/desktop-tauri/src/App.tsx:356` | 前端拦截关窗（未保存提示），确认后由前端 `destroy`；销毁事件回传 label 让主窗清理 | `on_window_should_close`（`gpui-pre/src/window.rs:7410-7419`，返回 false 阻止）+ `App::on_window_closed`（`app.rs:2976-2980`） | M2 | 待实现 |
| SYS-024 | `decorated:false` + 32px 自绘标题栏 | `apps/desktop-tauri/src/components/layout/Titlebar.tsx:56/65`、`globals.css:1879-1895`、`window-controls.tsx` 文件头注释（46×32px 命中区，macOS 返回 null） | 32px 高；三按钮 Win11 规格；macOS 留 78px 给红绿灯 | `TitlebarOptions{appears_transparent:true}` + `component::title_bar`（`gpui-component/src/title_bar.rs:47-199`）+ `WindowControlArea::{Min,Max,Close,Drag}`（`gpui-pre/src/window.rs:764`、`div.rs:773`） | M1 | 待实现 |
| SYS-025 | 最大化状态跟踪 | `apps/desktop-tauri/src/lib/window.ts:41`（`useMaximized` 订阅 `onResized` + `isMaximized()`） | 事件驱动 | 读 `Window::is_maximized()`（`window.rs:2439`），在 resize 后 `cx.notify`（GPUI 无 `onResized`，需 `observe_window_bounds` 或自行在 `render` 里读） | M1 | 待实现 |
| SYS-026 | 多窗 DPI | `lib.rs:370-381`（`scale_factor` 物理→CSS） | Tauri `PhysicalPosition` → 前端 CSS 像素 | `Point<Pixels>` 已是逻辑单位；GPUI 自动按窗口 `scale_factor` | M1 | 待实现 |
| SYS-027 | 退出应用 | `commands/app.rs:127-129`（`app_quit_inner` → `app_handle.exit(0)`）、`apps/desktop-tauri/src/tools/code-editor-workspace/useWorkspacePersistence.ts:64` | 前端 `app_quit` | `cx.quit()`（GPUI `App::quit`，`待核实` 具体签名） | M2 | 待实现 |
> `SYS-018` 补充：插件的保存逻辑对每个出现的窗口 label 做 `or_insert_with(WindowState::default)`（`tauri-plugin-window-state-2.4.1/src/lib.rs:437-444`），**没有任何删除路径**。Qraft 的 popout label 是动态的（`popout-<toolId>`，任意工具都可能开），长期使用会让 `.window-state.json` 无限膨胀。GPUI 侧应只持久化 `main`，或给 popout 记录加 `last_seen` 并按 30 天清理——这一点 00 计划没写，实现时必须补。

`SYS-023` 是最容易漏的：Tauri 的 `CloseRequested` 是**可取消的同步钩子 + 事件双轨**（`prevent_close()` 后等前端回话），GPUI 的 `on_window_should_close` 是**同步布尔**，必须改成「首次返回 false 并发请求、前端确认后再调 `window.remove_window()`」的状态机，否则用户点 X 会永远关不掉。

`SYS-018` 的字段名必须逐字一致，因为 M8 期间用户可能来回切两壳；少一个 `prev_x` 就会让还原位置退化。

### 3.2 窗口 label 约定

| label | 来源 | 持久化 | 关闭语义 |
| --- | --- | --- | --- |
| `main` | 启动即建 | `.window-state.json` 的 `main` 键 | 两阶段：`app:close-requested` → 前端确认 → 真关 |
| `popout-<toolId>` | `popout-window.ts:23`（`POPOUT_LABEL_PREFIX = 'popout-'`）+ toolId | 同文件，label 为键 | 两阶段（`on_window_should_close` 返回 false 一次） |
| `settings` / `about` | 当前是应用内模态（`useDialogWindow`），**不是独立 OS 窗** | 不持久化 | 随主窗 |

> popout 不是「固定 6 个窗」：`isPopoutSupported` 只排除 `special`（`tool-catalog.ts:124/713/722`，全仓仅 `settings`/`extensions` 两个），所以**任意工具**都能开 popout 窗口，label 由 toolId 派生、天然去重（同一工具只开一个，`popout-window.ts:84-89`）。M2 按「动态标签 + 每 label 一窗」实现，别照抄 00 计划里的「7 窗」计数。

`useDialogWindow`（`apps/desktop-tauri/src/hooks/useDialogWindow.tsx:57-272`）是**视口内浮层**：自绘拖拽 + 四角缩放 + 居中 clamp，不调用任何窗口 API。M2 迁移时它应继续用 GPUI 的应用内 `component::dialog`/`sheet`，不要误改成 `open_window`——否则 Settings 会多出一个任务栏图标。


---

## 4. 更新器

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-028 | 检查更新 | `tauri.conf.json:267-274`；`commands/app.rs:204-250`；`apps/desktop-tauri/src/hooks/useUpdateCheck.ts:73-95` | `app.updater().check()` 拿 `version/body/date`，拼 `CheckUpdateResponse{available,version,current_version,notes,date,package_type,install_mode,install_mode_label}`（`shell/updater.rs:175-189`、`:209`） | `ureq` GET `<endpoint>` 的 `latest.json`（Tauri update manifest 格式：`version/notes/pub_date/platforms{}`），`semver` 比较 | M8 | 降级 |
| SYS-029 | 签名验证 | `tauri.conf.json:274`（`pubkey` = minisign 公钥）；`commands/app.rs:276-340` | 插件用公钥校验 `latest.json` 里每个平台的 `signature`，失败即拒绝安装 | 首版**只校验 manifest 的 sha256/长度**或干脆不下载；不做 minisign（`待核实` 是否有轻量 Rust 实现） | M8 | 降级 |
| SYS-030 | 下载 + 安装 | `commands/app.rs:311-336`；`capabilities/updater.json`（只授 `allow-check`/`allow-download`，**未授 install**） | `detect_windows_install_kind`→`resolve_install_mode`→`update.download_and_install()`→`app.restart()` | **首版不实现**；降级为「打开下载页」（`SYS-031`） | M8 后半 | 降级 |
| SYS-031 | 手动安装回退 | `commands/app.rs:311-313`（`AppError::Unknown("MANUAL_INSTALL_REQUIRED")`）、`:352-355`（`app_open_release_page`，`RELEASES_PAGE` 在 `:20`）、`useUpdateCheck.ts:97-121` | 安装模式不属于 `InPlace`/`WindowsNsis` 时返回哨兵错误，前端转而打开 release 页 | 首版直接把这条当主路径 | M8 | 待实现 |
| SYS-032 | 进度事件 | `commands/app.rs:317-336`（`update-download-progress` 百分比 u8、`update-download-finished`）、`useUpdateCheck.ts:60-71` | 两个窗口事件 | 首版无下载 → **无此事件**；若做下载则 `cx.emit(gpui::EventEmitter)` 或 `Model` 观察 | M8 | 降级 |
| SYS-033 | 包类型 / 安装方式探测 | `shell/updater.rs:16-35`（`PackageType` 8 值）、`:41-54`（`InstallMode`）、`:60-68`、`:105-120`（label 文案）、`:137-150`（Windows：有 `uninstall.exe` → NSIS；路径含 `\program files`/`\programdata` → MSI；否则 Portable）、`install_mode_label` | 纯数据推导，**零 Tauri 依赖** | **原样下沉 `qraft-runtime`**，与 Tauri 壳共用，别在 GPUI 里重写 | M8 | 待实现 |

### 4.1 M8 首版实现（判据）

1. `updater::check()`：`ureq`（`Cargo.toml:78` 已在用，`tls`+`gzip`+`json` features）→ 解析 `latest.json` → 与 `env!("CARGO_PKG_VERSION")` 比 `semver`；网络错误不弹窗只记日志（对齐 `useUpdateCheck.ts` 失败 toast）。
2. 结果面板只有两个动作：「打开下载页」`ShellExecuteW("https://github.com/mecoren/qraft/releases")`、「稍后」。
3. **必须在后台 `Task` 里跑**（`cx.background_executor().spawn`），GPUI 主线程不能阻塞网络。

### 4.2 若 M8 后半要做完整自动安装，缺什么

| 缺件 | 说明 | 风险 |
| --- | --- | --- |
| NSIS 静默参数 | Qraft 安装包是 `installMode:"currentUser"`（`tauri.conf.json:238-245`），静默升级需 `/S` 且不卸载旧版（`installer.nsi:227-232` 有「覆盖安装不先卸载」定制） | 参数变更即失败 |
| 签名校验 | minisign 公钥在 `tauri.conf.json:274`；GPUI 侧需要等价校验器 | 不自验 = 可被中间人替换 |
| 替换运行中 exe | 需退到临时目录、启动 updater 辅助进程，再自杀 | 最容易做坏：进程被杀时用户看到「应用消失」 |
| 权限 | 当前用户安装 → 理论上可静默，但杀进程/写 Program Files 之外的路径仍需实测 | 企业环境 UAC 策略 |

**结论**：M8 首版只做「检查 + 打开下载页」，`SYS-030/032` 标降级；完整安装另立 M10 议题（与 `00-master-plan.md` §4.7 一致）。

### 4.3 `latest.json` 最小结构（首版只读前四个字段）

```json
{
  "version": "0.3.9",
  "notes": "…",
  "pub_date": "2026-12-01T00:00:00Z",
  "platforms": {
    "windows-x86_64-nsis": { "url": "https://…/Qraft_0.3.9_x64-setup.exe", "signature": "…" },
    "windows-x86_64": { "url": "https://…/Qraft_0.3.9_x64.msi", "signature": "…" }
  }
}
```

`platforms` 的键由 `tauri.conf.json:234-249` 的 target 决定；Qraft 侧额外把 `package_type`/`install_mode` 推导出来（`shell/updater.rs:76-135`），**不要**在 manifest 里自己加字段，否则与 Tauri 壳的格式分叉。首版 `signature` 读入但不校验（降级项 `SYS-029`），只做 URL 的 `https` 前缀断言。


---

## 5. 剪贴板、对话框、Shell、字体

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-034 | 读剪贴板文本 | `commands/clipboard.rs:17-26`（`app.clipboard().read_text()`）；`apps/desktop-tauri/src/lib/clipboard.ts:15-24`（先 `navigator.clipboard`，失败回 IPC） | 两段降级链 | `App::read_from_clipboard() -> Option<ClipboardItem>`（`gpui-pre/src/app.rs:1938`）+ `.text()`（`platform.rs:3194/3235`） | M2 | 待实现 |
| SYS-035 | 写剪贴板文本 | `commands/clipboard.rs:33-43/52-70`；`clipboard.ts:27-39` | 同上 | `App::write_to_clipboard(ClipboardItem::new_string(s))`（`app.rs:1972`） | M2 | 待实现 |
| SYS-036 | Smart Detection 触发时机 | `apps/desktop-tauri/src/App.tsx:429-448`：开关默认 false（`store/uiStore.ts:68`）、`window.addEventListener('focus', detect)`、探测结果进 `ClipboardDetectBar`（`apps/desktop-tauri/src/components/ClipboardDetectBar.tsx:18-78`） | **窗口获得焦点时**读一次；`__TAURI_INTERNALS__` 缺失（纯 web）时短路；关闭态零读取 | 用 GPUI 的窗口激活事件（`cx.on_window_activated`，`待核实`）+ 同一开关；`ClipboardItem` 读即写回同一 API | M2 | 待实现 |
| SYS-037 | 打开文件对话框 | `commands/fs.rs:753-800`（`fs_open_dialog`，`blocking_pick_file`）、`:893-905`（`fs_pick_file_path`） | **Rust 侧**调 `app.dialog()`；选中后自动 `authorize()`；取消返回 `None` 而非错误 | `rfd 0.17` `AsyncFileDialog`，回调 `cx.spawn`；授权表同一份 | M2 | 待实现 |
| SYS-038 | 保存 / 另存对话框 | `commands/fs.rs:598-620`（`blocking_save_file`，`set_file_name` + MIME 过滤）、`:646-680`；保存后 `authorize`（`:629` 附近） | 扩展名优先取文件名，避免 `.bin` 误导 | `AsyncFileDialog::save_file()`；`set_file_name` 语义靠 `FileDialog::set_file_name`（rfd 有，`已核实存在`） | M2 | 待实现 |
| SYS-039 | 选文件夹对话框 | `commands/fs.rs:858-880`（`blocking_pick_folder`） | 同 | `AsyncFileDialog::pick_folder()` | M2 | 待实现 |
| SYS-040 | 消息框 / 确认框 | `capabilities/fs.json`（只授 `dialog:allow-open`/`allow-save`，**未授 message/ask/confirm**）；前端无 `plugin-dialog` import | **Qraft 没有任何系统消息框调用**，所有确认都是 React 模态 | 不实现；GPUI 继续用应用内 `component::dialog` | — | 砍掉 |
| SYS-041 | Shell 打开 URL | `commands/app.rs:76-109`：`validate_url_scheme` 只放 http/https（否则 `AppError::Forbidden`）→ `app.shell().open(url, None)`；`capabilities/shell.json` 只授 `shell:allow-open` | 白名单在 Rust 侧，前端无法传 `file://`/自定义 scheme | `ShellExecuteW` + 同白名单；**不要**用 `Command::new("cmd")`（注入风险） | M2 | 待实现 |
| SYS-042 | 资源管理器中显示 | `commands/fs.rs:688-705` → `shell/fs_reveal.rs:300`；策略在 `fs_reveal.rs:195-297`（Explorer 默认 → `explorer /select,`；第三方管理器 → `ShellExecuteW` 打开父目录；失败回退 `/select`） | 读注册表判断默认管理器（`fs_reveal.rs:112-188`） | **整段下沉 `qraft-runtime`**（`fs_reveal.rs` 已无 Tauri 依赖，仅 `windows` crate） | M2 | 待实现 |
| SYS-043 | 字体枚举 | `commands/font.rs:36-136`（DirectWrite）；`apps/desktop-tauri/src/lib/fonts.ts:26-35` | 前端 `list_system_fonts`，失败返 `[]` 兜底「系统默认」 | `cx.text_system().all_font_names()`（`text_system.rs:290`）——**不需要 DirectWrite 代码** | M2 | 待实现 |

补充要点：

- **剪贴板隐私不变量必须原样保留**：`uiStore.ts:68` 默认 `false`、`App.tsx:429-430` 注释「关闭态全链路零剪贴板读取」。GPUI 侧若用 `ClipboardItem` 的 `metadata` 做富文本探测，注意 `ClipboardReadError::{Unavailable,Denied,UnsupportedContent}`（`platform.rs:3204`）要映射成「静默失败」而不是错误弹窗。
- `ClipboardDetectBar` 是纯展示（`ClipboardDetectBar.tsx:35` 早返回），不读剪贴板；读取只在 `App.tsx` 那个 focus effect 里。文档/验收时别把两者混为一谈。
- 对话框取消语义：`commands/fs.rs:600-604` 注释「用户取消 → 返回 None，前端静默处理（不视为错误）」。GPUI 版必须一致，否则每个取消都要弹错误。
- `list_system_fonts` 是**全仓唯一不返 `CommandResponse` 的命令**（`font.rs:36-40` 直接 `Result<Vec<FontInfo>, AppError>`），GPUI 侧可回归 envelope 统一。

---

## 6. 数据路径与 localStorage 迁移

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-044 | 应用数据根目录 | `apps/desktop-tauri/src-tauri/src/main.rs:119-129`；实测 `%APPDATA%\cn.wait.qraft\`：`config.json`(1,845,057 B)、`history.jsonl`(15,436 B)、`.window-state.json`(212 B)、`file-history/` | Windows 上 `app_config_dir` 与 `app_data_dir` **同一目录**；dev 壳多 `.dev` 后缀 | `paths.rs` **硬编码** `%APPDATA%\cn.wait.qraft`；**禁用** `directories::ProjectDirs`（会得到 `Roaming\wait\qraft`） | M1 | 待实现 |
| SYS-045 | 原子写与并发 | `store/config.rs:2`、`:216`、`:249`、`:260-261`（`AtomicFile` + `AllowOverwrite`）；`store/history.rs:116-118`（`write_all` 追加） | config 原子写；history 追加写；无跨进程锁 | 复用 `qraft-runtime` 的 atomicwrites；另加 `qraft.lock` advisory lock（两壳同写保护） | M1 | 待实现 |
| SYS-046 | WebView2 / localStorage 迁移 | 实测 WebView2 用户数据在 `%LOCALAPPDATA%\cn.wait.qraft\EBWebView`；`store/uiStore.ts:136` persist 名 `qraft_ui_v1` | 收藏 / 最近使用 / 主题 / `smartDetectionEnabled` 全在 LevelDB 的 `qraft_ui_v1` 里 | 首次启动导入到 `%APPDATA%\cn.wait.qraft\prefs.json`；**回退=删 `prefs.json`** | M1 | 待实现 |
| SYS-047 | 文件历史目录 | `lib.rs:170-175`（`FileHistoryStore::new(data_dir.join("file-history"))`）；`commands/fs.rs:1098-1182` | 每次编辑留快照，`file-history/` 下按文件分目录 | 原样复用，`paths.rs::file_history_dir()` | M2 | 待实现 |

实现约束（真机上验证过的，不是推断）：

1. `%APPDATA%\cn.wait.qraft` 里 `config.json` 与 `history.jsonl` **同目录**，所以 Qraft 没有区分 config/data——GPUI 沿用「一个根目录」即可，不要自作聪明分两个。
2. WebView2 的 `EBWebView` 在 `%LOCALAPPDATA%`（不是 Roaming）。迁移脚本要读的是 `%LOCALAPPDATA%\cn.wait.qraft\EBWebView\Default\Local Storage\leveldb`。**注意：该目录被 Tauri 壳占用时不能并发读**（LevelDB 会加锁），所以导入应在 GPUI 首次启动且 Tauri 壳未运行时进行，或提供「从 config 目录导出的中间文件」路径（`00-master-plan.md` §4.8 的三段降级策略）。
3. `history.jsonl` 只追加、`config.json` 全量覆盖但保留未知字段（`serde flatten`）——后者是 `.spec.md` 的 A8 契约，GPUI 首次写回若不带未知字段会把 Tauri 壳的扩展配置抹掉。
4. 首次导入失败**不得阻塞启动**：`prefs.json` 不存在 → 用默认值，后台补一次导入；写盘失败只打日志。

### 6.4 `prefs.json` 首次导入的落点

```json
{
  "schema_version": 1,
  "imported_from": "webview2-leveldb",
  "favorites": ["json_formatter"],
  "recent": [{ "toolId": "base64_codec", "at": 1764000000000 }],
  "theme": "dark",
  "smart_detection_enabled": false
}
```

- 键名 snake_case，与 `config.json` 的 serde 风格一致；源结构是 `store/uiStore.ts:136` 的 `qraft_ui_v1`。
- `schema_version` 缺失按 0 处理并整体重置；未知字段保留（`#[serde(flatten)]`），防两壳互相抹字段。
- 回退：删 `prefs.json` 即回到「未导入」，`config.json`/`history.jsonl` 不受影响（`00-master-plan.md` §4.8 的降级链第 3 级）。
- 写盘同样走 `atomicwrites`，且只在「导入成功」后写一次；失败不写空文件。


---

## 7. Windows 平台细节与打包

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-048 | Mica / 亚克力 | `Cargo.toml:82`（`window-vibrancy 0.8`）；`lib.rs:195-205`（`apply_mica(&window, None)`，失败 `warn` 不中断） | Win11 用 Mica，异常时退回不透明 | `WindowOptions{ window_background: WindowBackgroundAppearance::MicaBackdrop }`（`platform.rs:2989`）→ Windows 实现调 `dwm_set_window_composition_attribute(hwnd, DWMSBT_MAINWINDOW)`（`gpui-pre-windows-0.3.14/src/window.rs:934-940`） | M1 | 待实现 |
| SYS-049 | Win10 回退 | `gpui-pre-windows-0.3.14/src/window.rs:1607`（`dwBuildNumber >= 22621` 才设 backdrop）、`:1631`（其它 composition attr 需 `>= 17763`） | 低版本直接跳过，窗口保持不透明 | 同：`MicaBackdrop` 在 Win10 上是 no-op，需在不支持时回退 `Blurred` 或 `Opaque` | M1 | 待实现 |
| SYS-050 | Win32 依赖 | `Cargo.toml:93-100`：`windows 0.61` features `Win32_Graphics_DirectWrite` / `Win32_Foundation` / `Win32_System_Registry` / `Win32_UI_Shell` / `Win32_UI_WindowsAndMessaging` | 已满足单实例（`WindowsAndMessaging`+`Foundation`）、文件关联读回（`Registry`）、reveal（`Shell`）、字体（`DirectWrite`） | **新增 needed features**：`Win32_System_Threading`（`AllowSetForegroundWindow`）、`Win32_System_LibraryLoader`（若用 `GetProcAddress`） | M8 | 待实现 |
| SYS-051 | release 产物并存 | `tauri.conf.json:3`（productName `Qraft`）、`:234-249`（NSIS `installMode:currentUser`）、`installer.nsi:53`（`MAINBINARYNAME` 宏） | 安装包一律把主程序装成 `qraft.exe`；`installer.nsi:27` include `FileAssociation.nsh` | GPUI 产物必须叫 `qraft-gpui.exe`，且**独立 installer**（同 productName 会互相覆盖安装目录） | M8 | 待实现 |
| SYS-052 | 卸载保留用户数据 | `installer-hooks.nsh:83-90`（`NSIS_HOOK_PREUNINSTALL` 只删注册表键） | 卸载不碰 `%APPDATA%` | 保持 | M8 | 待实现 |
| SYS-053 | 签名与 SmartScreen | `tauri.conf.json:250-257`（macOS `signingIdentity:"-"`）、`:238-245`（Windows 无 `certificateThumbprint`/`signCommand`） | Windows 侧**未签名**；macOS ad-hoc | 预期未签名构建会被 SmartScreen 拦，M8 验收需在干净 Win11 上实测 | M8 | 待实现 |
| SYS-054 | Windows 版本基线 | `tauri.conf.json:246-248`（`webviewInstallMode: downloadBootstrapper`） | Tauri 依赖 WebView2 | GPUI 只需 DirectX/DWM：Win10 1809+（`17763`）可用，Mica 需 Win11 22H2（`22621`） | M8 | 待实现 |

打包结论：

- **两套 installer 各自注册自己**：GPUI 的 NSIS 应复用 `installer.nsi` 模板但把 `MAINBINARYNAME` 换成 `qraft-gpui`、ProgId 前缀换成 `QraftGpui.`，否则 `installer-hooks.nsh` 里 `Applications\Qraft.exe` 与 `Qraft.<ext>` 会互相覆盖（`installer-hooks.nsh:41-44`）。
- `SHChangeNotify` 调用（`installer-hooks.nsh:80`）必须保留在 GPUI 的 POSTINSTALL，否则装完后图标/默认程序不刷新。
- 文件关联注册表全部在 **HKCU**（`installer-hooks.nsh:20-24` 的 `Software\Classes\...` 无 `HKLM` 前缀，NSIS `WriteRegStr` 默认 HKCU）——与 `currentUser` 安装模式一致，不需管理员。

---

## 8. GPUI system service 层设计

### 8.1 位置与依赖边界

新目录 `apps/desktop-gpui/src/services/system/`，与 `00-master-plan.md` 的 crate 划分一致：

```toml
# apps/desktop-gpui/Cargo.toml（节选，版本需与 gpui-kit 对齐）
gpui = { package = "gpui-kit", version = "=0.11.0" }   # 实际锁定 gpui-pre 0.3.14
gpui-component = "=0.11.0"                              # 可选，title_bar / dialog / notification
qraft-runtime = { path = "../qraft-runtime" }           # Tauri 与 GPUI 共用
serde = { version = "1", features = ["derive"] }
serde_json = "1"
semver = "1"
ureq = { version = "2", default-features = false, features = ["tls", "gzip", "json"] }
rfd = "0.17"
atomicwrites = "0.4"
parking_lot = "0.12"
anyhow = "1"
tracing = "0.1"
[target.'cfg(windows)'.dependencies]
windows = { version = "0.61", features = ["Win32_Foundation", "Win32_System_Registry", "Win32_System_Threading", "Win32_UI_Shell", "Win32_UI_WindowsAndMessaging"] }
```

> `gpui-kit 0.11.0` 的 `Cargo.toml` 写的是 `[dependencies.gpui] version = "=0.3.14", package = "gpui-pre"`；`gpui-base`/`gpui-component` 均为 `0.11.0`。**不要按 0.3.12 写代码**（本地 registry 两个版本都在，容易看错）。

### 8.2 文件表

| 文件 | 职责 | 公开函数签名 | 依赖 crate | 错误类型 | 线程模型 | 下沉 qraft-runtime |
| --- | --- | --- | --- | --- | --- | --- |
| `single_instance.rs` | 抢 mutex / 收 `WM_COPYDATA` / 转发 argv | `pub fn acquire(app_id: &str) -> Result<Acquire, InstanceError>`；`pub enum Acquire { Primary(InstanceGuard), Secondary(SecondInstance) }`；`impl SecondInstance { pub fn forward(&self, cwd: &Path, args: &[String]) -> Result<(), InstanceError> }`；`pub fn pump(&mut self, cx: &mut App)` | `windows` | `InstanceError(&'static str)` | **main 线程**（创建前 + `WndProc` 消息泵） | 否（Win32 专属，仅 GPUI 用） |
| `file_open.rs` | 启动 argv 分类 / 已解码载荷队列 / 路径授权表 | `pub enum OpenRequest { File{path,content,encoding,mtime_ms}, TooLarge(PathBuf), Pdf(PathBuf), Office(PathBuf) }`；`pub struct OpenQueue { inner: Mutex<VecDeque<OpenRequest>> }`，`push`/`drain`/`is_empty`；`pub struct ScopedPaths { inner: Mutex<HashSet<PathBuf>> }`，`authorize`/`is_authorized`/`revoke`；`pub fn classify_arg(arg: &str) -> Option<PathBuf>` | `parking_lot` | `OpenError::{Io, Permission, TooLarge, Unsupported}` | 队列由主线程写、UI 读；文件解码在 `cx.background_executor()` | **是**：`OpenRequest`/`ScopedPaths`/`classify_arg` 无 Tauri 依赖 |
| `window_state.rs` | 读写 `.window-state.json`、坐标回填 | `pub struct WindowStateStore { path: PathBuf, map: Mutex<HashMap<String, WindowState>> }`；`pub fn load(dir: &Path) -> Self`；`pub fn entry(&self, label: &str) -> Option<WindowState>`；`pub fn update(&self, label: &str, bounds: WindowBounds, maximized: bool, visible: bool)`；`pub fn save(&self) -> io::Result<()>` | `serde`、`atomicwrites`、`gpui`（`WindowBounds`） | `io::Error` | 主线程调用（窗口事件内），写盘在 `save` 里同步（可接受，文件 <1KB） | 是（`WindowState` 结构与读写）；`WindowBounds` 转换留在 GPUI 侧 |
| `updater.rs` | 检查更新 / 打开下载页 | `pub struct UpdateCheck { pub available: bool, pub version: String, pub notes: Option<String>, pub date: Option<String>, pub install_mode: InstallMode }`；`pub async fn check(endpoint: &str, current: &str) -> Result<UpdateCheck, UpdateError>`；`pub fn release_url() -> &'static str` | `ureq`、`semver`、`serde` | `UpdateError::{Net, Parse, Signature}` | **后台 `Task`**，结果 `cx.update` 回主线程 | **部分**：`InstallMode`/`PackageType`/`detect_windows_install_kind` 已在 `crates/qraft-tauri/src/shell/updater.rs` 且零依赖 → 迁入 `qraft-runtime` |
| `clipboard.rs` | 读写文本（含隐私开关） | `pub fn read_text(cx: &App) -> Option<String>`；`pub fn write_text(cx: &App, text: &str)`；`pub struct ClipboardGate { enabled: bool }` | `gpui`（`ClipboardItem`） | 无（吞错误） | 主线程 | 否（GPUI `App` 绑定） |
| `dialogs.rs` | 打开 / 保存 / 选目录 | `pub fn pick_file(cx: &AsyncApp, title: &str) -> Task<Option<PathBuf>>`；`pub fn save_file(cx: &AsyncApp, file_name: &str, filter: (&str, &[&str])) -> Task<Option<PathBuf>>`；`pub fn pick_folder(cx: &AsyncApp, title: &str) -> Task<Option<PathBuf>>` | `rfd 0.17`、`gpui` | `Task` 内 `Option`（取消 = None） | **后台线程** + `AsyncApp` 回调（rfd 的 `AsyncFileDialog` 自带 executor） | 否 |
| `shell_open.rs` | 打开 URL / 资源管理器定位 | `pub fn open_url(url: &str) -> Result<(), ShellError>`（`http`/`https` 白名单）；`pub fn reveal(path: &Path) -> Result<(), ShellError>` | `windows`（`ShellExecuteW`）或 `Command` | `ShellError::{Forbidden, Io}` | 主线程可（`ShellExecuteW` 非阻塞）；reveal 的注册表读先做 | **是**：`fs_reveal.rs` 全量（已 `#[cfg]` 分平台、零 Tauri 依赖） |
| `fonts.rs` | 系统字体名列表 | `pub fn list_fonts(cx: &App) -> Vec<String>` | `gpui`（`TextSystem`） | 无 | 主线程（`cx.text_system()` 同步） | 否 |
| `paths.rs` | 数据根 / 各文件路径 | `pub fn data_dir() -> PathBuf`；`config_file()`；`history_file()`；`window_state_file()`；`prefs_file()`；`file_history_dir()`；`markdown_assets_dir()` | `std::env`（`APPDATA`） | `io::Error` | 纯函数 | **是**：`qraft-runtime` 与 Tauri 壳都要用同一套路径（否则双壳写到两个目录） |

### 8.3 装配与生命周期

- `main` → `single_instance::acquire("cn.wait.qraft-gpui")` → `Primary` 才 `gpui::Application::new().run(|cx| …)`。
- `Application` 启动回调里依次：`paths::data_dir()` → `WindowStateStore::load` → `system::fonts/images` 预热 → 按 `OpenQueue` 是否有待打开文件决定是否 `open_window` 主窗。
- 主窗 `WindowOptions` 的关键字段（全部已核实存在）：`window_bounds: Some(entry.map_to(WindowBounds))`、`titlebar: Some(TitlebarOptions{ appears_transparent: true, ..Default::default() })`、`window_decorations: Some(WindowDecorations::Client)`、`window_min_size: Some(Size::new(px(800.), px(600.)))`、`show: true`。
- 窗口注册表：`HashMap<WindowId(String label), AnyWindowHandle>`，popout 关闭用 `on_window_should_close` 两阶段确认（见 `SYS-023`），销毁用 `App::on_window_closed` 清表并写回 window_state。

### 8.4 启动装配顺序（伪代码，非逐字可编译）

```rust
fn main() -> anyhow::Result<()> {
    match single_instance::acquire("cn.wait.qraft-gpui")? {
        Acquire::Secondary(sec) => { sec.forward(&env::current_dir()?, &argv())?; std::process::exit(0); }
        Acquire::Primary(guard) => { /* 保活到进程结束 */ }
    }
    let store = WindowStateStore::load(&paths::data_dir());
    let queue = OpenQueue::from_args(std::env::args().skip(1));
    // 以下为 GPUI 启动回调内的顺序，Application 的构造签名按 gpui-pre 0.3.14 核对（签名待核实项见文末自检）
    let bounds = store.entry("main").map(to_window_bounds).unwrap_or_default();
    let win = gpui::open_window(WindowOptions { window_bounds: Some(bounds), ..default_opts() }, cx, |_, cx| Root::new(cx))?;
    for req in queue.drain() { open_request(win.handle(), req, cx); }
    cx.on_window_closed(move |cx, id| { store.update(id); store.save(); });
}
```

六条顺序约束：① 抢锁 → ② 读窗口状态 → ③ 建窗（用状态，不用默认值）→ ④ 消费 pending → ⑤ 注册销毁/关闭回调 → ⑥ 启动期**不写盘**（避免空状态覆盖用户上次的位置）。`store.save()` 只在「关闭/退出」时调用。


---

## 9. 能力降级 / 风险登记

| ID | 项 | 降级 / 决策 | 为什么 | 影响 | 里程碑 | 回退 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-055 | 打印（Markdown `window.print()`） | **砍掉** | `apps/desktop-tauri/src/tools/markdown-editor/MarkdownEditor.tsx:1080` 是 WebView 打印；GPUI 无渲染到打印机的路径，自研打印排版成本远超收益 | Markdown 导出 PDF 只能走「导出 HTML → 浏览器打开打印」 | M9 | 在工具里加「导出 HTML」按钮 |
| SYS-056 | 托盘 / 全局热键 / 系统通知 / 开机自启 | **不存在，不新增** | `Cargo.toml` + `lib.rs` 无相关插件与调用；`gpui-component` 有 `native_menu`/`notification` 但那是应用内组件 | 无 | M8 | — |
| SYS-057 | 自动安装更新 | 首版降级为「打开下载页」 | 见 §4.2 | 用户需手动下载 | M8 | 完整安装后置 M10 |
| SYS-058 | 拖放「应用→外部」拖出 | 不实现 | Qraft 无「从应用拖出文件」用例；GPUI 的 `ExternalDragPayload`（`interactive.rs:735`）虽支持但要写 `on_drag` + 平台集成 | 无 | — | — |
| DIFF-SYS-01 | GPUI 版本 | 用 **gpui-pre 0.3.14**（gpui-kit 0.11 锁定），不是 0.3.12 | 本地 registry 同时存在两版，抄错行号会引用不存在的符号 | — | M8 | 以 `gpui-kit/Cargo.toml` 的 `=0.3.14` 为准 |
| DIFF-SYS-02 | 路径授权语义 | GPUI 侧统一 canonicalize 后再比较 | 现状 `fs.rs:79-93` 用字符串前缀，大小写/`..` 会误伤 | 极少数 `..` 路径被拒 | M8 | 若求严格同构，先照抄字符串前缀，后续再收紧 |
| DIFF-SYS-03 | Mica 实现 | 用 GPUI 原生 `MicaBackdrop`，不用 `window-vibrancy` | gpui-pre 平台层已直接调 `dwm_set_window_composition_attribute`（`gpui-pre-windows/src/window.rs:934-940`），再套 vibrancy 会重复设置 | Win10 1809–22000 上 Mica 为 no-op，需回退不透明 | M1 | 手动 `DwmSetWindowAttribute` 兜底 |
| DIFF-SYS-04 | 字体枚举 | 用 `TextSystem::all_font_names()`，不迁 DirectWrite 代码 | GPUI 文本系统已持有字体库；再走 DirectWrite 会得到与渲染不一致的列表 | 字体族名格式需对齐 GPUI（可能带 style 后缀） | M2 | 若名字对不上，再桥接 DirectWrite |
| DIFF-SYS-05 | 系统对话框 | 用 `rfd 0.17`，不用 `tauri-plugin-dialog` | 后者与 Tauri 运行时耦合 | `blocking_*` 在 GPUI 主线程会卡死，必须 `AsyncFileDialog` | M2 | — |
| DIFF-SYS-06 | 标题栏关闭语义 | `on_window_should_close`（同步布尔）替换 `CloseRequested`+事件 | GPUI 无可取消异步钩子 | 需要自研「首次拒绝 + 前端确认后再关」状态机 | M2 | 未保存提示可先砍（只关不确认） |
| DIFF-SYS-07 | 窗口状态写入 | 改原子写 + advisory lock | 插件是 `fs::write`（`window-state/src/lib.rs:117-145`），两壳同写会互相截断 | 断电时可能丢窗口位置 | M1 | 保留 `.bak` |
| DIFF-SYS-08 | 单实例互斥名 | 加 `-gpui` 后缀 | 名字含 identifier，两壳同 identifier 会互抢（`SYS-004`） | 不加则 GPUI 壳永远起不来（Tauri 已在跑时） | M8 | — |

---

## 10. 验证与 CI

### 10.1 GPUI job 可测部分（无窗口 / headless）

| 测点 | 方式 | 判据 |
| --- | --- | --- |
| 路径解析 | `paths.rs` 单测，覆盖 `APPDATA` 有/无、dev 后缀 | `data_dir()` 以 `\cn.wait.qraft` 结尾；不出现 `Roaming\wait\qraft` |
| 窗口状态往返 | `WindowStateStore` 写 → 读 → 比对 8 字段 | 字段名与 `tauri-plugin-window-state/src/lib.rs:88-104` 逐字一致 |
| 更新 manifest 解析 | 固定 JSON 夹具 → `updater::check` 的解析层（不发网） | `available`/`version`/`install_mode` 正确 |
| 安装方式探测 | `detect_windows_install_kind` 用临时目录 + 假 `uninstall.exe` | NSIS / MSI / Portable 三例（源实现自带同类单测：`shell/updater.rs:241+`） |
| 授权表 | `ScopedPaths` 精确命中 / 子树命中 / 未命中 | 与 `fs.rs:79-93` 同语义（或记录 DIFF-SYS-02） |
| argv 分类 | `classify_arg` 对 40 个扩展名 + 不存在路径 | 只接受存在文件 |
| 单实例 | 集成测试起两个进程（第二个带 `--probe` 立即退出） | 第二进程 exit code 0 且未建窗口；第一进程收到 argv |
| 文件关联读回 | 安装后在 CI Windows runner 读 `HKCU\Software\Classes\.md\OpenWithProgids` | `QraftGpui.md` 存在（需真实安装，标 `#[ignore]`） |
| 字体枚举 | `list_fonts` 非空 | `len() > 0` |

`gpui` job 的构建前提：`gpui-kit` 依赖 X11/Wayland 系统库（`00-master-plan.md` §4.9），`ubuntu-22.04` 需 `libxkbcommon-dev libwayland-dev libxcb1-dev libvulkan-dev` 等。

### 10.2 必须人工的清单

1. 启动到首帧无白闪（`SYS-006`）。
2. 双击 `.md` 起 GPUI 壳并正确打开（`SYS-005`）。
3. 拖入 3 个文件到编辑器区 / 媒体工具区 / 空白区，落点分派正确（`SYS-013/014`）。
4. 关闭带未保存内容的 popout：弹确认、取消后仍在、确认后关闭且主窗清理（`SYS-023`）。
5. 最大化 → 关闭 → 重开，还原位置正确（`SYS-021`）。
6. Mica 在 Win11 22H2+ 生效、Win10 回退不透明（`SYS-048/049`）。
7. 关闭 Smart Detection 后全程无剪贴板读取（用 Process Monitor 观察）。
8. 更新检查：断网 / 无新版本 / 有新版本 三态（`SYS-028`）。

### 10.3 发布物 smoke（`scripts/gpui-smoke.ps1`）

```
1. 安装 qraft-gpui installer（currentUser）
2. 启动 qraft-gpui.exe，等 3s，断言进程存在且窗口标题 = Qraft
3. 关窗，断言进程退出、.window-state.json mtime 更新
4. 归位检查：再次启动，窗口尺寸/位置与上次一致
5. 回退：删除 %APPDATA%\cn.wait.qraft\prefs.json + 卸载 qraft-gpui，确认 qraft.exe 不受影响
```

---

## 11. （可选）与 Tauri 壳共存的风险

| 风险 | 机制 | 缓解 |
| --- | --- | --- |
| `config.json` 并发写 | 两壳都用 `AtomicFile` 全量覆盖（`store/config.rs:260-261`） | `qraft.lock` 排他；后写者赢，但至少不半写 |
| `history.jsonl` 并发追加 | 两壳都 `OpenOptions::append`（`store/history.rs:116-118`） | 行级追加天然安全；`qraft.lock` 只在压缩/轮转时加 |
| 单实例互抢 | mutex 名含 identifier（`windows.rs:66-80`） | `DIFF-SYS-08` |
| 文件关联默认程序冲突 | 两壳都注册 `.md` 等 | ProgId 前缀区分（`SYS-012`）；文档写明「谁后装谁赢」 |
| 更新器互斥 | 两壳各自下载、各自替换 | 首版只打开同一 release 页，无并发写 |
| WebView2 目录 | `%LOCALAPPDATA%\cn.wait.qraft\EBWebView` 被 Tauri 独占 | GPUI 不碰该目录（只在首次导入时只读一次，且要求 Tauri 未运行） |

---

## 覆盖度自检

- **能力数**：13 类（§0 表）。逐项覆盖 §0 的 13 类：单实例 ✅、文件关联 ✅、拖放 ✅、窗口状态 ✅、多窗口 ✅、标题栏 ✅、更新器 ✅、剪贴板 ✅、系统对话框 ✅、Shell 打开 ✅、字体枚举 ✅、Mica ✅、数据路径 ✅。
- **SYS id 数**：58 个（`SYS-001`–`SYS-058`），无重复；另有 `DIFF-SYS-01`–`DIFF-SYS-08`。
- **证据**：Tauri 侧全部为仓库内 `file:line`；插件行为取证于本机 `~/.cargo/registry/src/.../{tauri-plugin-single-instance-2.4.5, tauri-plugin-window-state-2.4.1}`；GPUI 取证于 `gpui-kit-0.11.0`、`gpui-pre-0.3.14`、`gpui-pre-windows-0.3.14`、`gpui-component-0.11.0` 源码。
- **标「待核实」的点**：①`App::quit()` 的 GPUI 签名；②窗口激活/失焦事件名（`on_window_activated` 一类）；③rfd 0.17 的 `FileDialog::set_file_name` 精确签名（只确认该 crate 已缓存）；④minisign 校验的轻量 Rust 实现（`tauri-plugin-updater` 内部用什么、能否单独复用）；⑤`WindowStateStore::update` 里 `WindowBounds` 与 `tauri-plugin-window-state` 的 `x/y/width/height` 精确换算（多显示器负坐标场景）。
- **与 `00-master-plan.md` 不一致之处**（已实测）：⑥popout 不是固定 6/7 个窗，而是「任意非 special 工具一窗」，仅 5 个工具有自定义尺寸（`tool-catalog.ts:496/516/566/589/615`）；①Mica 应为「GPUI 原生 `MicaBackdrop`」而非「透明窗 + DWM 叠加」；②字体枚举不需要迁 DirectWrite，用 `TextSystem::all_font_names()`；③`gpui-pre` 实锁 0.3.14 而非 0.3.12；④系统通知在 GPUI 平台层**已实现**（Windows toast），但 Qraft 无此能力，按 `SYS-056` 不新增；⑤`tauri-plugin-window-state` 的写盘非原子，需改为原子写。
