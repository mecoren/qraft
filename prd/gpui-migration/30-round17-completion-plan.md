# 第十七轮完成计划（上一轮边界清零：壳层 / 输入 / 工具 / 图片后台）

> 基线：`main` @ `bde9ff9`（484 GPUI 测试全绿、43/43 工具冒烟、台账严格通过）。
> 口径：**布局与功能以 Qraft Tauri+React 为基准；组件工艺与运行时性能以 Argus 为基准**。Argus 是任务管理器，不复刻其页面内容，只复刻其 GPUI 工程范式。
> 输入：`29-round16-verification.md` §3「仍存边界」15 项 + 2026-12-10 四路只读审计。
> 交付形态：`main` 分支可运行代码；每个大阶段一笔提交；最终门禁与 43 工具冒烟两轮。

## 0. 本轮目标与完成定义

**目标**：关闭第十六轮书面登记的 15 项边界，使 GPUI 壳在更新流程、输入法、列表滚动、图片处理、设置持久化、页面动效与工具细节上与 Tauri 基准一致，并保持 Argus 级性能读数。

**完成定义（Oracle，缺一不可）**：

1. `cargo fmt --all -- --check`、`cargo clippy -p qraft-gpui --all-targets -- -D warnings` 退出码 0。
2. `cargo test -p qraft-gpui` 全绿（≥484 + 本轮新增用例）。
3. `cargo test -p qraft -p qraft-core -p qraft-runtime --locked` 全绿。
4. `pnpm test` 全量、`pnpm typecheck`、`pnpm lint`、`pnpm exec prettier --check .` 全绿。
5. 生成物 `--check`（theme/i18n/catalog/about/search/regex）一致；`check-gpui-tools` 43/43；`check-gpui-ledger --strict` 通过。
6. release 重建后 `gpui-smoke.ps1` 连续两轮 `TOTAL 43 FAIL 0`。
7. `gpui-perf.ps1 -Rounds 3`（系统空闲）：first-frame ≤550ms、RSS ≤100MB、空闲 CPU ≤1%。
8. 本轮 §1 的每一行都有代码、测试/核对证据；无 TODO、无占位文案、无“下一轮再做”的静默降级。
9. `30-round17-verification.md` 与 `.goal-loop-ledger.md` 记录证据；各阶段提交入 `main`。

## 1. 本轮真实差距（审计定位）

### 1.1 壳层 / 更新 / 输入 / 动效

| # | 差距 | 基准 | 现状（file:line） |
| - | ---- | ---- | ----------------- |
| S1 | 更新流程是 About 内联卡片，无模态、无进度条、下载中不锁关闭 | `UpdateSection.tsx:48-110`、`useUpdateCheck.ts:60-121` | `ui/about.rs:104-247`；`ui/shell.rs:3491-3540` |
| S2 | 下载无 `Content-Length` 流式进度，整体读入内存后验签 | `crates/qraft-tauri/src/commands/app.rs:315-334` 广播百分比 | `boot/updater.rs:59-86` |
| S3 | IME 合成期间全局快捷键仍可触发 | Argus `type_search.rs` 合成守卫 | 无守卫；`state/actions.rs:77+` |
| S4 | 页面切换为状态直切，无 250ms 位移/淡入 | Argus `widgets.rs:1812-1853` | `ui/shell.rs:4081-4104` |
| S5 | `tool_views` 无上限，图片缓冲常驻 | Argus 有界图标缓存 | `ui/shell.rs:493-494,1462-1476` |
| S6 | 命令面板方向键选中项不滚动到可见 | Argus 表格选中自动滚动 | `ui/overlays.rs:240-467` |
| S7 | 设置首次打开同步枚举全部字体 | Tauri 下拉打开时懒加载 `SettingsPanel.tsx:316-333` | `ui/shell.rs:3697-3716` |
| S8 | 偏好每次点击同步写盘 | Argus `prefs.rs:103-127` 后台写 | `state/prefs.rs:161-172`；15 处调用 |
| S9 | 拖放区无 drag-over 高亮 | `PngCompressor.tsx:448`、`Base64Codec.tsx:221-227` | 10 个 dropzone 静态样式 |
| S10 | 图片背景无取色器，仅 hex 输入 + 色块 | `ImageConverter.tsx:477` 原生 color input | `ui/tools/image_converter.rs:1289-1310` |

### 1.2 工具细节

| # | 差距 | 基准 | 现状 |
| - | ---- | ---- | ---- |
| T1 | 字节格式化 10 份实现口径不一（截断/精度/单位） | `apps/desktop-tauri/src/lib/file-utils.ts:99-111` | 10 处 `format_bytes`/`human_bytes` |
| T2 | TOML 错误只展示原文，不可点击跳转 | `TomlFormatter.tsx:152-176` offset → 行列 + 跳转 | `ui/tools/toml_formatter.rs:392-398` |
| T3 | JSON 树行无右键菜单（复制路径/值、展开/收起） | `JsonFormatter.tsx:1314-1352` | `ui/tools/json_formatter.rs:3964+` 仅左键 |
| T4 | 正则自定义模板删除无确认 | `RegexTester.tsx` 删除二次确认 | `ui/tools/regex_tester.rs` 直接删除 |
| T5 | 时间戳结果头缺输入字节 / 耗时 meta | `TimestampConverter.tsx:346-353` | `ui/tools/timestamp_converter.rs:440-540` 无 meta |
| T6 | cron 描述对部分合法表达式回退 `desc_custom` | cronstrue 全语法覆盖 | `ui/tools/cron_parser.rs:612-900` |

### 1.3 图片单图路径（Argus 性能红线）

| # | 差距 | 现状 |
| - | ---- | ---- |
| P1 | 图片转换器读文件 / 解码 / 缩放 / 编码 / 预览全在 UI 线程 | `image_converter.rs:462-580,1491-1497` |
| P2 | PNG 压缩器读文件 / 解码 / 输出解码预览在 UI 线程（仅压缩核心后台） | `png_compressor.rs:245-313,343-354` |
| P3 | 图片元数据读文件 / 解析 / 预览解码全在 UI 线程 | `image_metadata.rs:76-116` |

## 2. 阶段拆解、交付标准与时间节点

> 时间节点是排期锚点（从开工计），不是承诺；门禁不过则顺延，不以“到点”为由降级。

### P0 计划与基线（T+0.5h）

- 本文件入库；记录 484 测试基线；确认工作区干净。
- 交付：计划提交 `docs(gpui): 第十七轮实施计划`。

### P1 更新模态 + IME + 页面动效 + 视图 LRU（T+4h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P1-1 | `boot/updater.rs`：按块下载、读 `Content-Length`、回调 `(downloaded,total)`；保留磁盘/验签/安装顺序 | 无进度回调时行为等价；百分比单调 0→100；缺失长度时不确定态 | 新增进度换算单测；验签正/负向量仍绿 |
| P1-2 | `ui/shell.rs`：`update_progress`、`update_dialog` 状态；检查到新版本自动开模态；安装成功后退出、失败回填错误 | 下载中按钮禁用、Esc/点遮罩/关闭被拦截；失败可重试 | 壳层单测：安装中不可关闭、进度更新 |
| P1-3 | `ui/overlays.rs` + `ui/about.rs`：About 之上全窗模态（遮罩 + 居中卡 + 进度条 + 三按钮），移除内联卡 | 视觉与 Tauri `UpdateSection` 同构；About 仍作为底层可见 | 截图核对；`about-panel` 仍可达 |
| P1-4 | IME：`platform.rs` 用 `ImmGetCompositionStringW` 判断合成态；`main.rs` 注册 `intercept_keystrokes`，合成期间阻止 action 分发 | 拼音输入期间 Ctrl+K/Ctrl+B/工具快捷键不触发；合成结束恢复 | 纯函数单测 + 手动拼音核对 |
| P1-5 | 页面动效：`motion::PAGE_TRANSITION` 250ms；`page_epoch` + Content 区淡入/6px 位移；`reduce_motion` 落终态 | 切欢迎/工具/历史/扩展有过渡；不包 Settings/About | 壳层单测：epoch 递增、reduce_motion 不建动画 |
| P1-6 | `tool_views` LRU：容量 8，pin 当前工具 / popout / `text_editor` | 超过容量后淘汰最久未用；编辑器 Tab 与全局搜索不受影响 | 单测：切换保活、超限淘汰、popout pin |

### P2 列表 / 拖放 / 字体 / 取色器（T+7h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P2-1 | 命令面板选中滚动：维护“逻辑行 → 子元素索引”映射，方向键后 `palette_scroll.scroll_to_item` | 上下键始终可见；跨分组（剪贴板/工具/动作）索引正确 | 映射纯函数单测 |
| P2-2 | 拖放高亮：`config::drop_active(cx)`（`has_active_drag`）驱动 10 个 dropzone 的 primary 边框/5% 底色 | 文件拖入窗口即高亮；离开/放下恢复 | 壳层/工具无头断言 + 真机拖放 |
| P2-3 | 字体：设置打开不再枚举；字体下拉首次打开时加载并缓存；等宽列表按 Tauri 关键词评分排序 | 设置打开无字体枚举调用；下拉可用 | 单测排序；计时核对 |
| P2-4 | 偏好：`save_async` 后台线程 + 唯一临时文件；退出路径仍同步 flush | 连续切换收藏/侧栏无同步写盘；异常退出不损坏 JSON | 单测异步落盘；旧同步测试保留 |
| P2-5 | 图片背景取色器：`ColorPickerState` + hex 输入 + 预设三者互同步 | 取色即转换；JPEG/关闭背景时禁用 | 单测互同步；截图 |

### P3 工具细节（T+10h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P3-1 | 字节格式化统一到 `logic/units.rs::human_bytes`，口径同 `file-utils.ts`（<1024 B；KB/MB/GB/TB；≥100 取整） | 10 处替换；边界 0/1023/1024/100KB/100MB 一致 | 新增边界单测；全量 GPUI 测试 |
| P3-2 | TOML 错误 chip：解析 `[offset=N] Lx:Cy`，点击 `set_cursor_position` + 聚焦 + 滚动 | 点击后光标在错误行列；无 offset 时只展示 | 解析单测 + 无头定位 |
| P3-3 | JSON 树右键：复制路径 / 复制值 / 展开或收起子树，与现有 `ContextMenuExt` 一致 | 右键菜单可开、Esc 可关；剪贴板 Toast | 无头菜单测试 |
| P3-4 | 正则模板删除确认：复用既有确认流；取消不删、确认才删 | 删除前必确认；模板列表与持久化一致 | 单测状态机 |
| P3-5 | 时间戳结果头 meta：输入字节 + 耗时（复用 `human_bytes`） | 与 Tauri 标题栏同排版 | 渲染断言 |
| P3-6 | cron 描述：补齐逗号列表 / 范围 / 步长混合与月-日约束的常见组合；无法描述仍回退原文 | 预设与常见表达式不再落 `desc_custom` | 描述表驱动单测 |

### P4 图片单图后台化（T+14h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P4-1 | 转换器：`load_path` 读/解码/预览 → 后台；`schedule_convert` 防抖后整段后台；`save` 写盘后台；generation 丢弃过期结果 | 打开 30MP 图不阻塞帧；连续改参数只应用最后一次 | 单测 generation；真机拖动滑杆无卡顿 |
| P4-2 | PNG：读/解码/预览 → 后台；压缩输出解码/预览 → 后台；保存写盘后台 | 大 PNG 加载期间窗口可交互 | 单测 stale 丢弃；真机 |
| P4-3 | 元数据：读文件/解析/预览 → 后台；剪贴板路径同样后台 | 大图解析不冻结 | 真机核对 |
| P4-4 | 取消与生命周期：视图切换/关闭时替换 Task 即取消；不残留孤儿子任务 | 连续快速拖入 5 张不崩、不串图 | 无头/真机压力核对 |

### P5 门禁与交付（T+16h）

- fmt / clippy / GPUI 全量 / workspace / pnpm 四项 / 生成物 / 台账 / 43 冒烟 ×2 / 性能三轮 / 便携包。
- `30-round17-verification.md` + ledger 收尾提交。

## 3. 边界与风险

- **Argus 复刻范围**：只复刻 GPUI 工程范式（模态、后台任务、IME、列表滚动、动效、字体/偏好写盘、帧调度），不带入任务管理器页面与数据模型；Qraft 的功能与布局仍以 Tauri 为唯一基准。
- **更新安装方式**：GPUI 仅支持 NSIS/便携自动更新；MSI/DMG/DEB 的手动分流仍由 Tauri 壳提供，本轮不为 GPUI 新增安装器形态。
- **cron 描述**：以常见表达式全覆盖为目标；完整 cronstrue 语义（含 `#`、`L`、`W` 等扩展）仍以 `desc_custom` 回退，不引入新依赖。
- **图片纹理**：GPUI `RenderImage` 仍须在 UI 线程创建；后台只负责 RGBA/字节，纹理上传保持主线程且限制尺寸。
- **截图证据**：只留本地 `prd/gpui-migration/evidence/*.png`（已 gitignore），仓库只提交文字验收记录。
- **风险**：更新模态与单槽浮层叠加、图片 generation 竞态、LRU 误逐 popout/编辑器，均需专项单测；若 Argus 审计给出更简路径，按更简路径实现并回填本计划。

## 4. 提交切分

1. `docs(gpui): 第十七轮实施计划`
2. `feat(gpui): 更新模态与进度、IME 守卫、页面动效、视图 LRU`
3. `feat(gpui): 命令面板滚动、拖放高亮、字体懒加载、偏好异步写、取色器`
4. `refactor(gpui): 统一字节格式化并补齐 TOML/JSON/时间戳/正则/cron 细节`
5. `perf(gpui): 图片单图路径移出 UI 线程`
6. `docs(gpui): 第十七轮验收记录（测试/冒烟/性能）`
