# 第十二轮「Argus 同机对照 + 残余差异清零」实施计划

> 日期：2026-12-09 · 基线：`main` @ `1ccf89c`（第十一轮交付，v0.3.8）
> 口径（沿用第十轮）：布局 / 页面 / 功能以 Qraft Tauri+React 为准；组件工艺、
> 动效与运行时性能以本地 `D:\DevTools\project\Argus` 为工程基准。
> PDF / Office / Markdown 与 Monaco 高级能力维持 CAP-01..04，不在本轮范围。

## 0. 基线核对（T+0 实测）

| 项 | 读数 |
| --- | --- |
| `cargo test -p qraft-gpui` | 456 passed / 0 failed |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | exit 0 |
| `node scripts/check-gpui-tools.mjs` | 43 registered / 43 expected (3 cut) — OK |
| `node scripts/check-gpui-ledger.mjs --strict` | 1267 行通过（已实现 621 / 降级 385 / 砍掉 261） |
| `node scripts/gen-gpui-i18n.mjs --check` | 源哈希过期 → 已重新生成（2243 keys，键集不变） |
| `node scripts/gen-gpui-catalog.mjs --check` | 48 entries 一致 |
| release 便携包 | `dist/gpui-portable-v0.3.8/`（59.1 MB exe + README，2026-12-08） |

## 1. 目标与完成条件（Oracle）

**目标**：补齐「同机 Argus 对照」这一唯一缺失的量化证据；对壳层 / 页面 / 43 工具做
一轮全新的逐项审计并关闭其中真实可见差异；复跑全量门禁、冒烟与性能，交付可直接运行的
v0.3.8 GPUI 壳。

**完成条件（可客观检查）**：

1. `cd apps/desktop-tauri/src-tauri && cargo fmt --all -- --check` 退出码 0。
2. `cargo clippy -p qraft-gpui --all-targets -- -D warnings` 与 workspace
   `cargo clippy --all-targets -- -D warnings` 退出码 0。
3. `cargo test -p qraft-gpui`、`cargo test`（根包 + core + runtime）全绿。
4. `pnpm prettier --check`、`pnpm lint`、`pnpm typecheck`、`pnpm test`（全量）全绿。
5. `gen-gpui-i18n --check`、`gen-gpui-catalog --check`、`gen-gpui-about --check`、
   `check-gpui-tools` 43/43、`check-gpui-ledger --strict` 通过。
6. release 构建 + `scripts/gpui-smoke.ps1` 43 工具冒烟 `TOTAL 43 FAIL 0` 连续两轮。
7. `scripts/gpui-perf.ps1` 首帧中位数 ≤ 550 ms、RSS ≤ 100 MB、空闲 CPU ≤ 1.0%。
8. **新增**：同机 Argus 对照读数（external / RSS / idle CPU）与 qraft 同口径并列，
   qraft 不劣于 Argus 的 110%（任一指标超限须给出原因或修复）。
9. 文档：本计划 + `22-round12-verification.md` + 台账状态同步；
   差异登记表更新（关闭项标注证据，未关闭项给出原因）。

## 2. 阶段拆解与时间节点

时间以本轮开工为 T+0；每个阶段结束提交一次 Conventional Commit 并直接落在 `main`。

| 阶段 | 时间节点 | 交付物 | 验收标准 |
| ---- | -------- | ------ | -------- |
| P0 基线与计划 | T+0 – T+0.5h | 本计划；基线四条命令输出；i18n 生成物刷新 | §0 表全部实测；提交 `docs(gpui): 第十二轮计划与基线` |
| P1 Argus 对照 | T+0.5 – T+1.5h | `scripts/gpui-argus-perf.ps1`（同口径）、三轮 Argus 读数、qraft 三轮复测 | 两程序同机、同轮数、同 IdleSeconds；结果入 `evidence/performance-gpui.md`；提交 `test(gpui): 同机 Argus 性能对照` |
| P2 壳层/页面审计 | T+1.5 – T+3h | 三组只读审计结论（壳层+页面、工具批 A、工具批 B），逐项 `file:line` | 只报**当前代码仍存在**的差异；已登记项单独标注 |
| P3 差异修复 | T+3 – T+6h | 修复批次一（壳层/页面）、批次二（工具 A）、批次三（工具 B） | 每批修复有测试/截图证据；每批一次提交 |
| P4 性能与启动复测 | T+6 – T+7h | release 构建、3 轮 perf、Argus 对照复跑 | Oracle 7/8 满足；无明显回退 |
| P5 全量门禁与交付 | T+7 – T+9h | fmt/clippy/test/pnpm/codegen/ledger、冒烟 ×2、便携包、验收文档 | §1 的 9 条全部满足；`git status` 干净 |

## 3. P1 同机 Argus 对照方案

- **同口径**：外部可见时间（轮询 `MainWindowHandle`）、可见后 8s 的 `WorkingSet64`、
  随后 10s 的单核 CPU 百分比；各 3 轮取中位数。qraft 的 first-frame trace 另列，
  不与 Argus 的 external 混比。
- **隔离**：Argus 以 `--identifier dev.argus.taskmanager.perfprobe` 启动，不写用户正式配置；
  qraft 以 `QRAFT_GPUI_PREFS=%TEMP%\qraft-gpui-perf-prefs.json` 启动。
  两程序均先清理同名进程。
- **公平性**：同一静默窗口、同一电源计划、同一 DPI；若某轮含首次 Defender 扫描
  （新 exe 首次运行）则标注并排除出中位数。
- **产出**：`evidence/performance-gpui.md` 增加「§ Argus 同机对照」表，包含
  程序 / 版本 / exe 大小 / external 中位 / RSS 中位 / 空闲 CPU 中位 / 比值。

## 4. P2/P3 审计与修复范围

### 4.1 壳层与页面

标题栏（品牌/菜单/popout/窗控）、侧栏（搜索/固定编辑器/收藏/分类/折叠/右键）、
欢迎页、历史页、扩展页、设置 5 分区、关于 4 分区、命令面板、全局搜索、
剪贴板检测条、Toast、popout 窗口。

### 4.2 工具批 A（编码 / 格式化 / 测试族）

base64、gzip、html、jwt、json formatter/minifier/repair/array-table、sql、xml、yaml、
toml、xsd、regex、text_compare、duplicate_detector、list_comparer、json_csv、
ip_parser、ipv4、timestamp、cron、hash、hmac、public_key、certificate。

### 4.3 工具批 B（生成 / 图形 / 文本 / 转换族）

uuid、ulid、nanoid、password、otp、lorem、aes、basic_auth、qrcode、color_converter、
color_blindness、image_converter、png_compressor、image_metadata、video_to_gif、
number_base、text_processor、text_editor、folder_analyzer。

### 4.4 判定规则

- 以 TSX 当前实现为唯一基准；只修「用户可见且当前 GPUI 缺失」的项。
- 已登记 CAP-01..04 / DIFF-11-01..04 不重复计数；本轮能关则关，关不了写明原因。
- 不引入新浮层框架、不 vendored 组件库、不扩大依赖面。
- 每项修复必须带可回归断言（纯逻辑单测 / 无头视图断言）；纯视觉项留 release 截图证据。

## 5. 风险与边界

- **Argus 首启向导**：以 `--identifier` 新档案启动可能显示首次运行界面，external 时间
  仍可同口径比较；文中注明。
- **Argus 资源占用口径**：任务管理器有采样线程，空闲 CPU 可能高于 qraft；对照目的是
  证明 qraft 不劣于参考实现，不追求数值相同。
- **CAP-01..04 不变**：PDF / Office / Markdown / Monaco 高级能力仍由 Tauri 壳提供。
- **无头 CI 不可验证项**：a11y 完整树、真实 IME、拖拽手感继续登记为人工验收项。
