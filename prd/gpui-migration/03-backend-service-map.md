# Qraft GPUI 迁移 · 后端能力与 Service 层映射

> 状态：执行阶段（`04-capability-decision-table.md` 已于 2026-12-04 经用户确认）· 编写日期 2026-12-03 · 基线 commit `8395859`
> 配套：`00-master-plan.md`（里程碑与架构）、`01-ui-parity-inventory.md`（逐行台账）、`02-gpui-kit-api-map.md`（GPUI API）。
> 用途：M0 建 crate、M3–M8 写 service / 系统能力时查本文件；**业务规则一律落 `qraft-runtime` 或 `qraft-core`，GPUI 壳只做编排与事件转发**。

## 一页结论

1. **62 条 IPC 命令** = 工具执行 9 + 配置/历史 6 + 文件系统 33 + 媒体/网络/系统/窗口 14（`crates/qraft-tauri/src/lib.rs:269-332`、`crates/qraft-tauri/src/commands/*`）。复用分档：**22 条直接复用**（qraft-core 工具执行器、media/net/regex_lab 已有 Tauri-free 逻辑）、**20 条先下沉 `qraft-runtime`**（store/config、history、file_history、large_file、fs_write、fs_watch、text_encoding、png/gif、ip_lookup、AuthorizedPaths 等）、**20 条在 GPUI 壳重写**（dialog / reveal / updater / window / app / clipboard / font 等系统能力入口）。
2. **依赖方向**：`qraft-gpui → qraft-runtime → qraft-core`（另加 `qraft-core` 直连）。`qraft-gpui` **不得依赖 Tauri 根包 `qraft`**；`qraft-runtime` 以测试先行的方式从 `crates/qraft-tauri/src/{store,media,net,regex_lab}` 迁移，Tauri 命令层改为薄封装（双壳共用同一实现，行为零回归）。
3. **数据契约不变**：GPUI 与 Tauri 共用 `%APPDATA%\cn.wait.qraft\{config.json,history.jsonl,.window-state.json,file-history/}`；localStorage 的收藏/最近/主题/窗口偏好迁到 GPUI 自己的 `prefs.json`（首次从 WebView2 LevelDB 只读导入，失败回退默认值 + 设置页导入/导出）。回退 = 删 `prefs.json`，Tauri 侧零改动。
4. **10 个后端工具**直接复用（`qraft-core`，2 个流式：folder_analyzer / hash_calculator）；GPUI 本版交付 43 个工具（pdf/office 砍入口、markdown 暂缓，见 `04`），业务不复制（纯前端 36 个的 TS 逻辑按台账逐条移植成 Rust 纯函数，放 `qraft-gpui/src/logic/` 或工具目录，不依赖窗口）。
5. **系统能力按 Qraft 实际清单**：单实例、文件关联/拖放（GPUI 原生 `on_drop::<ExternalPaths>`）、窗口状态/popout、更新器、剪贴板、系统文件对话框、Shell 打开、字体枚举、Mica 背景。**没有**托盘 / 全局热键 / 系统通知 / 开机自启 / 系统消息框 / 打印（print 仅 MarkdownEditor 一处，登录砍掉清单）；Argus 的托盘/热键/服务不得带入。
6. **关键坑（已实测）**：两壳同 identifier → single-instance mutex 名相同，GPUI 必须用 `{identifier}-gpui` 后缀（否则先启动者胜、另一壳退出）；`on_window_should_close` 是同步布尔，需自研「首次拒绝 + 确认后再关」两阶段状态机；Mica 用 `WindowBackgroundAppearance::MicaBackdrop`，不需要 window-vibrancy；字体用 `TextSystem::all_font_names()`，不迁 DirectWrite；`tauri-plugin-window-state` 的写盘非原子且无 label 清理路径（GPUI 侧自管 `.window-state.json` 并做原子写）。
7. **事件层**：17 个事件名、19 处 emit 全部映射为 `Entity<AppEventBus>` 的 `AppEvent` 变体，接收侧合帧（流式 ≤1 次/帧）；`window.emit_to` 的定向投递改为按 `WindowId` 定向派发；`history_cleared` 现状只发不收（F6），不迁。
8. **更新器首版**：检查更新 + 打开下载页（读 `latest.json` 的 version/notes/pub_date/platforms 字段）；自动下载安装留 M8 后半，缺 minisign 校验与安装器调用，缺件表见 03b §4.2。

## 怎么用

1. 建 crate / 写 service：先读第一部分 §8（service 文件树与签名草案）与第二部分 §8（system service 9 文件）。
2. 写某条命令的 GPUI 版：先在第一部分 §3 命令总表查它的分组、复用方式与 GPUI 方案列，再读对应 §4–§7 的现状与事件。
3. 系统能力：第二部分 §0 总览表 → 对应小节 §1–§7；平台细节（注册表/NSIS/Mica/DPI）以 §7 为准。
4. 任何「Tauri 有、GPUI 没有」的能力必须登记到 `00-master-plan.md` §9 差异表；不得静默省略。

## 目录

- A·1. 一页总览
- A·2. IPC 契约与错误
- A·3. 命令总表（62 条）
- A·4. 工具执行链路
- A·5. 配置 / 历史持久化
- A·6. 文件系统命令
- A·7. 事件与状态
- A·8. 建议的 GPUI service 层
- A·9. 风险
- B·0. 系统能力总览
- B·1. 单实例与启动参数
- B·2. 文件关联、拖放与路径授权
- B·3. 窗口状态、主窗与 popout 多窗
- B·4. 更新器
- B·5. 剪贴板、对话框、Shell、字体
- B·6. 数据路径与 localStorage 迁移
- B·7. Windows 平台细节与打包
- B·8. GPUI system service 层设计
- B·9. 能力降级 / 风险登记
- B·10. 验证与 CI
- B·11. （可选）与 Tauri 壳共存的风险


## 第一部分 IPC 命令与 Service 层（命令契约 / 62 条总表 / 工具执行 / 配置历史持久化 / 文件系统 / 事件 / service 划分 / 风险）


> 依据 `prd/gpui-migration/.spec.md`。范围：`apps/desktop-tauri/src/lib/ipc.ts` + `crates/qraft-tauri/src/lib.rs` 的 62 条命令注册、`commands/`、`shell/`、`store/`、`media/`、`net/`、`regex_lab/`、`qraft-core` 引擎与 10 个后端工具、17 个 Tauri 事件；不含工具 UI 布局（见 01c/01d）与壳层视觉（见 01a/01b）。
> 证据均为当前仓库真实行号（`grep -n` / `awk` 核对）；GPUI 签名按 gpui 0.11 习惯写法给出，无法从仓库证实处标「待验证」。
> 命令条数核对：`crates/qraft-tauri/src/lib.rs:269-332` 的 `invoke_handler` 数组恰好 **62** 条，与 `#[tauri::command]` 生产函数一一对应（另有 1 处测试用命令、4 条前端无生产调用点的命令，见 §1.4）。

### 1. 一页总览

#### 1.1 分组统计（62 条）

「纯转发」= 壳内零决策、直接调 `*_inner` 或领域函数；「壳编排」= 含授权校验/事件发射/任务注册/历史落盘的组合逻辑；「领域模块」= 逻辑在 Tauri-free 但不在 `qraft-core` 的模块（`store/`、`media/`、`net/`、`regex_lab/`、`store/file_history`）；「qraft-core」= 执行体就在工具引擎；「壳平台」= 依赖 Tauri 插件或宿主窗口能力，GPUI 必须重写。

| 分组 | 条数 | 纯转发 | 壳编排 | 领域模块 | qraft-core | 壳平台（必须重写） |
| --- | --- | --- | --- | --- | --- | --- |
| 工具执行（tool_* 5 + regex 4） | 9 | 0 | 3 | 4 | 2 | 0 |
| 配置 / 历史 | 6 | 0 | 0 | 6 | 0 | 0 |
| 文件系统（fs 26 + large_file 4 + watch 1 + md_assets 2） | 33 | 7 | 14 | 3 | 0 | 9 |
| 媒体（png/gif） | 2 | 2 | 0 | 0 | 0 | 0 |
| 网络（ip_lookup） | 1 | 1 | 0 | 0 | 0 | 0 |
| 系统（app 7 + clipboard 2 + font 1） | 10 | 1 | 0 | 0 | 0 | 9 |
| 窗口（window_close_ready） | 1 | 0 | 0 | 0 | 0 | 1 |
| **合计** | **62** | **11** | **17** | **13** | **2** | **19** |

#### 1.2 复用方式（与上表正交的第二维）

| 复用方式 | 条数 | 含义 | 典型命令 |
| --- | --- | --- | --- |
| 直接复用 | 24 | 逻辑已在 Tauri-free 模块，GPUI 只换调用壳 | tool_list、config_*、history_*、fs_read_dir/rename/delete/mtime、file_history_*、png_compress、gif_encode、ip_lookup、regex_*、app_version |
| 先下沉共享 crate | 19 | 业务散在 `commands/fs.rs` 的 `*_inner` 里，需先抽到 Tauri-free crate 才能双壳共用 | tool_execute、tool_execute_stream、tool_cancel、fs_read/write_text_file_encoded、fs_write_file、fs_authorize_dropped_paths、fs_large_file_*、fs_read_pdf*、fs_read_office、md_* |
| 壳内重写 | 19 | 强依赖 Tauri 插件/窗口/webview，GPUI 无等价调用面 | 全部 `*_dialog`（6 条）、clipboard 2、updater 3、fs_reveal、fs_watch、window_close_ready、app_quit、app_pull_open_files、list_system_fonts |

#### 1.3 qraft-core 可直接复用面（不改一行代码）

| 能力 | 位置 | GPUI 用法 |
| --- | --- | --- |
| 工具元数据静态注册 | `qraft-core/src/core/registry.rs`（`inventory` + `ToolRegistry::global()`） | 进程启动一次 `ToolRegistry::global()`，`tool_list` 直接 `executor.list_tools()` |
| 执行与三重隔离 | `core/executor.rs`（`execute` / `execute_stream`，`catch_unwind` + `tokio::select!` 超时/取消） | 原样注入 `ToolExecutor`，超时与 panic 语义不变 |
| 错误体系 | `core/error.rs`（`ToolError` 8 变体、`EngineError` 4 变体） | 转 `ServiceError` 后上抛；`code()` 已稳定可做 i18n key |
| Context 注入 | `core/context.rs`（`ToolContext{cancel_token,config,history_sink}`） | 实现自己的 `HistorySink` 即可接 GPUI 存储 |
| 10 个后端工具 | `qraft-core/src/tools/*.rs`（`mod.rs:1-11`） | `backendId` 映射不变，直接调用 |
| 大文件索引/扫描 | `crates/qraft-tauri/src/media/large_file.rs`（Tauri-free，常量见 §6.3） | 抽 crate 后直接复用（`scan_large_file` / 窗口读取） |
| PNG / GIF / 文本编码 / 原子写 | `media/png.rs`、`media/gif.rs`、`media/text_encoding.rs`、`media/fs_write.rs` | 直接复用（无 Tauri 依赖） |
| 正则引擎 | `crates/qraft-tauri/src/regex_lab/mod.rs` | 直接复用（4 条命令均为纯函数） |
| IP 归属 | `net/ip_lookup.rs`（域名白名单内） | 直接复用，白名单规则随迁 |

#### 1.4 事实核对（写文档时发现的不符点）

| # | 事实 | 证据 | 影响 |
| --- | --- | --- | --- |
| F1 | `invoke_handler` 62 条，但 `tool_metadata`、`fs_read_file`、`fs_read_pdf_info`、`app_version` 四条前端**无生产调用点**（仅测试/注释） | `apps/desktop-tauri/src/lib/ipc.test.ts:77`（tool_metadata）；`pdfOps.ts:19`、`PdfEditor.tsx:1087` 仅注释；`fs_read_file`/`app_version` 全仓无 JS 调用 | 迁移可后置；但 `fs_read_file` 是唯一无上限、返回 `String` 的读文本入口，保留兼容 |
| F2 | 3 条命令不套 `CommandResponse`：`app_check_update`（裸 `CheckUpdateResponse`）、`app_install_update`（裸 `Result<(), AppError>`）、`list_system_fonts`（裸 `Vec<FontInfo>`） | `app.rs:205`、`app.rs:277`、`font.rs:37` | 前端只能裸 `invoke`；GPUI service 需统一为 `Result<T,ServiceError>` |
| F3 | 生产路径用 Tauri `app_config_dir()`/`app_data_dir()`（`lib.rs:159-167`），`qraft-runtime::paths` 已按同一规则实现；旧 `store/mod.rs` 的 `ProjectDirs` 定义在 M0 下沉时删除 | `crates/qraft-tauri/src/lib.rs:159-167`；`crates/qraft-runtime/src/paths.rs:17-115` | 数据路径安装版为 `config_dir()/cn.wait.qraft`；GPUI 用 `QRAFT_APP_IDENTIFIER` 覆盖 dev identifier |
| F4 | `ToolContext.config` 恒为 `Value::Null`，工具从不读用户配置 | `commands/tool.rs:114-145` | GPUI 不要假设「工具能拿到 config」，注入面只有 cancel + history |
| F5 | 流式事件无节流/背压；`tool_progress` 载荷比 TS 类型多 `percent`/`message` 两字段 | `commands/tool.rs:214-224`；`apps/desktop-tauri/src/types/ipc.ts` 的 `ToolProgressPayload` | GPUI 需在接收侧合帧，否则 chunk 级刷新会打爆渲染 |
| F6 | `history_cleared` 只发不收：前端全仓无监听（`historyStore` 清空走乐观更新） | `commands/history.rs:56`；`apps/desktop-tauri/src/` grep 无监听 | 可判定为死事件，GPUI 不迁 |
| F7 | 前端 `UserConfig.favorites` 不在 Rust `UserConfig` 里，实际持久化在 `uiStore` 的 localStorage | `apps/desktop-tauri/src/types/config.ts:137-148`；`apps/desktop-tauri/src/store/uiStore.ts:30`；`store/config.rs:24-36` | config.json 不承载收藏；GPUI 需独立收藏存储（M1） |
| F8 | `config_set` Rust 返回 `()`，前端按 `safeInvoke<boolean>` 解包（只判 `ok`） | `config.rs:134`；`configStore.ts:140` | 契约松散但无害；GPUI 直接 `Result<()>` |

### 2. IPC 契约与错误

#### 2.1 CommandResponse envelope

Rust 侧所有命令（F2 三条除外）签名为 `Result<CommandResponse<T>, AppError>`，`CommandResponse` 定义在 `crates/qraft-tauri/src/shell/response.rs:17-24`（`#[serde(rename_all="camelCase")]`）：

```json
{ "success": true,  "data": <T>, "error": null, "code": "OK" }
{ "success": false, "data": null, "error": {"kind":"ERR_...","detail":"…","message":"…"}, "code": "ERR_..." }
```

- 成功：`CommandResponse::ok(data)`（`response.rs:38`，code 恒 `"OK"`）；void 用 `ok_empty()`（`:62-66`，`data` 为 `T::default()`，不是 `null`）。
- 失败：Rust 几乎从不构造 `err(...)`，而是 `Err(AppError)` 直接返回——**此时 Tauri 把 AppError 自身序列化成 promise rejection**，wire 形状是 `{"kind":"ERR_*","detail":…}`（`qraft-core/src/core/error.rs:194-233`），**没有 `message` 字段**。`CommandResponse.error` 只在壳内显式 `CommandResponse::err` 时出现（当前无生产调用点），属冗余分支。
- `ErrorInfo`（`response.rs:27-31`）的 `detail` 是 `String`（`e.to_string()`），`kind` 是 `AppError::code()`；与 wire rejection 的 `detail`（可为 JSON 对象）**不同构**，前端两套逻辑分别处理。

#### 2.2 三层错误与序列化

| 层 | 类型 | 变体 | 序列化 |
| --- | --- | --- | --- |
| 工具 | `ToolError`（`core/error.rs`） | `InvalidInput`/`ParseFailed`/`Timeout(Duration)`/`Cancelled`/`InputTooLarge{size,max}`/`ToolNotFound`/`OutOfMemory{size,max}`/`Internal` | `#[serde(tag="kind",content="detail",rename_all="snake_case")]`，如 `{"kind":"invalid_input","detail":"…"}`；`code()` → `ERR_INVALID_INPUT`/`ERR_PARSE_FAILED`/`ERR_TIMEOUT`/`ERR_CANCELLED`/`ERR_INPUT_TOO_LARGE`/`ERR_TOOL_NOT_FOUND`/`ERR_OUT_OF_MEMORY`/`ERR_INTERNAL`；`is_retryable()` 仅 Timeout/Internal |
| 引擎 | `EngineError` | `RegistryError`/`ExecutorError`/`Tool(#[from])`/`ToolNotFound` | `code()`：Tool 透传、其余 `ERR_REGISTRY`/`ERR_EXECUTOR`/`ERR_TOOL_NOT_FOUND` |
| 壳 | `AppError`（14 变体） | Tool/Engine/Config/History/Io/Unsupported/FileTooLarge{size,max}/FileModified{mtime_ms}/FileNotFound/Permission/Forbidden/AlreadyExists/Internal/Unknown | 手写 `Serialize` 只出 `{kind,detail}`；不套 envelope 的 3 条见 F2 |

`AppError` 的 code 全表（`core/error.rs` `code()`）：`ERR_TOOL`（Tool 透传 + Engine::Tool 固定值）/`ERR_REGISTRY`/`ERR_EXECUTOR`/`ERR_CONFIG_IO`/`ERR_HISTORY_IO`/`ERR_FILE_IO`/`ERR_FILE_UNSUPPORTED`/`ERR_FILE_TOO_LARGE`/`ERR_FILE_MODIFIED`/`ERR_FILE_NOT_FOUND`/`ERR_PERMISSION_DENIED`（Permission 与 Forbidden 共用）/`ERR_ALREADY_EXISTS`/`ERR_INTERNAL`。`FileTooLarge.detail={size,max}`、`FileModified.detail={mtimeMs}`、`Tool.detail` 是嵌套 `ToolError` 对象。

#### 2.3 前端解包 / 文案规则

- `apps/desktop-tauri/src/lib/ipc.ts` 只提供 4 个通用函数，**没有逐命令包装**：`invoke`（:155 透传）、`safeInvoke`（:164 解包+归一化 reject）、`listen`（:177）、`invokeCommand`（:187 失败 throw `CommandError`）。
- `unwrapResponse`（:138-153）：`success && data!==undefined` → `ok(data)`；否则 `code = error.kind ?? error.code`、`message = error.message`、`details = error.detail ?? error.details`。
- `normalizeIpcError`（:101-136）：reject 载荷为 `{kind,detail}` 时 `detail` 经 `formatStructuredDetail` 合成人话——`ERR_FILE_TOO_LARGE`→`file too large: {size} bytes (max {max})`；`ERR_OUT_OF_MEMORY`→`out of memory: …`；`ERR_TIMEOUT` + `{secs}`→`timeout after {secs}s`；其它带 `size/max`→`input too large: …`（:68-99）。`extractDetailMessage` 递归取最内层字符串（深度<4，:49-58），所以嵌套 `ToolError` 能取出 `detail`。
- `apps/desktop-tauri/src/lib/format-error.ts:22-38`：有 `CommandError` 时先剥 Rust `Display` 前缀（`parse failed: `、`invalid input: `、`internal error: `、`input too large: `、`tool not found: `、`timeout after `、`out of memory: `），再拼 `CODE: 正文`。
- 绕过 `apps/desktop-tauri/src/lib/ipc.ts` 的调用点（GPUI 统一后应消失）：`useUpdateCheck.ts:76/100/107/114/124` 用裸 `invoke`；`apps/desktop-tauri/src/lib/fonts.ts:28` 用裸 `invoke`。

#### 2.4 超时 / 取消 / 流式协议

| 机制 | 现状 | 证据 |
| --- | --- | --- |
| 超时 | 无 IPC 层超时；`ToolExecutor` 按 `metadata.timeout_secs`（缺省 5s）执行 `tokio::time::timeout`，超时→`ToolError::Timeout`→`ERR_TIMEOUT` | `core/executor.rs`；工具元数据 `base64_codec 5s`、`folder_analyzer 120s`、`hash_calculator 60s` |
| 取消 | `tool_execute` 每次 `CancellationToken::new()` 且调用方拿不到 token（不可取消）；流式/大文件扫描才注册 token 到 `StreamingTaskRegistry` | `commands/tool.rs:114-145`；`shell/state.rs:25-96` |
| 同步流式 | `tool_execute_stream` 立即返回 `taskId`，随后 4 类事件推送；成功先 emit `tool_completed` 再落历史；`taskId = uuid v4`；同一 tool 可并发多任务 | `commands/tool.rs:162-278` |
| 事件载荷 | `tool_progress{taskId,percent,message,processed,total}`、`tool_chunk{taskId,text}`、`tool_completed{taskId,output}`、`tool_failed{taskId,error:ToolError}`（`:214-273`） | 同上 |
| 取消语义 | `tool_cancel` 未命中任务返回 `AppError::Permission("task not found or already completed: …")`（`ERR_PERMISSION_DENIED`，语义奇怪但保留） | `commands/tool.rs:281-289` |
| 大文件进度 | `app:large-file-progress` / `app:large-file-search-progress`，payload `{path,scanned,total}`，每 64MB 一次，`spawn_blocking` 执行 | `commands/fs_large_file.rs:52-70,150-170`；`media/large_file.rs` `PROGRESS_REPORT_BYTES=64MB` |

#### 2.5 GPUI 侧对应设计

```rust
// services/mod.rs
pub type ServiceResult<T> = Result<T, ServiceError>;

#[derive(Clone, Debug)]
pub struct ServiceError {
    pub code: &'static str,          // 与 AppError/ToolError::code() 同值，直接做 i18n key
    pub detail: serde_json::Value,   // 原样保留 {size,max}/{mtimeMs}/嵌套 ToolError
    pub retryable: bool,
}
impl ServiceError {
    pub fn i18n_key(&self) -> String;                 // errors.<code>
    pub fn text(&self, l: &Locale) -> String;         // 参数化渲染，不再把英文 Rust 文案直接上屏
}
impl From<AppError> for ServiceError { /* … */ }
impl From<ToolError> for ServiceError { /* … */ }

// 事件通道：Entity<EventBus> 实现 gpui::EventEmitter<AppEvent>（待验证 0.11 的 EventEmitter 形态）
pub enum AppEvent {
    ToolProgress { task_id: String, percent: u8, message: String, processed: u64, total: u64 },
    ToolChunk { task_id: String, text: String },        // 接收侧合帧，最多每帧一次重绘
    ToolCompleted { task_id: String, output: ToolOutput },
    ToolFailed { task_id: String, error: ServiceError },
    ConfigChanged { key: String, new_value: serde_json::Value },
    HistoryAdded(HistoryEntry),
    FsExternalChange { path: PathBuf },
    OpenFile(PendingOpenItem),
    LargeFileProgress { path: PathBuf, scanned: u64, total: u64 },
    UpdaterProgress { percent: u8 },
}
```

取代 `2.3` 的 envelope：GPUI 内部不再有 `success/data/error/code` 四件套与 promise rejection 双形态，service 一律 `Result<T, ServiceError>`；前端「先 rsplit 前缀再拼 code」的 `format-error.ts` 逻辑随 Tauri 一起退役，改由 `ServiceError::text(&Locale)` 统一渲染。事件订阅由 `Entity<EventBus>` + `cx.subscribe` 完成（替代 17 个 Tauri `emit`）。

### 3. 命令总表（62 条）

#### 3.1 工具执行（9 条）

| 命令 | Rust 入口 file:line | 前端调用点 file:line | 参数 DTO | 返回 DTO | 业务逻辑位置 | GPUI service 方法 | 复用方式 | 里程碑 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| tool_list | crates/qraft-tauri/src/commands/tool.rs:305 | apps/desktop-tauri/src/store/toolStateStore.ts:63 | — | Vec<ToolMetadata> | qraft-core | tool::list(&ToolService) -> Vec<ToolMetadata> | 直接 | M1 |
| tool_metadata | crates/qraft-tauri/src/commands/tool.rs:317 | 仅 apps/desktop-tauri/src/lib/ipc.test.ts:77（无生产调用） | {toolId} | ToolMetadata | qraft-core | tool::metadata(&ToolService,&str) -> ServiceResult<ToolMetadata> | 直接 | M1 |
| tool_execute | crates/qraft-tauri/src/commands/tool.rs:333 | apps/desktop-tauri/src/tools/Base64Codec.tsx:454,550；ColorConverter.tsx:114；HashCalculator.tsx:119 | {toolId, input:ToolInput} | ToolOutput | 壳编排（授权+取消令牌+history sink） | tool::execute(&ToolService,&str,ToolInput,cx) -> Task<ServiceResult<ToolOutput>> | 先下沉 | M1 |
| tool_execute_stream | crates/qraft-tauri/src/commands/tool.rs:354 | HashCalculator.tsx:142；folder-analyzer/analyzerApi.ts:50；toolStateStore.ts:83 | {toolId,filePath,text?,params?} | String(taskId) | 壳编排（任务表+事件+落历史） | tool::start_stream(..) -> Task<ServiceResult<StreamHandle>> | 先下沉 | M1 |
| tool_cancel | crates/qraft-tauri/src/commands/tool.rs:381 | HashCalculator.tsx:108,214；analyzerApi.ts:73；toolStateStore.ts:103 | {taskId} | () | 壳编排（注册表取消） | tool::cancel(&ToolService,&str) -> ServiceResult<()> | 先下沉 | M1 |
| regex_live | crates/qraft-tauri/src/commands/regex_lab.rs:22 | apps/desktop-tauri/src/tools/RegexTester.tsx:161 | RegexLiveInput{pattern,flags,testText,substitution} | RegexLiveOutput | 领域模块 | regex::live(&RegexLiveInput) -> ServiceResult<RegexLiveOutput> | 直接 | M5 |
| regex_tests | crates/qraft-tauri/src/commands/regex_lab.rs:34 | apps/desktop-tauri/src/tools/RegexTester.tsx:831 | {pattern,flags,cases[]} | RegexTestsOutput | 领域模块 | regex::tests(&str,&str,&[RegexTestCase]) -> ServiceResult<RegexTestsOutput> | 直接 | M5 |
| regex_codegen | crates/qraft-tauri/src/commands/regex_lab.rs:50 | apps/desktop-tauri/src/tools/RegexTester.tsx:1127 | {language,pattern,flags,substitution?} | CodegenOutput | 领域模块 | regex::codegen(CodegenLanguage,..) -> ServiceResult<CodegenOutput> | 直接 | M5 |
| regex_debug | crates/qraft-tauri/src/commands/regex_lab.rs:70 | apps/desktop-tauri/src/tools/RegexTester.tsx:1112 | {pattern,flags,text} | RegexDebugOutput | 领域模块 | regex::debug(&str,&str,&str) -> ServiceResult<RegexDebugOutput> | 直接 | M5 |

#### 3.2 配置 / 历史（6 条）

| 命令 | Rust 入口 file:line | 前端调用点 file:line | 参数 DTO | 返回 DTO | 业务逻辑位置 | GPUI service 方法 | 复用方式 | 里程碑 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| config_get | crates/qraft-tauri/src/commands/config.rs:121 | jsonFormatterStore.ts:344-345；markdownEditorDocsStore.ts:323；textCompareStore.ts:278 | {key} | Option<Value> | 领域模块（`store/config.rs` 下钻） | config::get(&ConfigService,&str) -> ServiceResult<Option<Value>> | 直接 | M1 |
| config_set | crates/qraft-tauri/src/commands/config.rs:134 | jsonFormatterStore.ts:550,560；markdownEditorDocsStore.ts:588；textCompareStore.ts:411 | {key,value:Value} | () | 领域模块（写入+`config_changed`） | config::set(&ConfigService,&str,Value) -> ServiceResult<()> | 直接 | M1 |
| config_get_all | crates/qraft-tauri/src/commands/config.rs:149 | apps/desktop-tauri/src/store/configStore.ts:93 | — | UserConfig | 领域模块 | config::get_all(&ConfigService) -> ServiceResult<UserConfig> | 直接 | M1 |
| config_reset | crates/qraft-tauri/src/commands/config.rs:161 | apps/desktop-tauri/src/store/configStore.ts:140 | {key} | () | 领域模块（删键+emit null） | config::reset(&ConfigService,&str) -> ServiceResult<()> | 直接 | M1 |
| history_list | crates/qraft-tauri/src/commands/history.rs:69 | apps/desktop-tauri/src/store/historyStore.ts:67 | {limit?} | Vec<HistoryEntry>（snake_case） | 领域模块（`store/history.rs`） | history::list(&HistoryService,Option<u32>) -> ServiceResult<Vec<HistoryEntry>> | 直接 | M1 |
| history_clear | crates/qraft-tauri/src/commands/history.rs:82 | apps/desktop-tauri/src/store/historyStore.ts:76 | — | () | 领域模块（清空+emit） | history::clear(&HistoryService) -> ServiceResult<()> | 直接 | M1 |

#### 3.3 文件系统（33 条）

| 命令 | Rust 入口 file:line | 前端调用点 file:line | 参数 DTO | 返回 DTO | 业务逻辑位置 | GPUI service 方法 | 复用方式 | 里程碑 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| fs_read_file | crates/qraft-tauri/src/commands/fs.rs:560 | 无生产调用 | {path} | String | 纯转发 | fs::read_file(&FsService,&str) -> ServiceResult<String> | 先下沉 | M6 |
| fs_write_file | crates/qraft-tauri/src/commands/fs.rs:574 | code-editor-workspace/fileOps.ts:389 | {path,content} | () | 壳编排（快照+原子写） | fs::write_text(&FsService,&str,&str) -> ServiceResult<()> | 先下沉 | M6 |
| fs_save_bytes | crates/qraft-tauri/src/commands/fs.rs:593 | Base64Codec.tsx:673；markdown-export.ts:150；pdf/pdfOps.ts:118；office/OfficeEditor.tsx:529 | {fileName,base64,mime} | Option<String> | 壳平台（保存对话框+mime→ext） | fs_dialog::save_bytes(..) -> Task<ServiceResult<Option<PathBuf>>> | 壳内重写 | M6 |
| fs_save_text_file_encoded | crates/qraft-tauri/src/commands/fs.rs:646 | markdown-export.ts:168；fileOps.ts:467 | {fileName,content,encoding} | Option<String> | 壳平台（对话框+encode_text） | fs_dialog::save_text_encoded(..) -> Task<ServiceResult<Option<PathBuf>>> | 壳内重写 | M6 |
| fs_open_dialog | crates/qraft-tauri/src/commands/fs.rs:753 | folder-analyzer/analyzerApi.ts:24；fileOps.ts:132 | — | OpenFileOutcome | 壳平台（对话框+授权+读） | fs_dialog::open_text(..) -> Task<ServiceResult<OpenFileOutcome>> | 壳内重写 | M6 |
| fs_open_folder_dialog | crates/qraft-tauri/src/commands/fs.rs:858 | analyzerApi.ts:18；fileOps.ts:137 | — | Option<OpenFolderResult> | 壳平台 | fs_dialog::open_folder(..) -> Task<ServiceResult<Option<PathBuf>>> | 壳内重写 | M6 |
| fs_pick_file_path | crates/qraft-tauri/src/commands/fs.rs:893 | apps/desktop-tauri/src/tools/HashCalculator.tsx:222 | — | Option<PickedFileMeta> | 壳平台 | fs_dialog::pick_file(..) -> Task<ServiceResult<Option<PickedFileMeta>>> | 壳内重写 | M6 |
| fs_read_dir | crates/qraft-tauri/src/commands/fs.rs:936 | fileOps.ts:143 | {path} | Vec<DirEntryInfo> | 纯转发（授权+read_dir） | fs::read_dir(&FsService,&str) -> ServiceResult<Vec<DirEntryInfo>> | 直接 | M6 |
| fs_create_entry | crates/qraft-tauri/src/commands/fs.rs:949 | fileOps.ts:152 | {path,isDir} | String | 纯转发 | fs::create_entry(&FsService,&str,bool) -> ServiceResult<PathBuf> | 直接 | M6 |
| fs_rename_entry | crates/qraft-tauri/src/commands/fs.rs:963 | fileOps.ts:161 | {oldPath,newPath} | String | 纯转发 | fs::rename(&FsService,&str,&str) -> ServiceResult<PathBuf> | 直接 | M6 |
| fs_delete_entry | crates/qraft-tauri/src/commands/fs.rs:977 | fileOps.ts:170 | {path} | () | 纯转发 | fs::delete(&FsService,&str) -> ServiceResult<()> | 直接 | M6 |
| fs_reveal_in_explorer | crates/qraft-tauri/src/commands/fs.rs:688 | fileOps.ts:434 | {path} | () | 壳平台（`shell/fs_reveal.rs`） | shell::reveal(&Path) -> ServiceResult<()> | 壳内重写 | M8 |
| fs_authorize_dropped_paths | crates/qraft-tauri/src/commands/fs.rs:1021 | HashCalculator.tsx:256；analyzerApi.ts:30 | {paths:Vec<String>} | Vec<DroppedKind> | 壳编排（dir/file 分类+授权） | fs::authorize_dropped(&FsService,&[String]) -> ServiceResult<Vec<DroppedKind>> | 先下沉 | M6 |
| fs_read_text_file_encoded | crates/qraft-tauri/src/commands/fs.rs:1041 | fileOps.ts:201,213 | {path,encoding?,force?} | EncodedTextContent | 壳编排（授权+探测+20MB 上限） | fs_codec::read_text(..) -> Task<ServiceResult<EncodedTextContent>> | 先下沉 | M6 |
| fs_write_file_encoded | crates/qraft-tauri/src/commands/fs.rs:1071 | fileOps.ts:423,427 | {path,content,encoding,expectedMtime?} | () | 壳编排（mtime 冲突+快照+原子写） | fs_codec::write_text(..) -> Task<ServiceResult<()>> | 先下沉 | M6 |
| fs_file_history_list | crates/qraft-tauri/src/commands/fs.rs:1151 | fileOps.ts:493 | {path} | Vec<FileSnapshotMeta> | 领域模块（`store/file_history.rs`） | fs::history_list(&FsService,&str) -> ServiceResult<Vec<FileSnapshotMeta>> | 直接 | M6 |
| fs_file_history_get | crates/qraft-tauri/src/commands/fs.rs:1166 | fileOps.ts:502 | {path,snapshotId} | String | 领域模块 | fs::history_get(&FsService,&str,&str) -> ServiceResult<String> | 直接 | M6 |
| fs_file_history_clear | crates/qraft-tauri/src/commands/fs.rs:1182 | fileOps.ts:511 | {path} | () | 领域模块 | fs::history_clear(&FsService,&str) -> ServiceResult<()> | 直接 | M6 |
| fs_file_mtime | crates/qraft-tauri/src/commands/fs.rs:1201 | fileOps.ts:175 | {path} | u64(ms) | 纯转发（授权+stat） | fs::mtime(&FsService,&str) -> ServiceResult<u64> | 直接 | M6 |
| fs_read_pdf | crates/qraft-tauri/src/commands/fs.rs:1239 | pdf/pdfOps.ts:87,98 | {path} | PdfFileContent | 壳编排（100MB 上限+解析） | fs_pdf::read(&FsService,&str) -> Task<ServiceResult<PdfFileContent>> | 先下沉 | M7 |
| fs_read_pdf_info | crates/qraft-tauri/src/commands/fs.rs:1276 | 仅注释 pdfOps.ts:19、PdfEditor.tsx:1087 | {path} | PdfFileInfo | 壳编排 | fs_pdf::info(&FsService,&str) -> Task<ServiceResult<PdfFileInfo>> | 先下沉 | M7 |
| fs_read_pdf_chunk | crates/qraft-tauri/src/commands/fs.rs:1318 | pdfOps.ts:59 | {path,offset,length} | PdfChunkContent | 壳编排（2MB 钳制） | fs_pdf::read_chunk(..) -> Task<ServiceResult<PdfChunkContent>> | 先下沉 | M7 |
| fs_save_bytes_to_path | crates/qraft-tauri/src/commands/fs.rs:1363 | pdfOps.ts:109 | {path,base64} | bool | 壳编排（授权+原子写） | fs::save_bytes_to_path(&FsService,&str,&[u8]) -> ServiceResult<bool> | 先下沉 | M7 |
| fs_open_pdf_dialog | crates/qraft-tauri/src/commands/fs.rs:1387 | pdfOps.ts:74 | — | Option<PdfFileInfo> | 壳平台 | fs_dialog::open_pdf(..) -> Task<ServiceResult<Option<PdfFileInfo>>> | 壳内重写 | M7 |
| fs_read_office | crates/qraft-tauri/src/commands/fs.rs:1459 | office/officeOps.ts:44 | {path} | OfficeFileContent | 壳编排（100MB 上限+解析） | fs_office::read(&FsService,&str) -> Task<ServiceResult<OfficeFileContent>> | 先下沉 | M7 |
| fs_open_office_dialog | crates/qraft-tauri/src/commands/fs.rs:1496 | officeOps.ts:39 | — | Option<OfficeFileMeta> | 壳平台 | fs_dialog::open_office(..) -> Task<ServiceResult<Option<OfficeFileMeta>>> | 壳内重写 | M7 |
| fs_large_file_info | crates/qraft-tauri/src/commands/fs_large_file.rs:42 | fileOps.ts:331 | {path,scanId} | LargeFileInfo | 壳编排（索引+进度事件） | large::info(&LargeFileService,&str,&str) -> Task<ServiceResult<LargeFileInfo>> | 先下沉 | M6 |
| fs_read_file_lines | crates/qraft-tauri/src/commands/fs_large_file.rs:89 | fileOps.ts:359 | {path,offset,count…} | LinesWindow | 壳编排（锚点窗口+4MB） | large::lines(..) -> Task<ServiceResult<LinesWindow>> | 先下沉 | M6 |
| fs_large_file_search | crates/qraft-tauri/src/commands/fs_large_file.rs:136 | fileOps.ts:316 | {path,needle,caseSensitive?,maxHits?,scanId} | LargeFileSearchResult | 壳编排（流式扫描+进度） | large::search(..) -> Task<ServiceResult<LargeFileSearchResult>> | 先下沉 | M6 |
| fs_cancel_large_file_scan | crates/qraft-tauri/src/commands/fs_large_file.rs:189 | fileOps.ts:300 | {scanId} | bool | 壳编排（取消表） | large::cancel(&LargeFileService,&str) -> ServiceResult<bool> | 先下沉 | M6 |
| fs_watch_open_files | crates/qraft-tauri/src/commands/fs_watch.rs:30 | fileOps.ts:184 | {paths:Vec<String>} | () | 壳平台（`notify` 事件） | fs_watch::replace(&FsWatchService,&[PathBuf]) -> ServiceResult<()> | 壳内重写 | M6 |
| md_save_image_asset | crates/qraft-tauri/src/commands/md_assets.rs:80 | markdown-editor/markdown-image-assets.ts:63 | {base64,ext} | String | 壳编排（assets 落盘） | md::save_image(&MdService,&str,&str) -> ServiceResult<String> | 先下沉 | M6 |
| md_read_image_asset | crates/qraft-tauri/src/commands/md_assets.rs:115 | markdown-image-assets.ts:99,128 | {name} | String | 纯转发（assets 读取） | md::read_image(&MdService,&str) -> ServiceResult<String> | 先下沉 | M6 |

#### 3.4 媒体 / 网络 / 系统 / 窗口（14 条）

| 命令 | Rust 入口 file:line | 前端调用点 file:line | 参数 DTO | 返回 DTO | 业务逻辑位置 | GPUI service 方法 | 复用方式 | 里程碑 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| png_compress | crates/qraft-tauri/src/commands/image.rs:22 | apps/desktop-tauri/src/tools/PngCompressor.tsx:128,168 | {base64,params:PngCompressParams} | PngCompressResult | 纯转发（`media/png.rs`） | media::png_compress(&str,&PngCompressParams) -> ServiceResult<PngCompressResult> | 直接 | M7 |
| gif_encode | crates/qraft-tauri/src/commands/image.rs:41 | apps/desktop-tauri/src/tools/VideoToGif.tsx:157 | GifEncodeInput{width,height,frames,params} | GifEncodeResult | 纯转发（`media/gif.rs`） | media::gif_encode(&GifEncodeInput) -> ServiceResult<GifEncodeResult> | 直接 | M7 |
| ip_lookup | crates/qraft-tauri/src/commands/ip_lookup.rs:21 | apps/desktop-tauri/src/tools/ip-geo.ts:41 | {ip?} | IpLookupData | 纯转发（`net/ip_lookup.rs`） | net::lookup(Option<&str>) -> Task<ServiceResult<IpLookupData>> | 直接 | M3 |
| clipboard_read_text | crates/qraft-tauri/src/commands/clipboard.rs:53 | apps/desktop-tauri/src/lib/clipboard.ts:23；hooks/useClipboard.ts:19 | — | String | 壳平台（插件） | clipboard::read_text(cx) -> ServiceResult<Option<String>> | 壳内重写 | M8 |
| clipboard_write_text | crates/qraft-tauri/src/commands/clipboard.rs:65 | apps/desktop-tauri/src/lib/clipboard.ts:37；hooks/useClipboard.ts:24 | {text} | () | 壳平台 | clipboard::write_text(&str,cx) -> ServiceResult<()> | 壳内重写 | M8 |
| app_open_external | crates/qraft-tauri/src/commands/app.rs:141 | apps/desktop-tauri/src/lib/open-external.ts:22 | {url} | () | 壳平台（https/mailto 白名单+系统打开） | app::open_external(&str) -> ServiceResult<()> | 壳内重写 | M8 |
| app_version | crates/qraft-tauri/src/commands/app.rs:154 | 无生产调用 | — | String | 纯转发（编译期版本） | app::version() -> &'static str | 直接 | M8 |
| app_quit | crates/qraft-tauri/src/commands/app.rs:164 | code-editor-workspace/useWorkspacePersistence.ts:64 | — | () | 壳平台（生命周期） | shell::quit(cx) | 壳内重写 | M8 |
| app_pull_open_files | crates/qraft-tauri/src/commands/app.rs:183 | fileOps.ts:444 | — | Vec<PendingOpenItem> | 壳平台（打开队列兜底） | shell::open_queue::drain(..) -> Vec<PendingOpenItem> | 壳内重写 | M8 |
| app_check_update | crates/qraft-tauri/src/commands/app.rs:205 | useUpdateCheck.ts:76（裸 invoke） | — | CheckUpdateResponse（裸） | 壳平台（updater 插件） | update::check(..) -> Task<ServiceResult<CheckUpdateResponse>> | 壳内重写 | M8 |
| app_install_update | crates/qraft-tauri/src/commands/app.rs:277 | useUpdateCheck.ts:107（裸 invoke） | {installMode?} | Result<()>（裸） | 壳平台（5 种 InstallMode） | update::install(..) -> Task<ServiceResult<()>> | 壳内重写 | M8 |
| app_open_release_page | crates/qraft-tauri/src/commands/app.rs:353 | useUpdateCheck.ts:100,114,124（裸 invoke） | — | () | 壳平台（固定 `RELEASES_PAGE`） | app::open_release_page() -> ServiceResult<()> | 壳内重写 | M8 |
| list_system_fonts | crates/qraft-tauri/src/commands/font.rs:37 | apps/desktop-tauri/src/lib/fonts.ts:28（裸 invoke） | — | Vec<FontInfo>（裸） | 壳平台（平台字体枚举） | font::list() -> ServiceResult<Vec<FontInfo>> | 壳内重写 | M8 |
| window_close_ready | crates/qraft-tauri/src/commands/app.rs:56 | fileOps.ts:127 | — | () | 壳平台（`WindowCloseGuard.webview_ready`） | shell::close_guard::ready(cx) | 壳内重写 | M8 |

### 4. 工具执行链路

#### 4.1 五条 tool_* 命令的现状

| 环节 | 实现 | 证据 |
| --- | --- | --- |
| 校验 | 仅 `file_path` 授权（`ensure_file_path_authorized`，错误 `ERR_PERMISSION_DENIED`）；`text/params` 由工具自身校验（`ToolError::InvalidInput`） | `commands/tool.rs:67-82` |
| 授权时机 | 同步路径先校验再执行；流式路径**在 `tokio::spawn` 之前**校验，拒绝时不注册任务、不产生后台事件 | `commands/tool.rs:162-180` |
| 超时 | 只在 core：`metadata.timeout_secs`（`None` 用 `default_timeout=5s`），`tokio::time::timeout` 包住工具 future | `core/executor.rs` |
| panic 隔离 | `FutureExt::catch_unwind(AssertUnwindSafe(..))`，载荷 `&str`/`String` 归一成 `"unknown panic"`，转 `ToolError::Internal("tool panicked: …")`；依赖 release `panic="unwind"` | `core/executor.rs`；AGENTS「release profile」 |
| 取消令牌 | 同步路径每次新建 token 但外部不可达（形同不可取消）；流式经 `StreamingTaskRegistry`（`Mutex<HashMap<String,CancellationToken>>`） | `commands/tool.rs:114-145`；`shell/state.rs:25-96` |
| 历史落盘 | 成功才写：`HISTORY_PREVIEW_CHARS=200` 截断输入/输出预览，失败被忽略；流式在 emit `tool_completed` **之后**写 | `commands/tool.rs:26-46,235-249` |
| chunk 事件 | `StreamEvent::{Progress,Chunk,Done,Error}` 逐事件转 JSON emit，无合帧；流内部 `Err` 与工具 `Error` 都映射 `tool_failed` | `commands/tool.rs:205-275` |

#### 4.2 ToolContext 如何构造

```rust
let cancel_token = CancellationToken::new();
ToolContext { cancel_token, config: serde_json::Value::Null, history_sink: state.history_sink() }
```

- `config` 传 `Null`：工具**拿不到** `config.json`（F4）。GPUI 若要支持「工具读用户偏好」，属于新增能力，需改 core 契约，不在本次迁移范围。
- `history_sink` 是 `Arc<dyn HistorySink>`：`HistorySinkImpl` 先 `store.add` 成功再 `emit history_added`（`shell/state.rs:91-116`）。GPUI 实现同名 trait，落到 `store/history.rs` 并发 `AppEvent::HistoryAdded`。
- 纯函数约束：`execute` 内禁止调 Tauri API，外部能力一律经 context 注入（AGENTS「工具引擎纯函数约束」）；新壳必须保持同一约束，否则 10 个工具的 cargo test 语义被破坏。

#### 4.3 10 个后端工具（`qraft-core/src/tools/mod.rs:1-11`）

| toolId | 文件 | 行数 | 超时 | 流式 | 复用性 |
| --- | --- | --- | --- | --- | --- |
| base64_codec | base64_codec.rs | 919 | 5s | 否 | 直接复用（纯字符串编解码） |
| color_converter | color_converter.rs | 1006 | 5s | 否 | 直接复用（OKLCH/HSL/CMYK 转换） |
| folder_analyzer | folder_analyzer/mod.rs（+classify/inspect/scanner/search/text_metrics） | 2072 | 120s | **是**（`register_stream_tool!` :341） | 直接复用；scan/search 在 blocking 线程、每 ~300ms 推进度（mod.rs:222-341） |
| hash_calculator | hash_calculator.rs | — | 60s | **是**（`register_stream_tool!` :141） | 直接复用（流式算大文件哈希） |
| json_formatter | json_formatter.rs | — | 10s | 否 | 直接复用（serde_json + 行号定位） |
| jwt_parser | jwt_parser.rs | — | 5s | 否 | 直接复用（base64url+claims 解析） |
| regex_tester | regex_tester.rs | — | 10s | 否 | 直接复用（与 `regex_lab` 共享内部？未引用；独立实现） |
| timestamp_converter | timestamp_converter.rs | — | 5s | 否 | 直接复用（chrono 时区转换） |
| toml_formatter | toml_formatter.rs | — | 10s | 否 | 直接复用（toml_edit 往返） |
| uuid_generator | uuid_generator.rs | — | 5s | 否 | 直接复用（v4/v7） |

注：仅 `folder_analyzer` 与 `hash_calculator` 用 `register_stream_tool!`；流式工具必须同时置 `ToolMetadata.streaming_supported=true`，否则 `tool_execute_stream` 找不到流入口（`core/executor.rs` 用 `inventory::iter::<StreamingEntry>()` 查 id）。

#### 4.4 36 个纯前端 TS 工具的迁移清单

46 个目录条目 − 10 个 `backendId` = **36**；其中 `png_compressor`/`video_to_gif`/`ip_parser` 虽无 `backendId` 但直连 IPC（`invokeCommand`），下面标「直连」。难度列按 spec 里程碑口径：M3 简单 / M4 中等 / M5 复杂 / M6 编辑器 / M7 重资产。

| # | toolId | TS 逻辑文件 | 依赖库 / Web API | Rust 方案 | 难度 |
| --- | --- | --- | --- | --- | --- |
| 1 | certificate_decoder | CertificateDecoder.tsx + 内联解析 | `@peculiar/x509`、`@peculiar/asn1-*`、reflect-metadata | `x509-parser` + `rasn`；解析结果结构沿用现有 `CertificateInfo` | M4 |
| 2 | public_key_decoder | public-key-utils.ts（AsnParser） | `@peculiar/asn1-pkcs8/rsa/ecc` | 同上，`rasn` 解 SubjectPublicKeyInfo | M4 |
| 3 | gzip_codec | gzip-utils.ts | `CompressionStream`/`DecompressionStream`（无三方库） | `flate2`（gzip 头 + CRC 校验） | M3 |
| 4 | html_codec | html-codec-utils.ts | 无（自研实体表） | 自研实体表/`html-escape`，保留 mode 分支 | M3 |
| 5 | basic_auth_generator | basic-auth-utils.ts | 无（btoa/atob + UTF-8） | `base64` + 手写 UTF-8 处理 | M3 |
| 6 | xml_xsd_tester | xml-xsd-utils.ts | DOMParser + `xsd` 校验逻辑 | `quick-xml` + schema 校验（选 `xsd-parser` 或自研子集） | M5 |
| 7 | json_minifier（TextProcessor） | apps/desktop-tauri/src/tools/TextProcessor.tsx 1364 + `lib/naming-convention` | 纯 TS（JSON 压缩/字符处理） | `serde_json` + 自研文本管道；M5 复杂工具 | M5 |
| 8 | sql_formatter | SqlFormatter.tsx | `sql-formatter` | `sqlformat` crate（方言覆盖需对照） | M4 |
| 9 | xml_formatter | xml-format-utils.ts | 自研 tokenizer | `quick-xml` 事件流 + 自研缩进 | M4 |
| 10 | yaml_formatter | YamlFormatter.tsx | `yaml`（Document 往返） | `serde_yaml`/`saphyr` Document 级往返，保注释需 saphyr | M4 |
| 11 | lorem_ipsum | LoremIpsum.tsx | 自研词库 | `lipsum` crate 或直接搬词库常量 | M3 |
| 12 | password_generator | PasswordGenerator.tsx | `crypto.getRandomValues` | `rand` + `rand::distributions`（拒绝采样避免偏置） | M3 |
| 13 | qrcode_tool | QrcodeTool.tsx | `qrcode`、`jsqr`、canvas | `qrcode` crate 生成 + `rqrr` 解码；渲染到 `image::RgbaImage` | M4 |
| 14 | ulid_generator | ulid-utils.ts | `crypto.getRandomValues` | `ulid` crate（Crockford base32 + 单调） | M3 |
| 15 | nanoid_generator | nanoid-utils.ts | 同 | `nanoid` crate（自定义字母表/长度） | M3 |
| 16 | hmac_generator | hmac-utils.ts | WebCrypto `sign/verify` | `hmac`+`sha2`+`sha1`/`md5`（算法集合按现有 UI 对齐） | M3 |
| 17 | otp_generator | otp-utils.ts + base32Decode | WebCrypto HMAC + 自研 base32 | `totp-rs` 或自研 HOTP（base32 用 `data-encoding`） | M4 |
| 18 | aes_crypto | aes-utils.ts | WebCrypto AES-GCM + PBKDF2 | `aes-gcm` + `pbkdf2`+`sha2`；盐/IV 布局必须与现状一致 | M4 |
| 19 | color_blindness_simulator | ColorBlindnessSimulator.tsx | canvas ImageData 矩阵变换 | `image` crate + 同 4 套矩阵 | M4 |
| 20 | image_converter | ImageConverter.tsx + image-batch.ts | canvas `toBlob`（png/jpeg/webp） | `image` crate 编码（webp 需 `image-webp`） | M7 |
| 21 | png_compressor | PngCompressor.tsx + image-batch.ts【直连】 | 浏览器解码 + `png_compress` IPC | 已有 Rust `media/png.rs`（oxipng+量化），只补解码/批处理 | M7 |
| 22 | image_metadata | image-metadata-utils.ts | canvas + 自研 EXIF 解析 | `imagesize`/`kamadak-exif` + `image` | M4 |
| 23 | video_to_gif | VideoToGif.tsx【直连】 | WebCodecs 抽帧 + `gif_encode` IPC | 抽帧保留前端/或 `ffmpeg` 外部依赖；编码复用 `media/gif.rs` | M7 |
| 24 | text_compare | TextCompare.tsx 616 + text-diff worker | Monaco diff + 自研 diff | 自研 `similar` 行/词 diff + GPUI 自绘 diff 视图 | M4 |
| 25 | list_comparer | ListComparer.tsx | 自研集合运算 | `HashSet`/排序自研，保留交并差三模式 | M3 |
| 26 | duplicate_detector | DuplicateDetector.tsx + `@tanstack/react-virtual` | 自研去重 + 虚拟列表 | 自研哈希去重 + `virtual_list` | M4 |
| 27 | cron_parser | CronParser.tsx | `cron-parser`、`cronstrue/i18n` | `cron` crate + `cron-descriptor`（中英描述） | M4 |
| 28 | ipv4_subnet_calculator | ipv4-subnet-utils.ts + ip-parser.ts | 自研位运算 | `ipnet`/`std::net`，保留 class/scope 文案 | M3 |
| 29 | json_csv_converter | json-csv-utils.ts | 自研 CSV 序列化 | `csv` + `serde_json`，保留分隔符/扁平化选项 | M4 |
| 30 | ip_parser | ip-parser.ts + ip-geo.ts【直连 ip_lookup】 | 自研 IP 解析 + `ip_lookup` IPC | `ipnet`+自研 scope 判定；geo 复用 `net/ip_lookup.rs` | M3 |
| 31 | number_base_converter | NumberBaseConverter.tsx | 自研大数进制（BigInt） | `num-bigint` 或自研任意精度 | M3 |
| 32 | json_array_table | JsonArrayTable.tsx | 自研 JSON→表格 + 虚拟列表 | `serde_json` + `table`/`virtual_list` | M4 |
| 33 | text_editor | code-editor-workspace/（9694 行，fileOps.ts 等） | Monaco + 10 个 IPC | GPUI 原生编辑器（Rope/tree-sitter）+ `services/fs*`；M6 专项 | M6 |
| 34 | markdown_editor | markdown-editor/（2501 行） | Monaco + 预览渲染 + `md_*` IPC | GPUI `text_editor` + 自研 Markdown 渲染（M6/M7） | M6 |
| 35 | pdf_editor | pdf/（2539 行） | pdf.js + 4 条 `fs_*pdf*` IPC | Rust 解析（`pdfium`/`lopdf`）+ GPUI 画布；M7 降级项 | M7 |
| 36 | office_editor | office/（1322 行） | docx/xlsx 预览库 + `fs_read_office` | `docx-rs`/`calamine` → GPUI 只读/编辑视图；M7 降级项 | M7 |

### 5. 配置 / 历史持久化

#### 5.1 config.json

- 位置：`app_config_dir()/config.json`（`lib.rs:159-167`）。Windows 上 `app_config_dir == app_data_dir == %APPDATA%\<identifier>`，identifier 生产 `cn.wait.qraft`、dev `cn.wait.qraft.dev`（`scripts/tauri.mjs`）；macOS/Linux 两者不同目录。`store/mod.rs:21` 的 `ProjectDirs("cn","wait","Qraft")` 是**另一套未使用定义**（F3），迁移禁止按它取路径。
- 结构（`store/config.rs:24-36`）与默认值：顶层键 **snake_case**（`tool_prefs`），`editor` 子树 **camelCase**（`rename_all`，:40/:52/:76），`theme.mode` 枚举 snake_case（`:116`）。混合命名必须在 GPUI 侧原样保留，否则旧文件读不回。

| 键 | 类型 | Rust 缺省（`serde(default)`） | 前端补齐（`types/config.ts:202-219`） | 备注 |
| --- | --- | --- | --- | --- |
| version | u32 | 0 | 1 | 目前不做迁移判定，仅占位 |
| general.language | String | `"zh-CN"` | `zh-CN` | 驱动 i18n/Monaco locale（`configStore.ts:97-101`） |
| general.font_size | u32 | 0 | 14 | 前端补齐，Rust 不校验 |
| general.max_history | usize | 0 | 100 | 0 表示「不裁剪」（`store/history.rs` 语义） |
| general.confirm_on_clear | bool | false | true | 前端补齐 |
| theme.mode | `light`/`dark`/`system` | `dark` | `dark` | |
| theme.accent_color | String | `""` | `#3b82f6` | 空串由前端补 |
| shortcuts.* | 25 个 String | 见 `store/config.rs:180-213` | `DEFAULT_SHORTCUTS` | 单个迁移特例：`cycle_naming_case` 旧值 `Shift+Alt+C`→`Ctrl+Shift+U`（`configStore.ts:26-28`） |
| tool_prefs.<id> | Value（任意 JSON） | `{}` | `{}` | 工具会话缓存热键；单值可达数 MB，`set` 走 `segments.len()==2` 快路径不做整份序列化（`store/config.rs:297-303`） |
| editor.namingConvention | `{enabled[],order[]}` | `{}` | 6 种风格 | camelCase |
| editor.display | 8 个开关/数值 | 全 false/0 | 全 true（fontSize 13、tabSize 2） | `insert_spaces` 用 `default_true`（`config.rs:70-71`）；前端键名 `bracketPairColorization` 与 Rust `bracket_pair_colorization` 一致（`types/config.ts:40`） |
| favorites | — | **Rust 无此字段** | `[]` | 真实持久化在 `uiStore` localStorage（F7） |

#### 5.2 history.jsonl

- 位置：`app_data_dir()/history.jsonl`（`lib.rs:159-167`），追加式 JSONL，每行一个 `HistoryEntry`，**字段全 snake_case 无 rename**（`qraft-core/src/core/context.rs:31-37`）：
  `{"tool_id":"base64_codec","input_summary":"…≤200 chars…","output_summary":"…≤200 chars…","timestamp":1730000000000,"duration_ms":3}`
- 读：全量读、逐行 `serde_json::from_str`、**跳过损坏行**、`reverse()` 后 `truncate(limit)`（`history_list` 默认 100）；写：追加一行 + `\n`，`Mutex<()>` 串行化。
- 容量：`trim_factor=2`——`general.max_history>0` 且行数 `> max*2` 时整文件重写保留末 `max` 行，经 `write_bytes_atomic` 原子替换（`store/history.rs:68-93`）；启动 `estimate_line_count` 读全文件（:95），大文件启动成本需注意。
- 前端内存上限 `MAX_IN_MEMORY=200`（`historyStore.ts:6`），后端条目经 `normalizeHistoryEntry`（:27-48）转富结构，`success` 恒 true（失败不落历史）。

#### 5.3 原子写 / 路径 / 并发

| 项 | 实现 | 证据 |
| --- | --- | --- |
| 原子写 | 同目录临时文件 `.{base}.qraft-tmp-{pid}-{seq}` → unix 继承目标权限 → `write_all`+`flush`+`sync_all` → `rename` → 失败清理 | `media/fs_write.rs:26-59` |
| config 写 | `atomicwrites::AtomicFile` + `AllowOverwrite` + `to_string_pretty`，先 `create_dir_all(parent)` | `store/config.rs:249-263` |
| 并发 | config：`RwLock<UserConfig>` 全内存态 + 每次 `set` 落盘；history：`Mutex<()>`；file_history：桶级锁 + 目录 | `config.rs:217`；`history.rs:30`；`store/file_history.rs` |
| 失败回退 | config 解析失败 `unwrap_or_default()`（坏文件=回落默认，不崩溃、不备份） | `store/config.rs:231` |
| 快照 | `app_data_dir/file-history/<hash>/`，`MAX_SNAPSHOTS_PER_FILE=20`，文件名 `{now_ms}.snap`，快照 id 必须纯 ASCII 数字（防穿越），首写不建快照 | `store/file_history.rs:25,157,231-233` |

#### 5.4 GPUI 等价 store 设计

```
apps/desktop-gpui/src/store/
├─ paths.rs        // data_dir()/config_dir()：用 dirs，拼 `<identifier>` 复刻 Tauri 路径
├─ config.rs       // JsonConfigStore（从 crates/qraft-tauri/src/store/config.rs 原样下沉）
├─ history.rs      // JsonlHistoryStore（原样下沉）
├─ file_history.rs // FileHistoryStore（原样下沉）
└─ atomic.rs       // write_bytes_atomic（从 media/fs_write.rs 下沉）
```

- **路径复刻**：`dirs::config_dir().join("cn.wait.qraft")`（dev `cn.wait.qraft.dev`），与 Tauri 完全同址，保证双壳可互操作、回退零迁移。不要用 `directories::ProjectDirs`（会产生 `%APPDATA%\cn\wait\Qraft`，F3）。
- **首次导入**：M1 启动时若目标目录无 `config.json`/`history.jsonl` 且旧目录存在，则复制 `config.json`、`history.jsonl`、`file-history/`，写 `.imported-from-tauri`（含时间与源路径）；已存在任一文件则**不覆盖**，仅提示。复制走同目录临时文件+rename，避免半写。
- **格式兼容**：config 保留 snake_case+camelCase 混合与 `default`/`default_true` 语义；`tool_prefs.<id>` 的整块替换语义（不深合并）必须保持，否则编辑器/Markdown 会话恢复会串数据。
- **回退策略**：读失败→默认值+一条 warn（不阻塞启动）；写失败→保留内存态+`ServiceError` 提示（现状 `persist` 失败如何上报未定义，GPUI 需补）；`version` 仅占位，不做自动迁移，未知键原样保留（serde 默认忽略 → 需 `#[serde(flatten)] extra` 或接受丢键，二选一并登记）。
- 容量：沿用 `max_history`（默认 100、2× 裁剪）、单文件快照 20、`HISTORY_PREVIEW_CHARS=200`；GPUI 内存投影与 `MAX_IN_MEMORY=200` 对齐。

### 6. 文件系统命令

#### 6.1 授权模型（`fs_authorize_dropped_paths` 安全模型）

- `AuthorizedPaths`（`commands/fs.rs:44`）是进程级 `Mutex<HashSet<String>>`，**只允许精确命中或组件级前缀**：`is_path_allowed`（:77）先查精确集合，再对每个 root 做 `path.starts_with(root)`（`starts_with` 按路径组件比较，`/a/bc` 不会命中 `/a/b`）。**不规范化、不解析符号链接、不展开 `..`**——`fs_authorize_dropped_paths` 收到的字符串原样入集合，因此拖放路径就是信任根。
- 写入入口只有三个：对话框确认（`fs_open_dialog`/`fs_open_folder_dialog`/`fs_pick_file_path`/保存对话框 内部 `authorize()`）、拖放（`fs_authorize_dropped_paths` → `authorize()`，:998-1019）、`read_openable_text_file` 打开成功后 `authorize`（`shell/file_open.rs:459-461`）。**没有「整盘授权」或持久化授权**：重启即清空。
- 调用限制：所有 `fs_*` 读写命令都经 `validate_path`（:104-111，未授权→`AppError::Permission("path not authorized, must be selected via dialog: …")`）；`tool_execute`/`tool_execute_stream` 对 `file_path` 另走 `ensure_file_path_authorized`（`commands/tool.rs:67-82`），错误文案「…or drop」。
- GPUI 等价：结构化 `PathRoot { exact: Vec<PathBuf>, roots: Vec<PathBuf> }` + 同一套 `starts_with` 语义；**不要**顺手加 `canonicalize`（语义会变，且 Tauri 侧未做）。拖放授权同样必须按「用户显式动作」触发，禁止 UI 任意路径直接 `authorize`。

#### 6.2 fs_* 行为矩阵（按能力分组）

| 能力 | 命令 | 关键限制 / 语义 |
| --- | --- | --- |
| 读文本 | fs_read_file、fs_read_text_file_encoded | 后者：授权 + 编码探测（BOM/GB18030/Big5/Shift-JIS）+ 二进制启发式（前 512B 判 NUL，`:197-210`）+ `EDITOR_FILE_MAX_BYTES=20MB`（:246）→ `ERR_FILE_TOO_LARGE`/`ERR_FILE_UNSUPPORTED`；`force=true` 跳过二进制启发式按兜底编码有损解码；返回 `EncodedTextContent{content,encoding,mtimeMs}`（:381） |
| 写文本 | fs_write_file、fs_write_file_encoded | 后者：授权 + `expected_mtime` 冲突检测（不一致→`ERR_FILE_MODIFIED`，detail `{mtimeMs}`）+ 覆盖前快照 + 原子写；前者无冲突检测、覆盖前快照 |
| 编码 | Encode/decode 在 `media/text_encoding.rs`；mime→ext 在 fs.rs:530 | 编码 id 与前端状态栏共用；保存时显式编码 → 字节 |
| 目录/条目 | fs_read_dir、fs_create_entry、fs_rename_entry、fs_delete_entry、fs_file_mtime | 全部先 `validate_path`；返回路径字符串便于 UI 更新 |
| 对话框 | fs_open_dialog（文本，返回 `OpenFileOutcome{file?,failed?}`，取消→`cancelled()`）、fs_open_folder_dialog、fs_pick_file_path、fs_save_bytes、fs_save_text_file_encoded、fs_open_pdf_dialog、fs_open_office_dialog | 选中路径自动授权；用户在对话框取消一律**不是错误**（`Ok(None)`/`cancelled()`）；二进制/过大→`failed{reason:"binary"`/`"too-large"`,size}`（:695-730） |
| 大文件 | fs_large_file_info / fs_read_file_lines / fs_large_file_search / fs_cancel_large_file_scan | 行索引扫描（分块 1MB、校准点 2MB/点，64~4096 点）；窗口 `WINDOW_MAX_BYTES=4MB`；搜索 `max_hits` 默认 100、钳制 1..1000、默认大小写不敏感；进度每 64MB；取消检查每 1MB（`media/large_file.rs:35-53`） |
| PDF | fs_read_pdf / fs_read_pdf_info / fs_read_pdf_chunk / fs_save_bytes_to_path / fs_open_pdf_dialog | `PDF_FILE_MAX_BYTES=100MB`（:1211）；分块 `PDF_CHUNK_MAX_BYTES=2MB` 且长度钳制（:1337）；`PdfChunkContent{,last}` |
| Office | fs_read_office / fs_open_office_dialog | 与 PDF 同上限（:1414）；`OFFICE_FILE_EXTS` 白名单（:1422）；`is_office_file_path`（:1428） |
| watch | fs_watch_open_files | 全量替换订阅集合；每条先 `is_path_allowed`；`FsWatchHub`（`notify`）→`fs:external-change{path}`（`lib.rs:190`） |
| reveal | fs_reveal_in_explorer | 委托 `shell/fs_reveal.rs`；空路径/不存在→`ERR_FILE_IO` |
| assets | md_save_image_asset / md_read_image_asset | 名称白名单 `is_valid_asset_name`（:49，防穿越），落 `app_data_dir/markdown-assets` |

#### 6.3 GPUI 映射

| Tauri 能力 | GPUI 方案 | 备注 |
| --- | --- | --- |
| 打开/保存对话框（7 条） | `rfd` 异步 API（`AsyncFileDialog`/`AsyncMessageDialog`），`cx.spawn` 里 await | 过滤表、默认文件名、`set_file_name` 语义照搬；取消→`None`。Windows 上 rfd 需要 STA/COM 初始化（待验证） |
| 文件监听 | `notify`（推荐 `notify-debouncer-full`）在独立线程 → `async_channel` → `AppEvent::FsExternalChange` | 语义「全量替换订阅集合 + 每路径前缀授权」照搬；不防抖的话编辑器会被自身保存触发 |
| 大文件流式读取 | 自研：`media/large_file.rs` 逻辑原样下沉 + 独立线程 + `CancellationToken`，进度经事件通道 | 不要在 UI 线程做行索引；4MB 窗口 + 锚点式偏移保留 |
| 文本编码 | 原样下沉 `text_encoding.rs` | 与前端状态栏编码 id 兼容（`utf-8`/`gb18030`/…） |
| 原子写/快照 | 原样下沉 `media/fs_write.rs` + `store/file_history.rs` | |
| PDF/Office 读取 | 下沉解析层，输出 DTO 不变 | M7 降级项另见 01c/01d 对应工具条目与 spec M7 定义 |
| reveal | Windows `explorer /select,`、macOS `open -R`、Linux `xdg-open` 目录（复用 `shell/fs_reveal.rs` 的平台分支） | 现实现已存在，只需去 Tauri 化 |

### 7. 事件与状态

17 个事件名、19 处 `emit`（`tool_failed` 3 处、`config_changed` 2 处）。全部改为 `Entity<EventBus>` 的 `AppEvent`；`window.emit_to` 的定向投递（`app:popout-close-requested`）改为按 `WindowId` 定向派发。

| 事件 | payload | 发射点 | 前端消费点 | GPUI 方案 |
| --- | --- | --- | --- | --- |
| tool_progress | {taskId,percent,message,processed,total} | commands/tool.rs:221 | HashCalculator.tsx:166-188；analyzerApi.ts:96-114 | `AppEvent::ToolProgress`，接收侧合帧（≤1 次/帧） |
| tool_chunk | {taskId,text} | commands/tool.rs:228 | 同上 | `AppEvent::ToolChunk`，累积到 String，帧末刷新 |
| tool_completed | {taskId,output} | commands/tool.rs:235 | 同上 | `AppEvent::ToolCompleted` |
| tool_failed | {taskId,error} | commands/tool.rs:252,260,271 | 同上 | `AppEvent::ToolFailed{ServiceError}` |
| config_changed | {key,newValue}（reset 时 null） | commands/config.rs:66,108 | apps/desktop-tauri/src/App.tsx:260-277 | `AppEvent::ConfigChanged`，主窗+全部 popout 订阅 |
| history_added | HistoryEntry（snake_case） | shell/state.rs:111 | apps/desktop-tauri/src/App.tsx:260-277 | `AppEvent::HistoryAdded` |
| history_cleared | {toolId:Option} | commands/history.rs:56 | **无监听（F6）** | 不迁，或仅内部使用 |
| fs:external-change | {path} | lib.rs:190 | useExternalChangeHint.ts:111 | `AppEvent::FsExternalChange` |
| app:large-file-progress | {path,scanned,total} | fs_large_file.rs:66 | useLargeFileScan.ts:70 | `AppEvent::LargeFileProgress` |
| app:large-file-search-progress | {path,scanned,total} | fs_large_file.rs:168 | LargeFileViewer.tsx:396-397 | 同上，独立 variant 或加 tag |
| app:open-file | {path,content,encoding,mtimeMs,dropPosition?} | shell/file_open.rs:483 | apps/desktop-tauri/src/App.tsx:292 | `AppEvent::OpenFile`，由 `shell/open_queue` 兜底重放 |
| app:open-file-unsupported | {kind,path,…} | shell/file_open.rs:250 | apps/desktop-tauri/src/App.tsx:320 | `AppEvent::OpenFileUnsupported` |
| app:close-requested | () | lib.rs:266 | useWorkspacePersistence.ts:53 | 壳内直接调用 `shell::close_guard`，无需事件 |
| app:popout-close-requested | ()（`emit_to` 定向） | lib.rs:254 | PopoutApp.tsx:71-99 | 按窗口定向派发 + 壳内 close 流程 |
| app:popout-closed | label | lib.rs:400 | apps/desktop-tauri/src/App.tsx:356 | 壳内窗口登记表更新 |
| update-download-progress | percent | app.rs:328 | useUpdateCheck.ts:64 | `AppEvent::UpdaterProgress` |
| update-download-finished | () | app.rs:332 | useUpdateCheck.ts:65 | `AppEvent::UpdaterFinished` |

### 8. 建议的 GPUI service 层

#### 8.1 模块文件树

> 路径按 spec 的 `apps/desktop-gpui`；兄弟册（01a/01c/01d/01e/02a）写作 `apps/desktop-gpui/src/...`，最终位置以 lead 统一为准。

```
apps/desktop-gpui/src/
├─ services/
│  ├─ mod.rs          // ServiceError、ServiceResult、ServiceCx(线程/事件句柄)
│  ├─ tool.rs         // ToolService: list/metadata/execute/start_stream/cancel + StreamHandle
│  ├─ config.rs       // ConfigService（薄，直接包 store）
│  ├─ history.rs      // HistoryService
│  ├─ fs.rs           // FsService: 授权集合 + read/write/dir/create/rename/delete/mtime/history
│  ├─ fs_codec.rs     // 编码探测、20MB 上限、二进制判定、mime→ext
│  ├─ fs_dialog.rs    // rfd 封装（7 条对话框命令的统一入口）
│  ├─ fs_large.rs     // LargeFileService: info/lines/search/cancel + ScanRegistry
│  ├─ fs_watch.rs     // FsWatchService（notify）
│  ├─ fs_pdf.rs / fs_office.rs
│  ├─ media.rs        // png_compress / gif_encode
│  ├─ net.rs          // ip_lookup（沿用域名白名单）
│  ├─ regex_lab.rs
│  ├─ clipboard.rs / font.rs / app.rs
│  └─ md_assets.rs
├─ store/             // paths.rs / config.rs / history.rs / file_history.rs / atomic.rs
├─ shell/             // close_guard.rs / open_queue.rs / updater.rs / events.rs / reveal.rs
└─ views/…
```

新 crate `qraft-runtime`（tauri-free，双壳共用）收纳：`store/{config,history,file_history,paths,atomic}`、`media/{large_file,png,gif,text_encoding,fs_write}`、`net/ip_lookup`、`regex_lab`、`fs/{codec,domain}`。`qraft-gpui` 依赖 `qraft-core` + `qraft-runtime`；旧 Tauri 壳保留，仅把对应模块改成 re-export（回退用）。

#### 8.2 关键签名草案

```rust
// services/tool.rs
pub struct ToolService { executor: &'static ToolExecutor, history: Arc<HistoryService>, tasks: StreamingTaskRegistry }
impl ToolService {
    pub fn list(&self) -> Vec<ToolMetadata>;
    pub fn metadata(&self, id: &str) -> ServiceResult<ToolMetadata>;
    pub fn execute(&self, tool_id: &str, input: ToolInput, cancel: CancellationToken)
        -> impl Future<Output = ServiceResult<ToolOutput>>;
    /// 同步校验授权后返回句柄；事件由调用方从 rx 消费（不依赖全局 emit）
    pub fn start_stream(&self, tool_id: String, file_path: String, text: Option<String>,
        params: Option<serde_json::Map<String, Value>>) -> ServiceResult<StreamHandle>;
    pub fn cancel(&self, task_id: &str) -> ServiceResult<()>;
}
pub struct StreamHandle { pub task_id: String, pub events: async_channel::Receiver<StreamEvent> }

// services/fs.rs
pub struct FsService { auth: RwLock<AuthorizedPaths> }
impl FsService {
    pub fn authorize_dropped(&self, paths: &[String]) -> ServiceResult<Vec<DroppedKind>>;
    pub fn read_text(&self, path: &str, encoding: Option<&str>, force: bool) -> ServiceResult<EncodedTextContent>;
    pub fn write_text(&self, path: &str, content: &str, encoding: &str, expected_mtime: Option<u64>) -> ServiceResult<()>;
    pub fn read_dir(&self, path: &str) -> ServiceResult<Vec<DirEntryInfo>>;
    pub fn mtime(&self, path: &str) -> ServiceResult<u64>;
}

// services/config.rs
impl ConfigService {
    pub fn get(&self, key: &str) -> ServiceResult<Option<Value>>;
    pub fn set(&self, key: &str, value: Value) -> ServiceResult<()>;   // 内发 ConfigChanged
    pub fn get_all(&self) -> ServiceResult<UserConfig>;
    pub fn reset(&self, key: &str) -> ServiceResult<()>;
}

// shell/events.rs
pub struct EventBus { tx: async_channel::Sender<AppEvent> }
impl EventBus { pub fn dispatch(&self, ev: AppEvent); }
// 视图侧（gpui 0.11 具体 API 待验证）：
// cx.subscribe(&event_bus, |this, _bus, ev, cx| this.on_app_event(ev.clone(), cx));
```

#### 8.3 线程模型

| 层 | 模型 |
| --- | --- |
| UI | GPUI 单线程（`Context<View>`）；所有 `Entity` 更新必须回 UI 线程（`this.update(cx, ..)`，待验证） |
| 服务 | `ToolService`/`FsService` 为 `Arc` 共享、内部 `parking_lot::RwLock`；无 Tauri `State`/`AppHandle` 参数，可单测 |
| 阻塞 IO | 大文件索引/搜索、PDF/Office 解析、PNG/GIF、URL 下载走 `cx.background_executor()`（或 `std::thread`+通道）；**禁止在 UI 线程做 >1ms 的文件操作** |
| 流式 | core 返回 `BoxStream<'static, Result<StreamEvent,ToolError>>` → 泵到 `async_channel`（容量 64，满则丢 Progress 保留 Chunk/Done）→ UI `cx.spawn` 消费 |
| 取消 | 沿用 `CancellationToken`；`fs_cancel_large_file_scan`/`tool_cancel` 与现状同语义；窗口关闭时统一 `cancel_all()` |
| 对话框 | `rfd::AsyncFileDialog` 在独立线程 + 回调；不在 UI 线程 `blocking_*`（Tauri 现状是 `blocking_pick_file`，GPUI 不能照搬） |

#### 8.4 视图侧调用面（gpui 0.11，具体签名待验证）

service 层刻意不依赖 gpui 类型（`&self` + `Result`，可单测）；视图中按 GPUI 惯例接：

- 发起异步：`cx.spawn(async move |this, cx| { let r = svc.execute(..).await; this.update(cx, |this, cx| this.on_result(r, cx)).ok(); })` —— `AsyncApp`/`WeakEntity::update` 的确切形态待验证。
- 更新实体：`&mut Context<Self>` 上调用 `cx.notify()` 触发重绘；跨实体用 `cx.emit(...)` + `cx.subscribe(...)`（`EventEmitter` 在 0.11 的 trait 名与范待验证）。
- 阻塞任务：`cx.background_executor().spawn(async { ... }).await`；CPU 密集（PDF/PNG/大文件）用 `spawn_blocking` 等价物或独占线程，返回 `Task<T>`。

### 9. 风险

| 风险 | 证据 | 影响 | 缓解 | 里程碑 |
| --- | --- | --- | --- | --- |
| 阻塞 UI | `fs_large_file_*` 用 `spawn_blocking`，PNG 64MB / PDF 100MB 解析 | GPUI 单线程直接卡死 | 全部重 IO 进后台 executor；给 service 层加「禁止 UI 线程调用」`debug_assert` | M6/M7 |
| tokio 依赖桥 | core executor 用 `tokio::select!`/`CancellationToken`；GPUI 用 smol | 双运行时并存、取消语义分裂 | `qraft-runtime` 只暴露 `futures` 接口；tokio 收在 core 内部，或换 `futures::select` + 自研 token（待验证） | M0/M1 |
| 错误文案 i18n | 现状直接把 Rust 英文 `to_string()` 上屏（`configStore.ts:110`、`formatError`） | GPUI 无双语即退化 | `ServiceError` 只带 code+参数，文案走自研 i18n 表；`ERR_*` 全覆盖测试 | M0/M1 |
| 平台差异 | `fs_reveal` 三平台分支、`InstallMode` 5 种、字体枚举、`blocking_*` 对话框 | 单平台开发漏测 | 平台能力集中 `shell/` + `cfg` 单点；CI 三平台构建 | M8 |
| 数据契约破坏 | 混合命名 config、JSONL 行格式、`tool_prefs` 整块替换、快照 id 数字校验 | 用户配置/历史/收藏丢失 | 首次导入 + 兼容读取 + 契约快照测试（用真实旧文件 fixture） | M1 |
| 授权语义漂移 | `starts_with` 组件级前缀、无 canonicalize、无持久化 | 加 `canonicalize` 会让「拖放后子路径可读」变成不可读 | 逐条对齐 `is_path_allowed` 测试用例，禁止顺手优化 | M6 |
| 事件风暴 | chunk/progress 无节流（F5） | 大文件哈希几万 chunk → UI 掉帧 | 接收侧合帧 + 通道丢弃策略；事件不跨线程同步 | M1/M6 |
| 双壳回退 | `apps/desktop-tauri/src-tauri` 原样保留，但 `store/media` 下沉后旧壳需 re-export | 迁移半途旧壳编译失败 | 下沉先做「纯搬移 + re-export」，旧壳测试保持绿 | M0 |
| 单实例/文件关联 | `tauri_plugin_single_instance` + `open_files_from_args`（lib.rs:228-235）+ `PendingOpenFiles` 队列 | GPUI 需自研单实例与二次启动传参 | M8 独立设计（Windows 命名互斥体 + WM_COPYDATA；Linux socket；macOS open 事件） | M8 |


## 第二部分 系统集成与平台能力（单实例 / 文件关联与拖放 / 窗口状态 / 更新器 / 剪贴板对话框 Shell 字体 / 数据路径 / Windows 打包 / system service / 降级 / CI / 双壳共存）


> 适用：M8「系统集成与发布」的实施与验收。本文只写**命令 / 事件 / 路径 / API 级**映射与坑，不重复 `00-master-plan.md` §4.7 的能力取舍与 §7 的双壳策略。
>
> 证据约定：`file:line` 均为本仓库 `<repo>/<path>` 或本机 `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/<crate>-<ver>/...` 实际读取所得；GPUI 相关行号以 **gpui-pre 0.3.14** 为准（`gpui-kit 0.11.0` 的 `Cargo.toml` 把 `gpui-pre` 钉在 `=0.3.14`，见 §8.1），`.spec.md` 已核实清单之外的 API 若未读到源码一律标「待核实」。

### 0. 系统能力总览

Qraft 实测**存在**的系统能力共 13 类（不含托盘 / 全局热键 / 开机自启 / 系统通知 / 深链——这五项在 `Cargo.toml` 与 `crates/qraft-tauri/src/lib.rs` 中均无插件与调用，见 §9 `SYS-041`）。

| # | 能力 | Tauri 实现（plugin + file:line） | GPUI 目标（crate / 模块） | 里程碑 | 状态 | 详见 |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | 单实例 | `tauri-plugin-single-instance 2`（`Cargo.toml:24`）+ `lib.rs:130-144` | 自研 `services/system/single_instance.rs`（`windows` crate：`CreateMutexW`/`FindWindowW`/`WM_COPYDATA`） | M8 | 待实现 | §1 |
| 2 | 文件关联 | `tauri.conf.json:46-229`（26 组 / 40 扩展名）+ `windows/installer.nsi:719-725` + `windows/installer-hooks.nsh:20-81` | 安装器脚本沿用 NSIS；运行时只消费 argv（`services/system/file_open.rs`） | M8 | 待实现 | §2 |
| 3 | 拖放（外部→应用） | `lib.rs:358-392` + `shell/file_open.rs:401-440` + `commands/fs.rs:998-1037` | `on_drop::<ExternalPaths>`（gpui-pre 已实测存在）→ 同一 `ScopedPaths` 授权表 | M1 窗口级 / M8 完整 | 待实现 | §2 |
| 4 | 窗口状态 | `tauri-plugin-window-state 2`（`Cargo.toml:22`）+ `lib.rs:147-152` | 自研 `window_state.rs`，读写同格式 `.window-state.json` | M1 | 待实现 | §3 |
| 5 | 多窗口（每工具一窗，非固定 6 个） | `lib.rs:237-268`（关闭握手）、`lib.rs:393-401`（销毁回传）、`apps/desktop-tauri/src/lib/popout-window.ts:78-113` | `gpui::open_window`（`gpui-kit-0.11.0/src/lib.rs:181-196`）+ 自研窗口注册表 | M2 / M6 | 待实现 | §3 |
| 6 | 自绘标题栏 | `apps/desktop-tauri/src/components/layout/Titlebar.tsx:56/65`、`apps/desktop-tauri/src/components/ui/window-controls.tsx`、`globals.css:1879` | `component::title_bar` + `WindowControlArea`（`gpui-pre/src/elements/div.rs:773`） | M1 | 待实现 | §3 |
| 7 | 更新器 | `tauri-plugin-updater 2`（`Cargo.toml:21`）+ `tauri.conf.json:267-274` + `commands/app.rs:204-355` | 首版 `services/system/updater.rs`（`ureq` + `semver` + 打开下载页）；自动安装 M8 后半 | M8 | 降级 | §4 |
| 8 | 剪贴板 | `tauri-plugin-clipboard-manager 2`（`Cargo.toml:19`）+ `commands/clipboard.rs:17-70` | `App::read_from_clipboard` / `write_to_clipboard`（gpui-pre 原生） | M2 / M8 | 待实现 | §5 |
| 9 | 系统对话框 | `tauri-plugin-dialog 2`（`Cargo.toml:18`）+ `commands/fs.rs:598-620/753-800/858-880` | `rfd 0.17`（`%TEMP%` 下已缓存 0.17.2）+ 后台线程 + `AsyncApp` | M2 | 待实现 | §5 |
| 10 | Shell 打开 | `tauri-plugin-shell 2`（`Cargo.toml:20`）+ `commands/app.rs:76-109` | `ShellExecuteW` / `Command`（`services/system/shell_open.rs`） | M2 | 待实现 | §5 |
| 11 | 字体枚举 | `commands/font.rs:36-136`（DirectWrite） | **GPUI 内置** `TextSystem::all_font_names()`（`gpui-pre/src/text_system.rs:290`） | M2 | 待实现 | §5 |
| 12 | 背景材质（Mica） | `window-vibrancy 0.8`（`Cargo.toml:82`）+ `lib.rs:195-205` | `WindowBackgroundAppearance::MicaBackdrop`（`gpui-pre/src/platform.rs:2989`） | M1 | 待实现 | §7 |
| 13 | 数据路径 | `lib.rs:159-175`（`app_config_dir`/`app_data_dir`） | `services/system/paths.rs` 硬编码 `%APPDATA%\cn.wait.qraft` | M1 | 待实现 | §6 |

---

### 1. 单实例与启动参数

#### 1.1 Tauri 现状（逐行）

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-001 | 命名互斥抢主实例 | `crates/qraft-tauri/src/lib.rs:130`；`tauri-plugin-single-instance-2.4.5/src/platform_impl/windows.rs:66-80` | `CreateMutexW(null, TRUE, "{identifier}-sim")`，`GetLastError()==ERROR_ALREADY_EXISTS` 判第二实例 | 同语义 `CreateMutexW`，名字改 `cn.wait.qraft-gpui-sim` | M8 | 待实现 |
| SYS-002 | 第二实例 argv 转发 | `windows.rs:82-118` | `FindWindowW("{id}-siw")` → `WM_COPYDATA`（`dwData=1542`）传 `cwd` 与 argv 的拼接串（`\0` 结尾） | 同协议可复用；或改命名管道，见 1.3 | M8 | 待实现 |
| SYS-003 | 激活第一实例窗口 | `crates/qraft-tauri/src/lib.rs:132-136` | 回调里 `unminimize()` + `show()` + `set_focus()` | （转到第一实例并聚焦相关窗口） | M8 | 待实现 |
| SYS-004 | 双壳互斥隔离 | 同上（名字含 identifier，两壳同为 `cn.wait.qraft`） | **两壳共用同一 mutex 名 → 先启动者胜，另一个直接退出**，这是必须修的冲突 | mutex/class/window 名各带壳后缀 | M8 | 待实现 |

关键事实（必须照抄的语义，不是设计自由）：

1. 插件在 `lib.rs:130` 以 `init(|app, args, _cwd| …)` 注册；`args` 是**已剔除 argv[0] 的完整参数表**，`_cwd` 是第二实例的工作目录（`windows.rs` 里 `format!("{cwd}|{args}\0")` 的第一段）。
2. 回调只做两件事：恢复/聚焦主窗（`132-136`），以及把 argv 走 `open_files_from_args`（`139-143`）灌进与「冷启动」同一条链路。**没有把 argv 转成自定义事件，也没有 new-window 逻辑**——`.spec.md` 若写「转发事件」应以此为准。
3. 第一实例子进程退出路径是 `app.cleanup_before_exit()` + `process::exit(0)`（`windows.rs:112-116`），**不建 GPUI 应用、不读配置**。GPUI 侧必须在 `main` 开头、`gpui::Application::new` 之前完成抢锁与转发，否则用户会看到一帧闪烁。
4. 隐藏消息窗的样式是 `WS_EX_NOACTIVATE|TRANSPARENT|LAYERED|TOOLWINDOW` 且 `WS_POPUP`（`windows.rs:120-160`），不能直接照抄到 GPUI 的窗口列表里——它只做消息泵，不进 App 的窗口注册表。

#### 1.2 冷启动 argv 链路（与第二实例同一条）

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-005 | `argv[1]` 取路径 | `shell/file_open.rs:207-217`（`extract_file_arg_from_args`）、`:218-227`（`is_openable_file`） | 只看 `args[1]`；只接受普通文件 | `classify_arg(&str) -> Option<PathBuf>` | M8 | 待实现 |
| SYS-006 | 启动窗口不闪 | `tauri.conf.json:25`（`visible:false`）+ `lib.rs:222-233` | 先 invisible 建窗，setup 里读 argv、登记 pending，再由前端 `pullPendingOpenFiles` 拉取 | 首帧前先算 `WindowOptions`，拿到 pending 再 `open_window` | M1 | 待实现 |
| SYS-007 | 启动兜底拉取 | `commands/app.rs:181-187`（`app_pull_open_files`）、`shell/file_open.rs:131-192`（`PendingOpenFiles`） | 事件可能早于前端注册，故留一个 pull 命令；`drain_all` 取空队列 | `OpenQueue::drain()`，同一份逻辑 | M8 | 待实现 |
| SYS-008 | macOS `Opened` | `lib.rs:338-357`（仅 `file://` → `open_files_from_args`） | 只处理 file URL，http(s) 直接丢 | 非 Windows 目标，M9 可选 | M9 | 降级 |

`PendingOpenFiles` 的元素是**已读好内容的**载荷而不是路径：`PendingOpenItem::{File{path,content,encoding}, TooLarge, Pdf, Office}`（`file_open.rs:105-129`）。这解释了一个容易照抄错的点——读取发生在**启动期主线程**，前端拿到的 `OpenFilePayload`（`file_open.rs:41-58`）已经带 `content`、`encoding`、`mtime_ms`、`drop_position`。GPUI 侧同样的取舍：`OpenQueue` 存已解码内容，避免 UI 线程做 IO。

#### 1.3 GPUI 等价实现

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

#### 1.4 时序（抢锁先于 GPUI，全程 main 线程）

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

### 2. 文件关联、拖放与路径授权

#### 2.1 注册与元数据

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-009 | 关联元数据（26 组 / 40 扩展名） | `apps/desktop-tauri/src-tauri/tauri.conf.json:46-229` | 每组 `{ext[], name, description, role:"Editor", mimeType}`；覆盖 txt/json/md/csv/pdf/doc(x)/xls(x)/ppt(x)/log/xml/yaml/toml/ini/js/ts/tsx/py/rs/go/java/c/cpp/sh/sql/vue/svelte | 原样搬进 `qraft-gpui/tauri.conf.json`（Tauri 壳继续用 NSIS 打包），GPUI 侧**不改清单** | M8 | 待实现 |
| SYS-010 | NSIS 注册表写入 | `windows/installer.nsi:719-725`（`APP_ASSOCIATE`，`{{#each file_associations}}` 模板展开）、`:854-860`（`APP_UNASSOCIATE`） | 每扩展名一条 `HKCU\Software\Classes\.<ext>` + `OpenWithProgids`；卸载反注册 | 沿用同一模板，只换 `MAINBINARYNAME`（见 §7） | M8 | 待实现 |
| SYS-011 | 右键菜单 / 默认图标 / 全类型注册 | `windows/installer-hooks.nsh:34-81` | 注册 `*`、`Directory`、`Directory\Background` 的「用 Qraft 打开」；`Applications\Qraft.exe`；24 个类型图标；`SHChangeNotify(0x08000000)` 刷 shell | 逐条保留；新增 `qraft-gpui.exe` 的 `Applications\` 条目与独立 ProgId | M8 | 待实现 |
| SYS-012 | 单实例名与 ProgId 撞车 | `installer-hooks.nsh:20-24`、`installer.nsi:719-725` | ProgId = `Qraft.<ext>` 一类，按扩展名分 | **ProgId 前缀加 `QraftGpui.`**，否则两壳互相覆盖默认程序 | M8 | 待实现 |

`installer-nsi` 之外还有一层：`tauri.conf.json:44` 把 `icons/file-assoc` 打进 resources，`installer-hooks.nsh:30-32` 的 `_Qraft_AssocTypeIcon` 写 `Software\Classes\<FileClass>\DefaultIcon`，所以 `$INSTDIR\icons\file-assoc\*.ico` 是**运行时依赖**不是可选装饰。

#### 2.2 拖放与授权（Qraft 最容易被漏掉的语义）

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

#### 2.3 拖放的授权时序（与 Tauri 壳同构）

1. 平台层投递 `PlatformInput::FileDrop`，GPUI 合成 `active_drag`（`gpui-pre/src/window.rs:6175-6208`）。
2. 命中注册了 `on_drop::<ExternalPaths>` 的元素（`elements/div.rs:1276-1281`），回调拿到 `&ExternalPaths`。
3. **先授权、再读盘**：`ScopedPaths::authorize` 逐条加入；`metadata` 失败直接跳过（语义对齐 `commands/fs.rs:1008-1010`）。
4. 交后台 Task 解码 → `OpenRequest`；超限/二进制 → `OpenFileUnsupported::TooLarge`。
5. 按扩展名分派 PDF / Office / 编辑器；若落点元素带工具 id，则预填到该工具（对齐 `open-file-routing.ts:87-93`）。
6. 提示位置用 GPUI 的 `Point<Pixels>` 直接透传，不再需要「物理像素 ÷ scale_factor」的换算（`lib.rs:370-381` 那段可以整段删掉）。


---

### 3. 窗口状态、主窗与 popout 多窗

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-018 | 状态文件格式 | `tauri-plugin-window-state-2.4.1/src/lib.rs:36`（`.window-state.json`）、`:46-60`（`StateFlags`）、`:88-104`（`WindowState` 字段） | 每 label 一个对象：`width/height/x/y/prev_x/prev_y/maximized/visible/decorated/fullscreen`；实测本机 `%APPDATA%\cn.wait.qraft\.window-state.json` 212 B | 同格式 `Map<String, WindowStateEntry>`，serde 字段名逐字一致 | M1 | 待实现 |
| SYS-019 | 保存时机 / 原子性 | `tauri-plugin-window-state/src/lib.rs:117-145` | `save_window_state` 在退出与窗口事件时整表序列化 `fs::write`，**非原子**（对比 `store/config.rs:260-261` 用 `atomicwrites`） | 改成 `atomicwrites` + `qraft.lock`，避免两壳同写损坏 | M1 | 待实现 |
| SYS-020 | 恢复时机 | `crates/qraft-tauri/src/lib.rs:147-152`（Builder 阶段注册的注释） | 插件在 `on_window_ready` 恢复并 `show()`；主窗 `visible:false` 由插件负责显形 | `open_window` 前先读 entry 算 `WindowBounds`；`show` 由我们显式给 true | M1 | 待实现 |
| SYS-021 | 最大化前位置 | `tauri-plugin-window-state/src/lib.rs:88-104`（`prev_x/prev_y`） | 最大化时 x/y 被置为显示器原点，故另存「还原位置」 | `WindowBounds::Maximized(_)` 时要自己留 restore 值 | M1 | 待实现 |
| SYS-022 | popout 打开 | `popout-window.ts:52-56`（`isPopoutSupported = !!entry && !entry.special`）、`:78-113`（`getByLabel` 去重 + 新建）、`:26-30`（900×640 / 480×360）；`tool-catalog.ts:126` + `:496/516/566/589/615`（仅 5 个工具自定义尺寸，其余走默认） | `new WebviewWindow(label,{url,title,width,height,minWidth:480,minHeight:360,center:true,resizable:true,decorations:false,shadow:true})`；已存在则 unminimize+setFocus | `open_window(WindowOptions{ window_bounds: Windowed(centered), titlebar: appears_transparent, window_decorations: Client, window_min_size: 480×360, show:true })` | M2 / M6 | 待实现 |
| SYS-023 | 关闭握手 + 回写 | `crates/qraft-tauri/src/lib.rs:237-268`（`CloseRequested` → `app:popout-close-requested`）、`:393-401`（`Destroyed` → `app:popout-closed`）、`apps/desktop-tauri/src/App.tsx:356` | 前端拦截关窗（未保存提示），确认后由前端 `destroy`；销毁事件回传 label 让主窗清理 | `on_window_should_close`（`gpui-pre/src/window.rs:7410-7419`，返回 false 阻止）+ `App::on_window_closed`（`app.rs:2976-2980`） | M2 | 待实现 |
| SYS-024 | `decorated:false` + 32px 自绘标题栏 | `apps/desktop-tauri/src/components/layout/Titlebar.tsx:56/65`、`globals.css:1879-1895`、`window-controls.tsx` 文件头注释（46×32px 命中区，macOS 返回 null） | 32px 高；三按钮 Win11 规格；macOS 留 78px 给红绿灯 | `TitlebarOptions{appears_transparent:true}` + `component::title_bar`（`gpui-component/src/title_bar.rs:47-199`）+ `WindowControlArea::{Min,Max,Close,Drag}`（`gpui-pre/src/window.rs:764`、`div.rs:773`） | M1 | 待实现 |
| SYS-025 | 最大化状态跟踪 | `apps/desktop-tauri/src/lib/window.ts:41`（`useMaximized` 订阅 `onResized` + `isMaximized()`） | 事件驱动 | 读 `Window::is_maximized()`（`window.rs:2839`），在 resize 后 `cx.notify`（GPUI 无 `onResized`，需 `observe_window_bounds` 或自行在 `render` 里读） | M1 | 待实现 |
| SYS-026 | 多窗 DPI | `lib.rs:370-381`（`scale_factor` 物理→CSS） | Tauri `PhysicalPosition` → 前端 CSS 像素 | `Point<Pixels>` 已是逻辑单位；GPUI 自动按窗口 `scale_factor` | M1 | 待实现 |
| SYS-027 | 退出应用 | `commands/app.rs:127-129`（`app_quit_inner` → `app_handle.exit(0)`）、`apps/desktop-tauri/src/tools/code-editor-workspace/useWorkspacePersistence.ts:64` | 前端 `app_quit` | `cx.quit()`（GPUI `App::quit`，`待核实` 具体签名） | M2 | 待实现 |
> `SYS-018` 补充：插件的保存逻辑对每个出现的窗口 label 做 `or_insert_with(WindowState::default)`（`tauri-plugin-window-state-2.4.1/src/lib.rs:437-444`），**没有任何删除路径**。Qraft 的 popout label 是动态的（`popout-<toolId>`，任意工具都可能开），长期使用会让 `.window-state.json` 无限膨胀。GPUI 侧应只持久化 `main`，或给 popout 记录加 `last_seen` 并按 30 天清理——这一点 00 计划没写，实现时必须补。

`SYS-023` 是最容易漏的：Tauri 的 `CloseRequested` 是**可取消的同步钩子 + 事件双轨**（`prevent_close()` 后等前端回话），GPUI 的 `on_window_should_close` 是**同步布尔**，必须改成「首次返回 false 并发请求、前端确认后再调 `window.remove_window()`」的状态机，否则用户点 X 会永远关不掉。

`SYS-018` 的字段名必须逐字一致，因为 M8 期间用户可能来回切两壳；少一个 `prev_x` 就会让还原位置退化。

#### 3.2 窗口 label 约定

| label | 来源 | 持久化 | 关闭语义 |
| --- | --- | --- | --- |
| `main` | 启动即建 | `.window-state.json` 的 `main` 键 | 两阶段：`app:close-requested` → 前端确认 → 真关 |
| `popout-<toolId>` | `popout-window.ts:23`（`POPOUT_LABEL_PREFIX = 'popout-'`）+ toolId | 同文件，label 为键 | 两阶段（`on_window_should_close` 返回 false 一次） |
| `settings` / `about` | 当前是应用内模态（`useDialogWindow`），**不是独立 OS 窗** | 不持久化 | 随主窗 |

> popout 不是「固定 6 个窗」：`isPopoutSupported` 只排除 `special`（`tool-catalog.ts:124/713/722`，全仓仅 `settings`/`extensions` 两个），所以**任意工具**都能开 popout 窗口，label 由 toolId 派生、天然去重（同一工具只开一个，`popout-window.ts:84-89`）。M2 按「动态标签 + 每 label 一窗」实现，别照抄 00 计划里的「7 窗」计数。

`useDialogWindow`（`apps/desktop-tauri/src/hooks/useDialogWindow.tsx:57-272`）是**视口内浮层**：自绘拖拽 + 四角缩放 + 居中 clamp，不调用任何窗口 API。M2 迁移时它应继续用 GPUI 的应用内 `component::dialog`/`sheet`，不要误改成 `open_window`——否则 Settings 会多出一个任务栏图标。


---

### 4. 更新器

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-028 | 检查更新 | `tauri.conf.json:267-274`；`commands/app.rs:204-250`；`apps/desktop-tauri/src/hooks/useUpdateCheck.ts:73-95` | `app.updater().check()` 拿 `version/body/date`，拼 `CheckUpdateResponse{available,version,current_version,notes,date,package_type,install_mode,install_mode_label}`（`shell/updater.rs:175-189`、`:209`） | `ureq` GET `<endpoint>` 的 `latest.json`（Tauri update manifest 格式：`version/notes/pub_date/platforms{}`），`semver` 比较 | M8 | 降级 |
| SYS-029 | 签名验证 | `tauri.conf.json:274`（`pubkey` = minisign 公钥）；`commands/app.rs:276-340` | 插件用公钥校验 `latest.json` 里每个平台的 `signature`，失败即拒绝安装 | 首版**只校验 manifest 的 sha256/长度**或干脆不下载；不做 minisign（`待核实` 是否有轻量 Rust 实现） | M8 | 降级 |
| SYS-030 | 下载 + 安装 | `commands/app.rs:311-336`；`capabilities/updater.json`（只授 `allow-check`/`allow-download`，**未授 install**） | `detect_windows_install_kind`→`resolve_install_mode`→`update.download_and_install()`→`app.restart()` | **首版不实现**；降级为「打开下载页」（`SYS-031`） | M8 后半 | 降级 |
| SYS-031 | 手动安装回退 | `commands/app.rs:311-313`（`AppError::Unknown("MANUAL_INSTALL_REQUIRED")`）、`:352-355`（`app_open_release_page`，`RELEASES_PAGE` 在 `:20`）、`useUpdateCheck.ts:97-121` | 安装模式不属于 `InPlace`/`WindowsNsis` 时返回哨兵错误，前端转而打开 release 页 | 首版直接把这条当主路径 | M8 | 待实现 |
| SYS-032 | 进度事件 | `commands/app.rs:317-336`（`update-download-progress` 百分比 u8、`update-download-finished`）、`useUpdateCheck.ts:60-71` | 两个窗口事件 | 首版无下载 → **无此事件**；若做下载则 `cx.emit(gpui::EventEmitter)` 或 `Model` 观察 | M8 | 降级 |
| SYS-033 | 包类型 / 安装方式探测 | `shell/updater.rs:16-35`（`PackageType` 8 值）、`:41-54`（`InstallMode`）、`:60-68`、`:105-120`（label 文案）、`:137-150`（Windows：有 `uninstall.exe` → NSIS；路径含 `\program files`/`\programdata` → MSI；否则 Portable）、`install_mode_label` | 纯数据推导，**零 Tauri 依赖** | **原样下沉 `qraft-runtime`**，与 Tauri 壳共用，别在 GPUI 里重写 | M8 | 待实现 |

#### 4.1 M8 首版实现（判据）

1. `updater::check()`：`ureq`（`Cargo.toml:78` 已在用，`tls`+`gzip`+`json` features）→ 解析 `latest.json` → 与 `env!("CARGO_PKG_VERSION")` 比 `semver`；网络错误不弹窗只记日志（对齐 `useUpdateCheck.ts` 失败 toast）。
2. 结果面板只有两个动作：「打开下载页」`ShellExecuteW("https://github.com/mecoren/qraft/releases")`、「稍后」。
3. **必须在后台 `Task` 里跑**（`cx.background_executor().spawn`），GPUI 主线程不能阻塞网络。

#### 4.2 若 M8 后半要做完整自动安装，缺什么

| 缺件 | 说明 | 风险 |
| --- | --- | --- |
| NSIS 静默参数 | Qraft 安装包是 `installMode:"currentUser"`（`tauri.conf.json:238-245`），静默升级需 `/S` 且不卸载旧版（`installer.nsi:227-232` 有「覆盖安装不先卸载」定制） | 参数变更即失败 |
| 签名校验 | minisign 公钥在 `tauri.conf.json:274`；GPUI 侧需要等价校验器 | 不自验 = 可被中间人替换 |
| 替换运行中 exe | 需退到临时目录、启动 updater 辅助进程，再自杀 | 最容易做坏：进程被杀时用户看到「应用消失」 |
| 权限 | 当前用户安装 → 理论上可静默，但杀进程/写 Program Files 之外的路径仍需实测 | 企业环境 UAC 策略 |

**结论**：M8 首版只做「检查 + 打开下载页」，`SYS-030/032` 标降级；完整安装另立 M10 议题（与 `00-master-plan.md` §4.7 一致）。

#### 4.3 `latest.json` 最小结构（首版只读前四个字段）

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

### 5. 剪贴板、对话框、Shell、字体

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

### 6. 数据路径与 localStorage 迁移

| ID | 子项 | 证据 file:line | 现状 | GPUI 目标 | 里程碑 | 状态 |
| --- | --- | --- | --- | --- | --- | --- |
| SYS-044 | 应用数据根目录 | `crates/qraft-tauri/src/lib.rs:159-175`；实测 `%APPDATA%\cn.wait.qraft\`：`config.json`(1,845,057 B)、`history.jsonl`(15,436 B)、`.window-state.json`(212 B)、`file-history/` | Windows 上 `app_config_dir` 与 `app_data_dir` **同一目录**；dev 壳多 `.dev` 后缀 | `paths.rs` **硬编码** `%APPDATA%\cn.wait.qraft`；**禁用** `directories::ProjectDirs`（会得到 `Roaming\wait\qraft`） | M1 | 待实现 |
| SYS-045 | 原子写与并发 | `store/config.rs:2`、`:216`、`:249`、`:260-261`（`AtomicFile` + `AllowOverwrite`）；`store/history.rs:116-118`（`write_all` 追加） | config 原子写；history 追加写；无跨进程锁 | 复用 `qraft-runtime` 的 atomicwrites；另加 `qraft.lock` advisory lock（两壳同写保护） | M1 | 待实现 |
| SYS-046 | WebView2 / localStorage 迁移 | 实测 WebView2 用户数据在 `%LOCALAPPDATA%\cn.wait.qraft\EBWebView`；`store/uiStore.ts:136` persist 名 `qraft_ui_v1` | 收藏 / 最近使用 / 主题 / `smartDetectionEnabled` 全在 LevelDB 的 `qraft_ui_v1` 里 | 首次启动导入到 `%APPDATA%\cn.wait.qraft\prefs.json`；**回退=删 `prefs.json`** | M1 | 待实现 |
| SYS-047 | 文件历史目录 | `lib.rs:170-175`（`FileHistoryStore::new(data_dir.join("file-history"))`）；`commands/fs.rs:1098-1182` | 每次编辑留快照，`file-history/` 下按文件分目录 | 原样复用，`paths.rs::file_history_dir()` | M2 | 待实现 |

实现约束（真机上验证过的，不是推断）：

1. `%APPDATA%\cn.wait.qraft` 里 `config.json` 与 `history.jsonl` **同目录**，所以 Qraft 没有区分 config/data——GPUI 沿用「一个根目录」即可，不要自作聪明分两个。
2. WebView2 的 `EBWebView` 在 `%LOCALAPPDATA%`（不是 Roaming）。迁移脚本要读的是 `%LOCALAPPDATA%\cn.wait.qraft\EBWebView\Default\Local Storage\leveldb`。**注意：该目录被 Tauri 壳占用时不能并发读**（LevelDB 会加锁），所以导入应在 GPUI 首次启动且 Tauri 壳未运行时进行，或提供「从 config 目录导出的中间文件」路径（`00-master-plan.md` §4.8 的三段降级策略）。
3. `history.jsonl` 只追加、`config.json` 全量覆盖但保留未知字段（`serde flatten`）——后者是 `.spec.md` 的 A8 契约，GPUI 首次写回若不带未知字段会把 Tauri 壳的扩展配置抹掉。
4. 首次导入失败**不得阻塞启动**：`prefs.json` 不存在 → 用默认值，后台补一次导入；写盘失败只打日志。

#### 6.4 `prefs.json` 首次导入的落点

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

### 7. Windows 平台细节与打包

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

### 8. GPUI system service 层设计

#### 8.1 位置与依赖边界

新目录 `apps/desktop-gpui/src/services/system/`，与 `00-master-plan.md` 的 crate 划分一致：

```toml
## apps/desktop-gpui/Cargo.toml（节选，版本需与 gpui-kit 对齐）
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

#### 8.2 文件表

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

#### 8.3 装配与生命周期

- `main` → `single_instance::acquire("cn.wait.qraft-gpui")` → `Primary` 才 `gpui::Application::new().run(|cx| …)`。
- `Application` 启动回调里依次：`paths::data_dir()` → `WindowStateStore::load` → `system::fonts/images` 预热 → 按 `OpenQueue` 是否有待打开文件决定是否 `open_window` 主窗。
- 主窗 `WindowOptions` 的关键字段（全部已核实存在）：`window_bounds: Some(entry.map_to(WindowBounds))`、`titlebar: Some(TitlebarOptions{ appears_transparent: true, ..Default::default() })`、`window_decorations: Some(WindowDecorations::Client)`、`window_min_size: Some(Size::new(px(800.), px(600.)))`、`show: true`。
- 窗口注册表：`HashMap<WindowId(String label), AnyWindowHandle>`，popout 关闭用 `on_window_should_close` 两阶段确认（见 `SYS-023`），销毁用 `App::on_window_closed` 清表并写回 window_state。

#### 8.4 启动装配顺序（伪代码，非逐字可编译）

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

### 9. 能力降级 / 风险登记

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

### 10. 验证与 CI

#### 10.1 GPUI job 可测部分（无窗口 / headless）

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

#### 10.2 必须人工的清单

1. 启动到首帧无白闪（`SYS-006`）。
2. 双击 `.md` 起 GPUI 壳并正确打开（`SYS-005`）。
3. 拖入 3 个文件到编辑器区 / 媒体工具区 / 空白区，落点分派正确（`SYS-013/014`）。
4. 关闭带未保存内容的 popout：弹确认、取消后仍在、确认后关闭且主窗清理（`SYS-023`）。
5. 最大化 → 关闭 → 重开，还原位置正确（`SYS-021`）。
6. Mica 在 Win11 22H2+ 生效、Win10 回退不透明（`SYS-048/049`）。
7. 关闭 Smart Detection 后全程无剪贴板读取（用 Process Monitor 观察）。
8. 更新检查：断网 / 无新版本 / 有新版本 三态（`SYS-028`）。

#### 10.3 发布物 smoke（`scripts/gpui-smoke.ps1`）

```
1. 安装 qraft-gpui installer（currentUser）
2. 启动 qraft-gpui.exe，等 3s，断言进程存在且窗口标题 = Qraft
3. 关窗，断言进程退出、.window-state.json mtime 更新
4. 归位检查：再次启动，窗口尺寸/位置与上次一致
5. 回退：删除 %APPDATA%\cn.wait.qraft\prefs.json + 卸载 qraft-gpui，确认 qraft.exe 不受影响
```

---

### 11. （可选）与 Tauri 壳共存的风险

| 风险 | 机制 | 缓解 |
| --- | --- | --- |
| `config.json` 并发写 | 两壳都用 `AtomicFile` 全量覆盖（`store/config.rs:260-261`） | `qraft.lock` 排他；后写者赢，但至少不半写 |
| `history.jsonl` 并发追加 | 两壳都 `OpenOptions::append`（`store/history.rs:116-118`） | 行级追加天然安全；`qraft.lock` 只在压缩/轮转时加 |
| 单实例互抢 | mutex 名含 identifier（`windows.rs:66-80`） | `DIFF-SYS-08` |
| 文件关联默认程序冲突 | 两壳都注册 `.md` 等 | ProgId 前缀区分（`SYS-012`）；文档写明「谁后装谁赢」 |
| 更新器互斥 | 两壳各自下载、各自替换 | 首版只打开同一 release 页，无并发写 |
| WebView2 目录 | `%LOCALAPPDATA%\cn.wait.qraft\EBWebView` 被 Tauri 独占 | GPUI 不碰该目录（只在首次导入时只读一次，且要求 Tauri 未运行） |

---

### 覆盖度自检

- **能力数**：13 类（§0 表）。逐项覆盖 §0 的 13 类：单实例 ✅、文件关联 ✅、拖放 ✅、窗口状态 ✅、多窗口 ✅、标题栏 ✅、更新器 ✅、剪贴板 ✅、系统对话框 ✅、Shell 打开 ✅、字体枚举 ✅、Mica ✅、数据路径 ✅。
- **SYS id 数**：58 个（`SYS-001`–`SYS-058`），无重复；另有 `DIFF-SYS-01`–`DIFF-SYS-08`。
- **证据**：Tauri 侧全部为仓库内 `file:line`；插件行为取证于本机 `~/.cargo/registry/src/.../{tauri-plugin-single-instance-2.4.5, tauri-plugin-window-state-2.4.1}`；GPUI 取证于 `gpui-kit-0.11.0`、`gpui-pre-0.3.14`、`gpui-pre-windows-0.3.14`、`gpui-component-0.11.0` 源码。
- **标「待核实」的点**：①`App::quit()` 的 GPUI 签名；②窗口激活/失焦事件名（`on_window_activated` 一类）；③rfd 0.17 的 `FileDialog::set_file_name` 精确签名（只确认该 crate 已缓存）；④minisign 校验的轻量 Rust 实现（`tauri-plugin-updater` 内部用什么、能否单独复用）；⑤`WindowStateStore::update` 里 `WindowBounds` 与 `tauri-plugin-window-state` 的 `x/y/width/height` 精确换算（多显示器负坐标场景）。
- **与 `00-master-plan.md` 不一致之处**（已实测）：⑥popout 不是固定 6/7 个窗，而是「任意非 special 工具一窗」，仅 5 个工具有自定义尺寸（`tool-catalog.ts:496/516/566/589/615`）；①Mica 应为「GPUI 原生 `MicaBackdrop`」而非「透明窗 + DWM 叠加」；②字体枚举不需要迁 DirectWrite，用 `TextSystem::all_font_names()`；③`gpui-pre` 实锁 0.3.14 而非 0.3.12；④系统通知在 GPUI 平台层**已实现**（Windows toast），但 Qraft 无此能力，按 `SYS-056` 不新增；⑤`tauri-plugin-window-state` 的写盘非原子，需改为原子写。

