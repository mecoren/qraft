# 03a · 后端/service 层 · IPC 命令与工具执行

> 依据 `prd/gpui-migration/.spec.md`。范围：`apps/desktop-tauri/src/lib/ipc.ts` + `apps/desktop-tauri/src-tauri/src/main.rs` 的 62 条命令注册、`commands/`、`shell/`、`store/`、`media/`、`net/`、`regex_lab/`、`qraft-core` 引擎与 10 个后端工具、17 个 Tauri 事件；不含工具 UI 布局（见 01c/01d）与壳层视觉（见 01a/01b）。
> 证据均为当前仓库真实行号（`grep -n` / `awk` 核对）；GPUI 签名按 gpui 0.11 习惯写法给出，无法从仓库证实处标「待验证」。
> 命令条数核对：`apps/desktop-tauri/src-tauri/src/main.rs:229-291` 的 `invoke_handler` 数组恰好 **62** 条，与 `#[tauri::command]` 生产函数一一对应（另有 1 处测试用命令、4 条前端无生产调用点的命令，见 §1.4）。

## 1. 一页总览

### 1.1 分组统计（62 条）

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

### 1.2 复用方式（与上表正交的第二维）

| 复用方式 | 条数 | 含义 | 典型命令 |
| --- | --- | --- | --- |
| 直接复用 | 24 | 逻辑已在 Tauri-free 模块，GPUI 只换调用壳 | tool_list、config_*、history_*、fs_read_dir/rename/delete/mtime、file_history_*、png_compress、gif_encode、ip_lookup、regex_*、app_version |
| 先下沉共享 crate | 19 | 业务散在 `commands/fs.rs` 的 `*_inner` 里，需先抽到 Tauri-free crate 才能双壳共用 | tool_execute、tool_execute_stream、tool_cancel、fs_read/write_text_file_encoded、fs_write_file、fs_authorize_dropped_paths、fs_large_file_*、fs_read_pdf*、fs_read_office、md_* |
| 壳内重写 | 19 | 强依赖 Tauri 插件/窗口/webview，GPUI 无等价调用面 | 全部 `*_dialog`（6 条）、clipboard 2、updater 3、fs_reveal、fs_watch、window_close_ready、app_quit、app_pull_open_files、list_system_fonts |

### 1.3 qraft-core 可直接复用面（不改一行代码）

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

### 1.4 事实核对（写文档时发现的不符点）

| # | 事实 | 证据 | 影响 |
| --- | --- | --- | --- |
| F1 | `invoke_handler` 62 条，但 `tool_metadata`、`fs_read_file`、`fs_read_pdf_info`、`app_version` 四条前端**无生产调用点**（仅测试/注释） | `apps/desktop-tauri/src/lib/ipc.test.ts:77`（tool_metadata）；`pdfOps.ts:19`、`PdfEditor.tsx:1087` 仅注释；`fs_read_file`/`app_version` 全仓无 JS 调用 | 迁移可后置；但 `fs_read_file` 是唯一无上限、返回 `String` 的读文本入口，保留兼容 |
| F2 | 3 条命令不套 `CommandResponse`：`app_check_update`（裸 `CheckUpdateResponse`）、`app_install_update`（裸 `Result<(), AppError>`）、`list_system_fonts`（裸 `Vec<FontInfo>`） | `app.rs:205`、`app.rs:277`、`font.rs:37` | 前端只能裸 `invoke`；GPUI service 需统一为 `Result<T,ServiceError>` |
| F3 | 生产路径用 Tauri `app_config_dir()`/`app_data_dir()`，而 `store/mod.rs` 另有 `ProjectDirs("cn","wait","Qraft")` 一套定义且**生产未使用**（仅测试） | `lib.rs:159-167`；`store/mod.rs:21,28,34,40` | 数据迁移必须按 Tauri 实际目录（`config_dir()/cn.wait.qraft`）复制，不能按 `ProjectDirs` |
| F4 | `ToolContext.config` 恒为 `Value::Null`，工具从不读用户配置 | `commands/tool.rs:114-145` | GPUI 不要假设「工具能拿到 config」，注入面只有 cancel + history |
| F5 | 流式事件无节流/背压；`tool_progress` 载荷比 TS 类型多 `percent`/`message` 两字段 | `commands/tool.rs:214-224`；`apps/desktop-tauri/src/types/ipc.ts` 的 `ToolProgressPayload` | GPUI 需在接收侧合帧，否则 chunk 级刷新会打爆渲染 |
| F6 | `history_cleared` 只发不收：前端全仓无监听（`historyStore` 清空走乐观更新） | `commands/history.rs:56`；`apps/desktop-tauri/src/` grep 无监听 | 可判定为死事件，GPUI 不迁 |
| F7 | 前端 `UserConfig.favorites` 不在 Rust `UserConfig` 里，实际持久化在 `uiStore` 的 localStorage | `apps/desktop-tauri/src/types/config.ts:137-148`；`apps/desktop-tauri/src/store/uiStore.ts:30`；`store/config.rs:24-36` | config.json 不承载收藏；GPUI 需独立收藏存储（M1） |
| F8 | `config_set` Rust 返回 `()`，前端按 `safeInvoke<boolean>` 解包（只判 `ok`） | `config.rs:134`；`configStore.ts:140` | 契约松散但无害；GPUI 直接 `Result<()>` |

## 2. IPC 契约与错误

### 2.1 CommandResponse envelope

Rust 侧所有命令（F2 三条除外）签名为 `Result<CommandResponse<T>, AppError>`，`CommandResponse` 定义在 `crates/qraft-tauri/src/shell/response.rs:17-24`（`#[serde(rename_all="camelCase")]`）：

```json
{ "success": true,  "data": <T>, "error": null, "code": "OK" }
{ "success": false, "data": null, "error": {"kind":"ERR_...","detail":"…","message":"…"}, "code": "ERR_..." }
```

- 成功：`CommandResponse::ok(data)`（`response.rs:38`，code 恒 `"OK"`）；void 用 `ok_empty()`（`:62-66`，`data` 为 `T::default()`，不是 `null`）。
- 失败：Rust 几乎从不构造 `err(...)`，而是 `Err(AppError)` 直接返回——**此时 Tauri 把 AppError 自身序列化成 promise rejection**，wire 形状是 `{"kind":"ERR_*","detail":…}`（`qraft-core/src/core/error.rs:194-233`），**没有 `message` 字段**。`CommandResponse.error` 只在壳内显式 `CommandResponse::err` 时出现（当前无生产调用点），属冗余分支。
- `ErrorInfo`（`response.rs:27-31`）的 `detail` 是 `String`（`e.to_string()`），`kind` 是 `AppError::code()`；与 wire rejection 的 `detail`（可为 JSON 对象）**不同构**，前端两套逻辑分别处理。

### 2.2 三层错误与序列化

| 层 | 类型 | 变体 | 序列化 |
| --- | --- | --- | --- |
| 工具 | `ToolError`（`core/error.rs`） | `InvalidInput`/`ParseFailed`/`Timeout(Duration)`/`Cancelled`/`InputTooLarge{size,max}`/`ToolNotFound`/`OutOfMemory{size,max}`/`Internal` | `#[serde(tag="kind",content="detail",rename_all="snake_case")]`，如 `{"kind":"invalid_input","detail":"…"}`；`code()` → `ERR_INVALID_INPUT`/`ERR_PARSE_FAILED`/`ERR_TIMEOUT`/`ERR_CANCELLED`/`ERR_INPUT_TOO_LARGE`/`ERR_TOOL_NOT_FOUND`/`ERR_OUT_OF_MEMORY`/`ERR_INTERNAL`；`is_retryable()` 仅 Timeout/Internal |
| 引擎 | `EngineError` | `RegistryError`/`ExecutorError`/`Tool(#[from])`/`ToolNotFound` | `code()`：Tool 透传、其余 `ERR_REGISTRY`/`ERR_EXECUTOR`/`ERR_TOOL_NOT_FOUND` |
| 壳 | `AppError`（14 变体） | Tool/Engine/Config/History/Io/Unsupported/FileTooLarge{size,max}/FileModified{mtime_ms}/FileNotFound/Permission/Forbidden/AlreadyExists/Internal/Unknown | 手写 `Serialize` 只出 `{kind,detail}`；不套 envelope 的 3 条见 F2 |

`AppError` 的 code 全表（`core/error.rs` `code()`）：`ERR_TOOL`（Tool 透传 + Engine::Tool 固定值）/`ERR_REGISTRY`/`ERR_EXECUTOR`/`ERR_CONFIG_IO`/`ERR_HISTORY_IO`/`ERR_FILE_IO`/`ERR_FILE_UNSUPPORTED`/`ERR_FILE_TOO_LARGE`/`ERR_FILE_MODIFIED`/`ERR_FILE_NOT_FOUND`/`ERR_PERMISSION_DENIED`（Permission 与 Forbidden 共用）/`ERR_ALREADY_EXISTS`/`ERR_INTERNAL`。`FileTooLarge.detail={size,max}`、`FileModified.detail={mtimeMs}`、`Tool.detail` 是嵌套 `ToolError` 对象。

### 2.3 前端解包 / 文案规则

- `apps/desktop-tauri/src/lib/ipc.ts` 只提供 4 个通用函数，**没有逐命令包装**：`invoke`（:155 透传）、`safeInvoke`（:164 解包+归一化 reject）、`listen`（:177）、`invokeCommand`（:187 失败 throw `CommandError`）。
- `unwrapResponse`（:138-153）：`success && data!==undefined` → `ok(data)`；否则 `code = error.kind ?? error.code`、`message = error.message`、`details = error.detail ?? error.details`。
- `normalizeIpcError`（:101-136）：reject 载荷为 `{kind,detail}` 时 `detail` 经 `formatStructuredDetail` 合成人话——`ERR_FILE_TOO_LARGE`→`file too large: {size} bytes (max {max})`；`ERR_OUT_OF_MEMORY`→`out of memory: …`；`ERR_TIMEOUT` + `{secs}`→`timeout after {secs}s`；其它带 `size/max`→`input too large: …`（:68-99）。`extractDetailMessage` 递归取最内层字符串（深度<4，:49-58），所以嵌套 `ToolError` 能取出 `detail`。
- `apps/desktop-tauri/src/lib/format-error.ts:22-38`：有 `CommandError` 时先剥 Rust `Display` 前缀（`parse failed: `、`invalid input: `、`internal error: `、`input too large: `、`tool not found: `、`timeout after `、`out of memory: `），再拼 `CODE: 正文`。
- 绕过 `apps/desktop-tauri/src/lib/ipc.ts` 的调用点（GPUI 统一后应消失）：`useUpdateCheck.ts:76/100/107/114/124` 用裸 `invoke`；`apps/desktop-tauri/src/lib/fonts.ts:28` 用裸 `invoke`。

### 2.4 超时 / 取消 / 流式协议

| 机制 | 现状 | 证据 |
| --- | --- | --- |
| 超时 | 无 IPC 层超时；`ToolExecutor` 按 `metadata.timeout_secs`（缺省 5s）执行 `tokio::time::timeout`，超时→`ToolError::Timeout`→`ERR_TIMEOUT` | `core/executor.rs`；工具元数据 `base64_codec 5s`、`folder_analyzer 120s`、`hash_calculator 60s` |
| 取消 | `tool_execute` 每次 `CancellationToken::new()` 且调用方拿不到 token（不可取消）；流式/大文件扫描才注册 token 到 `StreamingTaskRegistry` | `commands/tool.rs:114-145`；`shell/state.rs:25-96` |
| 同步流式 | `tool_execute_stream` 立即返回 `taskId`，随后 4 类事件推送；成功先 emit `tool_completed` 再落历史；`taskId = uuid v4`；同一 tool 可并发多任务 | `commands/tool.rs:162-278` |
| 事件载荷 | `tool_progress{taskId,percent,message,processed,total}`、`tool_chunk{taskId,text}`、`tool_completed{taskId,output}`、`tool_failed{taskId,error:ToolError}`（`:214-273`） | 同上 |
| 取消语义 | `tool_cancel` 未命中任务返回 `AppError::Permission("task not found or already completed: …")`（`ERR_PERMISSION_DENIED`，语义奇怪但保留） | `commands/tool.rs:281-289` |
| 大文件进度 | `app:large-file-progress` / `app:large-file-search-progress`，payload `{path,scanned,total}`，每 64MB 一次，`spawn_blocking` 执行 | `commands/fs_large_file.rs:52-70,150-170`；`media/large_file.rs` `PROGRESS_REPORT_BYTES=64MB` |

### 2.5 GPUI 侧对应设计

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

## 3. 命令总表（62 条）

### 3.1 工具执行（9 条）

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

### 3.2 配置 / 历史（6 条）

| 命令 | Rust 入口 file:line | 前端调用点 file:line | 参数 DTO | 返回 DTO | 业务逻辑位置 | GPUI service 方法 | 复用方式 | 里程碑 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| config_get | crates/qraft-tauri/src/commands/config.rs:121 | jsonFormatterStore.ts:344-345；markdownEditorDocsStore.ts:323；textCompareStore.ts:278 | {key} | Option<Value> | 领域模块（`store/config.rs` 下钻） | config::get(&ConfigService,&str) -> ServiceResult<Option<Value>> | 直接 | M1 |
| config_set | crates/qraft-tauri/src/commands/config.rs:134 | jsonFormatterStore.ts:550,560；markdownEditorDocsStore.ts:588；textCompareStore.ts:411 | {key,value:Value} | () | 领域模块（写入+`config_changed`） | config::set(&ConfigService,&str,Value) -> ServiceResult<()> | 直接 | M1 |
| config_get_all | crates/qraft-tauri/src/commands/config.rs:149 | apps/desktop-tauri/src/store/configStore.ts:93 | — | UserConfig | 领域模块 | config::get_all(&ConfigService) -> ServiceResult<UserConfig> | 直接 | M1 |
| config_reset | crates/qraft-tauri/src/commands/config.rs:161 | apps/desktop-tauri/src/store/configStore.ts:140 | {key} | () | 领域模块（删键+emit null） | config::reset(&ConfigService,&str) -> ServiceResult<()> | 直接 | M1 |
| history_list | crates/qraft-tauri/src/commands/history.rs:69 | apps/desktop-tauri/src/store/historyStore.ts:67 | {limit?} | Vec<HistoryEntry>（snake_case） | 领域模块（`store/history.rs`） | history::list(&HistoryService,Option<u32>) -> ServiceResult<Vec<HistoryEntry>> | 直接 | M1 |
| history_clear | crates/qraft-tauri/src/commands/history.rs:82 | apps/desktop-tauri/src/store/historyStore.ts:76 | — | () | 领域模块（清空+emit） | history::clear(&HistoryService) -> ServiceResult<()> | 直接 | M1 |

### 3.3 文件系统（33 条）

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
| fs_large_file_info | crates/qraft-tauri/src/commands/fs_large_file.rs:42 | fileOps.ts:291 | {path,scanId} | LargeFileInfo | 壳编排（索引+进度事件） | large::info(&LargeFileService,&str,&str) -> Task<ServiceResult<LargeFileInfo>> | 先下沉 | M6 |
| fs_read_file_lines | crates/qraft-tauri/src/commands/fs_large_file.rs:89 | fileOps.ts:359 | {path,offset,count…} | LinesWindow | 壳编排（锚点窗口+4MB） | large::lines(..) -> Task<ServiceResult<LinesWindow>> | 先下沉 | M6 |
| fs_large_file_search | crates/qraft-tauri/src/commands/fs_large_file.rs:136 | fileOps.ts:316 | {path,needle,caseSensitive?,maxHits?,scanId} | LargeFileSearchResult | 壳编排（流式扫描+进度） | large::search(..) -> Task<ServiceResult<LargeFileSearchResult>> | 先下沉 | M6 |
| fs_cancel_large_file_scan | crates/qraft-tauri/src/commands/fs_large_file.rs:189 | fileOps.ts:300 | {scanId} | bool | 壳编排（取消表） | large::cancel(&LargeFileService,&str) -> ServiceResult<bool> | 先下沉 | M6 |
| fs_watch_open_files | crates/qraft-tauri/src/commands/fs_watch.rs:30 | fileOps.ts:184 | {paths:Vec<String>} | () | 壳平台（`notify` 事件） | fs_watch::replace(&FsWatchService,&[PathBuf]) -> ServiceResult<()> | 壳内重写 | M6 |
| md_save_image_asset | crates/qraft-tauri/src/commands/md_assets.rs:80 | markdown-editor/markdown-image-assets.ts:63 | {base64,ext} | String | 壳编排（assets 落盘） | md::save_image(&MdService,&str,&str) -> ServiceResult<String> | 先下沉 | M6 |
| md_read_image_asset | crates/qraft-tauri/src/commands/md_assets.rs:115 | markdown-image-assets.ts:99,128 | {name} | String | 纯转发（assets 读取） | md::read_image(&MdService,&str) -> ServiceResult<String> | 先下沉 | M6 |

### 3.4 媒体 / 网络 / 系统 / 窗口（14 条）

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

## 4. 工具执行链路

### 4.1 五条 tool_* 命令的现状

| 环节 | 实现 | 证据 |
| --- | --- | --- |
| 校验 | 仅 `file_path` 授权（`ensure_file_path_authorized`，错误 `ERR_PERMISSION_DENIED`）；`text/params` 由工具自身校验（`ToolError::InvalidInput`） | `commands/tool.rs:67-82` |
| 授权时机 | 同步路径先校验再执行；流式路径**在 `tokio::spawn` 之前**校验，拒绝时不注册任务、不产生后台事件 | `commands/tool.rs:162-180` |
| 超时 | 只在 core：`metadata.timeout_secs`（`None` 用 `default_timeout=5s`），`tokio::time::timeout` 包住工具 future | `core/executor.rs` |
| panic 隔离 | `FutureExt::catch_unwind(AssertUnwindSafe(..))`，载荷 `&str`/`String` 归一成 `"unknown panic"`，转 `ToolError::Internal("tool panicked: …")`；依赖 release `panic="unwind"` | `core/executor.rs`；AGENTS「release profile」 |
| 取消令牌 | 同步路径每次新建 token 但外部不可达（形同不可取消）；流式经 `StreamingTaskRegistry`（`Mutex<HashMap<String,CancellationToken>>`） | `commands/tool.rs:114-145`；`shell/state.rs:25-96` |
| 历史落盘 | 成功才写：`HISTORY_PREVIEW_CHARS=200` 截断输入/输出预览，失败被忽略；流式在 emit `tool_completed` **之后**写 | `commands/tool.rs:26-46,235-249` |
| chunk 事件 | `StreamEvent::{Progress,Chunk,Done,Error}` 逐事件转 JSON emit，无合帧；流内部 `Err` 与工具 `Error` 都映射 `tool_failed` | `commands/tool.rs:205-275` |

### 4.2 ToolContext 如何构造

```rust
let cancel_token = CancellationToken::new();
ToolContext { cancel_token, config: serde_json::Value::Null, history_sink: state.history_sink() }
```

- `config` 传 `Null`：工具**拿不到** `config.json`（F4）。GPUI 若要支持「工具读用户偏好」，属于新增能力，需改 core 契约，不在本次迁移范围。
- `history_sink` 是 `Arc<dyn HistorySink>`：`HistorySinkImpl` 先 `store.add` 成功再 `emit history_added`（`shell/state.rs:91-116`）。GPUI 实现同名 trait，落到 `store/history.rs` 并发 `AppEvent::HistoryAdded`。
- 纯函数约束：`execute` 内禁止调 Tauri API，外部能力一律经 context 注入（AGENTS「工具引擎纯函数约束」）；新壳必须保持同一约束，否则 10 个工具的 cargo test 语义被破坏。

### 4.3 10 个后端工具（`qraft-core/src/tools/mod.rs:1-11`）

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

### 4.4 36 个纯前端 TS 工具的迁移清单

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

## 5. 配置 / 历史持久化

### 5.1 config.json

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

### 5.2 history.jsonl

- 位置：`app_data_dir()/history.jsonl`（`lib.rs:159-167`），追加式 JSONL，每行一个 `HistoryEntry`，**字段全 snake_case 无 rename**（`qraft-core/src/core/context.rs:31-37`）：
  `{"tool_id":"base64_codec","input_summary":"…≤200 chars…","output_summary":"…≤200 chars…","timestamp":1730000000000,"duration_ms":3}`
- 读：全量读、逐行 `serde_json::from_str`、**跳过损坏行**、`reverse()` 后 `truncate(limit)`（`history_list` 默认 100）；写：追加一行 + `\n`，`Mutex<()>` 串行化。
- 容量：`trim_factor=2`——`general.max_history>0` 且行数 `> max*2` 时整文件重写保留末 `max` 行，经 `write_bytes_atomic` 原子替换（`store/history.rs:68-93`）；启动 `estimate_line_count` 读全文件（:95），大文件启动成本需注意。
- 前端内存上限 `MAX_IN_MEMORY=200`（`historyStore.ts:6`），后端条目经 `normalizeHistoryEntry`（:27-48）转富结构，`success` 恒 true（失败不落历史）。

### 5.3 原子写 / 路径 / 并发

| 项 | 实现 | 证据 |
| --- | --- | --- |
| 原子写 | 同目录临时文件 `.{base}.qraft-tmp-{pid}-{seq}` → unix 继承目标权限 → `write_all`+`flush`+`sync_all` → `rename` → 失败清理 | `media/fs_write.rs:26-59` |
| config 写 | `atomicwrites::AtomicFile` + `AllowOverwrite` + `to_string_pretty`，先 `create_dir_all(parent)` | `store/config.rs:249-263` |
| 并发 | config：`RwLock<UserConfig>` 全内存态 + 每次 `set` 落盘；history：`Mutex<()>`；file_history：桶级锁 + 目录 | `config.rs:217`；`history.rs:30`；`store/file_history.rs` |
| 失败回退 | config 解析失败 `unwrap_or_default()`（坏文件=回落默认，不崩溃、不备份） | `store/config.rs:231` |
| 快照 | `app_data_dir/file-history/<hash>/`，`MAX_SNAPSHOTS_PER_FILE=20`，文件名 `{now_ms}.snap`，快照 id 必须纯 ASCII 数字（防穿越），首写不建快照 | `store/file_history.rs:25,157,231-233` |

### 5.4 GPUI 等价 store 设计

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

## 6. 文件系统命令

### 6.1 授权模型（`fs_authorize_dropped_paths` 安全模型）

- `AuthorizedPaths`（`commands/fs.rs:44`）是进程级 `Mutex<HashSet<String>>`，**只允许精确命中或组件级前缀**：`is_path_allowed`（:77）先查精确集合，再对每个 root 做 `path.starts_with(root)`（`starts_with` 按路径组件比较，`/a/bc` 不会命中 `/a/b`）。**不规范化、不解析符号链接、不展开 `..`**——`fs_authorize_dropped_paths` 收到的字符串原样入集合，因此拖放路径就是信任根。
- 写入入口只有三个：对话框确认（`fs_open_dialog`/`fs_open_folder_dialog`/`fs_pick_file_path`/保存对话框 内部 `authorize()`）、拖放（`fs_authorize_dropped_paths` → `authorize()`，:998-1019）、`read_openable_text_file` 打开成功后 `authorize`（`shell/file_open.rs:459-461`）。**没有「整盘授权」或持久化授权**：重启即清空。
- 调用限制：所有 `fs_*` 读写命令都经 `validate_path`（:104-111，未授权→`AppError::Permission("path not authorized, must be selected via dialog: …")`）；`tool_execute`/`tool_execute_stream` 对 `file_path` 另走 `ensure_file_path_authorized`（`commands/tool.rs:67-82`），错误文案「…or drop」。
- GPUI 等价：结构化 `PathRoot { exact: Vec<PathBuf>, roots: Vec<PathBuf> }` + 同一套 `starts_with` 语义；**不要**顺手加 `canonicalize`（语义会变，且 Tauri 侧未做）。拖放授权同样必须按「用户显式动作」触发，禁止 UI 任意路径直接 `authorize`。

### 6.2 fs_* 行为矩阵（按能力分组）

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

### 6.3 GPUI 映射

| Tauri 能力 | GPUI 方案 | 备注 |
| --- | --- | --- |
| 打开/保存对话框（7 条） | `rfd` 异步 API（`AsyncFileDialog`/`AsyncMessageDialog`），`cx.spawn` 里 await | 过滤表、默认文件名、`set_file_name` 语义照搬；取消→`None`。Windows 上 rfd 需要 STA/COM 初始化（待验证） |
| 文件监听 | `notify`（推荐 `notify-debouncer-full`）在独立线程 → `async_channel` → `AppEvent::FsExternalChange` | 语义「全量替换订阅集合 + 每路径前缀授权」照搬；不防抖的话编辑器会被自身保存触发 |
| 大文件流式读取 | 自研：`media/large_file.rs` 逻辑原样下沉 + 独立线程 + `CancellationToken`，进度经事件通道 | 不要在 UI 线程做行索引；4MB 窗口 + 锚点式偏移保留 |
| 文本编码 | 原样下沉 `text_encoding.rs` | 与前端状态栏编码 id 兼容（`utf-8`/`gb18030`/…） |
| 原子写/快照 | 原样下沉 `media/fs_write.rs` + `store/file_history.rs` | |
| PDF/Office 读取 | 下沉解析层，输出 DTO 不变 | M7 降级项另见 01c/01d 对应工具条目与 spec M7 定义 |
| reveal | Windows `explorer /select,`、macOS `open -R`、Linux `xdg-open` 目录（复用 `shell/fs_reveal.rs` 的平台分支） | 现实现已存在，只需去 Tauri 化 |

## 7. 事件与状态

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

## 8. 建议的 GPUI service 层

### 8.1 模块文件树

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

### 8.2 关键签名草案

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

### 8.3 线程模型

| 层 | 模型 |
| --- | --- |
| UI | GPUI 单线程（`Context<View>`）；所有 `Entity` 更新必须回 UI 线程（`this.update(cx, ..)`，待验证） |
| 服务 | `ToolService`/`FsService` 为 `Arc` 共享、内部 `parking_lot::RwLock`；无 Tauri `State`/`AppHandle` 参数，可单测 |
| 阻塞 IO | 大文件索引/搜索、PDF/Office 解析、PNG/GIF、URL 下载走 `cx.background_executor()`（或 `std::thread`+通道）；**禁止在 UI 线程做 >1ms 的文件操作** |
| 流式 | core 返回 `BoxStream<'static, Result<StreamEvent,ToolError>>` → 泵到 `async_channel`（容量 64，满则丢 Progress 保留 Chunk/Done）→ UI `cx.spawn` 消费 |
| 取消 | 沿用 `CancellationToken`；`fs_cancel_large_file_scan`/`tool_cancel` 与现状同语义；窗口关闭时统一 `cancel_all()` |
| 对话框 | `rfd::AsyncFileDialog` 在独立线程 + 回调；不在 UI 线程 `blocking_*`（Tauri 现状是 `blocking_pick_file`，GPUI 不能照搬） |

### 8.4 视图侧调用面（gpui 0.11，具体签名待验证）

service 层刻意不依赖 gpui 类型（`&self` + `Result`，可单测）；视图中按 GPUI 惯例接：

- 发起异步：`cx.spawn(async move |this, cx| { let r = svc.execute(..).await; this.update(cx, |this, cx| this.on_result(r, cx)).ok(); })` —— `AsyncApp`/`WeakEntity::update` 的确切形态待验证。
- 更新实体：`&mut Context<Self>` 上调用 `cx.notify()` 触发重绘；跨实体用 `cx.emit(...)` + `cx.subscribe(...)`（`EventEmitter` 在 0.11 的 trait 名与范待验证）。
- 阻塞任务：`cx.background_executor().spawn(async { ... }).await`；CPU 密集（PDF/PNG/大文件）用 `spawn_blocking` 等价物或独占线程，返回 `Task<T>`。

## 9. 风险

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
