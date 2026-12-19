# Qraft GPUI 第八轮「完全交付」实施计划（v8.0）

> 日期：2026-12-08 · 基线：`main` @ `e808b7a`（第七轮 R7-1～R7-5 已落库，R7-6/R7-7 未收口）
> 口径：布局 / 页面 / 功能以 Qraft Tauri 壳为准；组件工艺、动效时长、交互质感、
> 运行时性能范式以本地 Argus（GPUI 原生壳）为唯一参照。
> PDF / Office / Markdown 维持 CAP-02/03/04 砍掉入口；Monaco 多光标 / 折叠 / Minimap / LSP
> 维持 CAP-01 已知限制；不新增 toolId，不改已发布数据契约。

本轮把第七轮未收口的两段（R7-6 UI 偏差审计、R7-7 性能与最终门禁）与第七轮遗留的
PNG 批量队列合并为一次完整交付，使 GPUI 壳达到「可直接日常使用」的成熟度。

---

## 1. 完成定义（Oracle，可客观检查）

| # | 判据 | 验证方式 |
| - | ---- | -------- |
| O1 | 质量门禁全绿：`cargo fmt --check`、`cargo clippy -p qraft-gpui --all-targets -- -D warnings`、workspace clippy、`cargo test -p qraft-gpui`、`cargo test -p qraft-core -p qraft-runtime`、根包 `cargo test`、`pnpm lint`、`pnpm typecheck`、全量 `pnpm test` | 每条命令退出码 0，测试计数写入验收文档 |
| O2 | 生成物一致：`gen-gpui-{theme,i18n,about,catalog} --check`、`check-gpui-tools` 43/43、`check-gpui-ledger --strict` | 脚本输出 |
| O3 | 动效对齐：Toast 250ms 入场 / 2.5s 停留 / 167ms 退场、遮罩 167ms、浮层面板 83ms 淡入 / 100ms 淡出、菜单 167ms、Tooltip 500ms；`reduce_motion` 全部直落、无常驻计时器 | 无头测试 + 实测截图 |
| O4 | UI 偏差审计：43 工具 + 4 页面 + 4 浮层逐项核对；P0/P1 全部关闭，P2 登记或修复 | `14-round8-ui-audit.md` 审计表无「待修」 |
| O5 | PNG 批量队列：≥2 文件入队、逐项状态（待处理/处理中/完成/失败）、统一参数、批量压缩/清空/下载、汇总；单文件路径不回归 | 单测 + UI 实测 |
| O6 | 性能（release，本机 175% DPI）：启动内部首帧 3 轮中位数 ≤ 550ms；空闲 RSS ≤ 100MB；10s 空闲 CPU ≤ 1.0%；43 工具冒烟 `TOTAL 43 FAIL 0` ×2 | 实测记录 + 冒烟脚本 |
| O7 | 交付物：release 便携包重建（exe + README + VERSION）、验收文档 `14-round8-verification.md` + 审计表落库 | 产物路径 + `--check` |
| O8 | 全部改动提交 `main`（每阶段一次提交），`git status` 干净 | `git log` / `git status` |

---

## 2. 阶段、节点与时间

> 时间自 2026-12-08 起估算；每阶段一次独立提交，阶段内红即修，不把红留到下一阶段。
> 用户已明确要求直接进 `main`，不逐步请示。

### R8-0 基线与在途收尾（D1 上午，0.5 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 0-1 | 在途 WIP 收尾：popout 验证钩子（`QRAFT_GPUI_POPOUT`）去调试输出、独立窗口占位提示；样本预填钩子（证书 / 图片 / XSD）保留 | 无 `eprintln!` 调试残留，钩子只在显式环境变量下生效 | `rg "eprintln!\|dbg!"` 无命中 |
| 0-2 | 基线记录：GPUI 测试数、clippy、fmt、43/43、生成物 | 数据写入本文件 §6 | 命令输出 |
| 0-3 | 计划提交 | `docs(plans): 第八轮完全交付实施计划` | `git log` |

### R8-1 动效与交互质地对齐 Argus（D1 下午–D2 上午，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 1-1 | Toast 生命周期：250ms 滑入淡入、2.5s 停留、167ms 滑出淡出；悬停暂停消失计时；连续 Toast 纵向堆叠 | 与 Argus `Toast` 行为一致；`reduce_motion` 直接终态 | 无头测试（状态机）+ 截图 |
| 1-2 | 浮层（设置 / 关于 / 命令面板 / 搜索）：遮罩 167ms 淡入淡出；面板 83ms 淡入 / 100ms 淡出；退场期间保留内容，动画结束再清槽位 | 关闭不再瞬断；Esc / 遮罩点击 / 关闭按钮同路径 | 无头测试 + 截图 |
| 1-3 | Tooltip：500ms 悬浮延迟、167ms 淡入；配置行 captionHint 与标题栏按钮统一 | 与 Argus Tooltip 节奏一致 | 源码核对 + 实测 |
| 1-4 | 动效统一收口：时长常量集中在 `ui/motion.rs`；`reduce_motion` 全路径短路；无 `Animation::new` 魔法数字散落 | 常量单点、审计可 grep | `rg "from_millis\(1[05]0\|2[05]0\|500\)"` 口径 |
| 1-5 | 提交 | `feat(gpui): 动效与交互节奏对齐 Argus` | fmt/clippy/test |

### R8-2 PNG 批量队列（D2，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 2-1 | 队列模型：多文件（≥2）入队、去重、逐项状态（待处理 / 处理中 / 完成 / 失败）、错误信息 | 与 Tauri `image-batch` 同语义 | 单测 |
| 2-2 | 统一参数：OxiPNG 1/2/4/6 等级 + 有损 64/128/192/255 四档 + Floyd 抖动；参数变更只影响未开始项 | 与 `media/png.rs` 参数一致 | 单测 |
| 2-3 | 批量操作：全部压缩、逐项压缩、清空已完成、下载全部（目录选择）、汇总（原大小 / 压缩后 / 节省率） | 状态与计数实时同步 | 单测 + UI |
| 2-4 | 单文件路径回归：单文件选择仍走原流程，不与队列冲突 | 原有用例全绿 | 单测 |
| 2-5 | 提交 | `feat(gpui): PNG 批量压缩队列` | fmt/clippy/test |

### R8-3 UI 偏差审计与修正（D3，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 3-1 | 43 工具三组并行审计（配置区 / 分栏 / 结果面板三层 / 空态双向居中 / 分段控件 / 高度链） | 审计表逐项「一致 / 已修 / 已登记差异」 | `14-round8-ui-audit.md` |
| 3-2 | 壳层页面审计：标题栏、侧栏、欢迎、历史、扩展、设置、关于、搜索、命令面板 | 同上 | 截图 |
| 3-3 | 修正全部 P0/P1；P2 能修则修，不能修登记原因 | 审计表无「待修」P0/P1 | fmt/clippy/test |
| 3-4 | 提交 | `fix(gpui): UI 偏差审计修正` | fmt/clippy/test |

### R8-4 性能与运行时成熟度（D4，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 4-1 | 启动埋点复测（logging / args / data-dir / single-instance / app-init / first-frame / window-open），定位首帧热点 | 各阶段毫秒写入证据 | `QRAFT_GPUI_STARTUP_TRACE=1` |
| 4-2 | 首帧优化：字体枚举延迟、同步 IO、首屏构建裁剪；每项优化有对照读数 | 内部首帧中位数 ≤ 550ms | 3 轮实测 |
| 4-3 | 资源占用：空闲 RSS ≤ 100MB、10s 空闲 CPU ≤ 1.0%；大文件只读视图 / 长列表复测 | 达 O6 指标 | PowerShell 采样 |
| 4-4 | 43 工具 release 冒烟 ×2 | `TOTAL 43 FAIL 0` | 冒烟脚本 |
| 4-5 | 提交 | `perf(gpui): 首帧与运行时空闲优化` | 读数对比 |

### R8-5 最终门禁与交付（D5，1 天）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| 5-1 | 全量门禁 O1/O2 | 全绿 | 命令输出 |
| 5-2 | 验收文档 `14-round8-verification.md` + 审计表 + 性能证据 | 文档落库 | 人工核对 |
| 5-3 | 便携包重建 `dist/gpui-portable-v<ver>.zip` | 可解压运行 | `--check` |
| 5-4 | 最终提交 | `docs(gpui): 第八轮验收与性能证据` | `git status` 干净 |

---

## 3. 统一技术规格

- **动效**：只动透明度 / 位移 / 宽度；入场 250ms（Toast）/ 167ms（遮罩）/ 83ms（面板淡入），
  退场 167ms（Toast）/ 100ms（面板淡出）；`reduce_motion` 直接终态；不引入常驻计时器。
  GPUI Kit 0.11 无 `LiveTransformValue`，面板缩放（96%→100%）无法在不回流的前提下实现，
  本轮以「淡入 + 保留布局」替代并在审计表登记；升级 0.12 时再补齐。
- **配置区**：`ConfigSection + ConfigRow` caption 微标签模式；控件紧凑（约 28px 高）；
  二选一方向 / 模式用分段控件，不用 `Switch` / 两项 `Select`。
- **主区**：输入→输出类横向分栏；缝两侧 `border_r` / `border_l`；结果面板三层（外壳 /
  26px 标题栏 / 滚动内容）；空态双向居中。
- **列表**：`uniform_list` 固定行高，渲染内不做 IO；长文本 `min_w_0 + truncate`。
- **持久化**：`config.json` / `tool_prefs.<slot>` 已发布结构不破坏；新字段 `serde(default)`。
- **i18n**：先改 `apps/desktop-tauri/src/i18n/locales/**` 与 catalog 字面量，再跑 `gen-gpui-i18n.mjs`；zh/en 同步。
- **依赖**：新增 Rust 依赖必须 Tauri-free、可离线编译、无 C 工具链。
- **提交**：每阶段一次，单行 Conventional Commits 中文描述。

---

## 4. 差距表（R8 输入）

> 来源：第七轮计划 §4 未收口项 + 本轮盘点；只列用户可见项。

| 区域 | 差距 | Tauri 基准 | GPUI 现状 | 本轮 |
| ---- | ---- | ---------- | --------- | ---- |
| 动效 | Toast 停留 2.5s / 退场 167ms / 悬停暂停；浮层退场动画；Tooltip 500ms | Argus `toasts.rs`、`presence.rs`、`widgets.rs` | Toast 3s 硬删、浮层退场瞬断、Tooltip 默认 | R8-1 |
| png_compressor | 批量队列（≥2 文件）、逐项状态、批量下载 | `PngCompressor.tsx`、`image-batch.ts` | 单文件流程 | R8-2 |
| 43 工具布局 | 配置区 caption / 分栏 / 结果面板三层 / 空态双向居中 / 分段控件 | AGENTS.md 布局契约 | 三组审计后确认 | R8-3 |
| 4 页面 + 4 浮层 | 标题栏、侧栏、欢迎、历史、扩展、设置、关于、搜索、命令面板 | Tauri 对应页面 | 需逐项截图核对 | R8-3 |
| 启动性能 | 首帧中位数 548–903ms；字体枚举同步开销 | — | 需优化到 ≤550ms 并稳定 | R8-4 |
| PDF / Office / Markdown | — | — | 砍掉（CAP-02/03/04） | 不做 |
| Monaco 多光标 / 折叠 / Minimap / LSP / view zone | — | — | 砍掉（CAP-01） | 不做 |
| 面板缩放动效 | 96%→100% 250ms | Argus `LiveTransformValue` | GPUI Kit 0.11 无该 API | 登记，升级 0.12 处理 |

---

## 5. 风险与对策

| 风险 | 对策 |
| ---- | ---- |
| 浮层退场动画引入状态机复杂度 | 只保留一个「退场中」槽位 + 定时清理；关闭副作用延迟到动画结束，期间输入被遮罩拦截 |
| Toast 悬停暂停与后台任务冲突 | 每 Toast 一个 epoch/代次；恢复时只续未完成计时 |
| PNG 批量压缩阻塞 UI | 复用 `ToolService` 后台执行；每项完成回主线程更新状态 |
| 审计范围过大 | 三组并行只读审计；主会话只修 P0/P1，P2 登记 |
| 启动优化误伤语义 | 先埋点后优化；每项优化有对照读数；不改变首屏内容 |
| 并行构建锁 | 子代理只读审计；编译串行 |

---

## 6. 基线数据（2026-12-08）

- `cargo test -p qraft-gpui`：403 passed（第七轮基线；本轮起点）。
- `cargo clippy -p qraft-gpui --all-targets -- -D warnings`：通过（第七轮基线）。
- 工具注册：43/43。
- 第七轮性能：启动内部首帧 548–903ms，RSS 62–78MB，空闲 CPU 0–4.5%。
- 在途未提交：popout 验证钩子、样本预填钩子、若干工具小修。

---

## 7. 验证命令

```bash
cd apps/desktop-tauri/src-tauri
cargo fmt --check
cargo clippy -p qraft-gpui --all-targets -- -D warnings
cargo clippy --all-targets -- -D warnings
cargo test -p qraft-gpui
cargo test -p qraft-core -p qraft-runtime
cargo test
cd ..
node scripts/gen-gpui-theme.mjs --check
node scripts/gen-gpui-i18n.mjs --check
node scripts/gen-gpui-about.mjs --check
node scripts/gen-gpui-catalog.mjs --check
node scripts/check-gpui-tools.mjs
node scripts/check-gpui-ledger.mjs --strict
pnpm lint && pnpm typecheck && pnpm test
CARGO_TARGET_DIR=C:/qraft-target cargo build -p qraft-gpui --release
```

## 8. 回退

- 回退单位是提交；Tauri 壳与 `apps/desktop-tauri/src/` 前端零改动。
- 动效常量集中于 `ui/motion.rs`，回退单文件即可恢复瞬断行为。
- 数据层只新增 GPUI 专属槽位，旧数据保持可读。
