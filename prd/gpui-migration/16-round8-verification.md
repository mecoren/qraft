# 第八轮「完全交付」验收（2026-12-08）

> 计划：`13-round8-completion-plan.md`。基线：`main` @ `e81edde`（第八轮计划）。
> 口径不变：布局 / 页面 / 功能以 Qraft Tauri 为准；组件工艺、动效、性能范式以 Argus 为基准。
> 43 工具 + 4 页面 + 浮层；PDF / Office / Markdown 与 Monaco 多光标等维持 CAP 决策。

## 1. 本轮提交

| 提交 | 内容 |
| ---- | ---- |
| `929498c` | popout 独立窗口占位提示与工具证据钩子 |
| `e81edde` | 第八轮完全交付实施计划 |
| `bf91178` | 动效与交互节奏对齐 Argus（Toast / 浮层出入场 / 常量收口） |
| `34137c1` | PNG 批量压缩队列与参数对齐 |
| `605bd69` | 第六轮审计修正（空态 / 配置区 / 实时重算 / 密钥遮罩） |
| `0f5365c` | OxiPNG 文档标记修正 |

（并行批次：`6a18608` 第七轮 UI 审计与验收记录、`dfdd110` 启动埋点落文件与动效 lint 收尾
由同一工作区并行完成并已入库。）

## 2. 落地内容

### 2.1 动效

- Toast：250ms ease-out 滑入淡入、2.5s 停留、167ms 滑出淡出；悬停冻结剩余停留时间，
  离开后按剩余时间续计时；连续 Toast 纵向堆叠；`reduce_motion` 直接终态。
- 浮层：遮罩独立 167ms 淡入淡出；面板 83ms 淡入 / 100ms 淡出；关闭先保留退场画面，
  100ms 后清槽位；退场期间 Esc / 点击不再触发二次关闭。
- 时长常量集中 `ui/motion.rs`（遮罩 / 面板 / Toast / 侧栏），Tooltip 使用 gpui-base 默认 500ms。
- 面板 96%→100% 缩放因 GPUI Kit 0.11 无绘制期 transform API 无法在不回流前提下实现，
  以淡入替代并登记（升级 0.12 后补）。

### 2.2 PNG 批量队列

- 多文件（≥2）入队；单文件仍走原对比预览；队列去重、逐项状态（待处理 / 完成 / 失败）。
- 参数对齐 Tauri：OxiPNG 1/2/4/6 四档、有损 64/128/192/255 四档 + Floyd 抖动。
- 批量压缩（串行后台）、全部下载（选目录）、清空、汇总（完成数 / 累计节省）；
  单项下载沿用 `.min.png` / `.q.png` 命名。
- 5 项纯函数 / 参数映射测试。

### 2.3 UI 审计修正

明细见 `15-round8-ui-audit.md`：14 项 P1 全部关闭（空态高度链 4 项、QR 模式分栏、
时间戳重复输入与结构化结果、TOML/XML/YAML 配置区、JWT 空态与弹性分栏、Lorem 实时生成、
NanoID 分栏与非法字母表、进制自动重算），P2 修复 8 项，登记 15 项。

### 2.4 密钥遮罩

AES 口令 / 原始密钥、Basic Auth 密码、HMAC secret 统一 `InputState::masked(true)`；
AES 按「口令派生 / 原始密钥」切换 placeholder 与 captionHint。

## 3. 验证

| 项 | 结果 |
| --- | --- |
| `cargo fmt --check` | 通过 |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| workspace `cargo clippy --all-targets -- -D warnings` | 通过（仅依赖未使用提示） |
| `cargo test -p qraft-gpui` | 441 passed / 0 failed |
| `cargo test`（根包 + core + runtime） | 根包 lib 85 / core 261 / runtime 82，全绿 |
| `pnpm lint` | 0 error（159 既有 warning） |
| `pnpm typecheck` | 通过 |
| `pnpm prettier --check "src/**/*.{ts,tsx,css}"` | 通过 |
| `pnpm test`（全量） | 190 文件 / 2217 用例通过 |
| `gen-gpui-{theme,i18n,about,catalog} --check` | 一致（i18n 2198 keys） |
| `check-gpui-tools.mjs` | 43 registered / 43 expected（3 cut）— OK |
| `check-gpui-ledger.mjs --strict` | 通过 |
| 43 工具 release 冒烟 | `TOTAL 43 FAIL 0` ×2 |

## 4. 性能（release，2026-12-08）

环境：Windows 11 x64，1536×1080 逻辑视口，release（thin LTO + strip）。
脚本：`ProcessStartInfo` 注入 `QRAFT_GPUI_STARTUP_TRACE=1` +
`QRAFT_GPUI_STARTUP_TRACE_FILE`，20ms 轮询 `MainWindowHandle`；可见后 8s 读 RSS，
再 10s 读 CPU。

| 轮次 | 外部可见 | app-init | first-frame | window-open | RSS | 空闲 CPU |
| ---- | -------- | -------- | ----------- | ----------- | --- | -------- |
| 1 | 474 ms | 377 ms | 461 ms | 478 ms | 66.4 MB | 1.41% |
| 2 | 540 ms | 393 ms | 490 ms | 512 ms | 66.4 MB | 1.56% |
| 3 | 529 ms | 409 ms | 492 ms | 513 ms | 66.2 MB | 1.88% |

- 首帧中位数 **490 ms**（目标 ≤550 ms）✓
- 空闲 RSS **66.2–66.4 MB**（目标 ≤100 MB）✓
- 空闲 CPU **1.41–1.88%**（目标 ≤1.0%）✗ —— 未达标，登记为已知差距。
  并行批次同机读数 1.56%（`%TEMP%/qraft-perf-final.txt`），可复现。
- 已排除指标口径问题：进程按启动 PID 采样、排除首次 8s 启动尾流；侧栏过渡动画只在
  切换时挂载。下一轮入口：GPUI 空闲重绘调度（Mica / 标题栏）与剪贴板 1.5s 轮询的
  `GetClipboardSequenceNumber` 门控。

## 5. 门禁补充读数

- workspace `cargo clippy --all-targets -- -D warnings`：通过（仅有 `qraft` manifest
  未使用依赖提示，非错误）。
- `cargo test`（根包 + `qraft-core` + `qraft-runtime`）：根包 lib 85、core 261、
  runtime 82，全部通过；集成测试 0 失败。
- 全量 `pnpm test`：190 文件 / 2217 用例通过（257s）。
- 若 CI 与本地读数冲突，以 CI 为准并回填本节。

## 6. 交付物

- 便携包 `dist/gpui-portable-v0.3.8.zip`（exe + README + VERSION）。
- 审计表 `15-round8-ui-audit.md`；计划 `13-round8-completion-plan.md`。
- 证据截图沿用 `evidence/r7-audit-release/`（本地留存，不入库）。

## 7. 已知差异（本轮新增 / 延续）

1. 面板缩放入场：GPUI Kit 0.11 无绘制期 transform，仅淡入（升级 0.12 处理）。
2. 空闲 CPU 1.4–1.9%，高于 1.0% 目标（见 §4）。
3. 15 项 P2 UI 差异登记在 `15-round8-ui-audit.md` §3。
4. CAP-02/03/04（PDF / Office / Markdown）与 CAP-01（Monaco 多光标等）决策不变。
