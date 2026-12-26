# 第 74 轮：desktop-gpui 端到端三阶段交付计划（2026-12-27）

> 基线：`main` @ `c51c0dc2`（已同步 `origin/main`，含 NSH 第 70 轮提交与第 73 轮 GPUI 编辑器成果）
> 目标：在 `apps/desktop-gpui` 上按「功能对齐 → UI 优化 → 性能优化」三阶段关闭第 73 轮验收登记的真实遗留项，逐阶段独立提交并 `--no-ff` 合并 `main` 后推送 `origin/main`。
> 技术栈：crates.io 最新 `gpui-kit 1.1.0`（2026-12-21 发布）与 `gpui 0.3.0`（2026-12-09 发布），`gpui-fast 0.1.24` 后端锁版不变，无更新预发布版本。
> 参照：功能与页面布局以 `apps/desktop-tauri`（冻结参考壳，46 工具、能力台账）为唯一基准；编辑器工艺参照 `rscode`；视觉令牌、动效与性能纪律参照 `Arke` / `Argus`（主题 token 统一、浮层阴影与状态层级、焦点可见、减少动效、帧预算与探针证据）。保持 Qraft 现有 Linear 设计语言，不照搬参照物配色。

## 0. 基线证据（2026-12-27）

- 静态门禁：`check-gpui-parity` **20/20**；`check-gpui-tools` **46/46**；i18n zh/en 各 **2354** 键、0 违规；能力台账 108 行（已实现 104 / 降级 4 / 砍掉 0，降级+砍掉 3.7%）。
- 全量测试：`cd apps/desktop-gpui && cargo test --locked --no-fail-fast` → **716 passed / 0 failed**（37.15s）。
- 帧探针（`probe` profile，同机，n 见探针输出）暴露两类问题：
  1. 重大问题：`editor_scroll_frame_time` / `non_ascii_editor_scroll_frame_time` 在后台分词回写时触发 `cannot update CodeEditorState while it is already being updated`（`maybe_schedule_tokenize` 在自身 `weak.update` 内又遍历到自身视图）。
  2. 预算未达标：查找栏 96 次输入 p95 约 **42–50 ms**（预算 16 ms）；富装饰 + minimap + 吸顶滚动 p95 约 **8.4–13.7 ms**（预算 8 ms）；键入 p95 约 **14.2–15.0 ms**（贴近 16 ms 预算）；CJK 滚动受系统负载影响在 2.9–5.9 ms 波动。
- 上一轮登记的范围差距：补全加载/空态、后台分析 120 ms 去抖定时器级测试、minimap 逐 token 颜色、邮箱链接（仅 http/https）、真实截图矩阵复拍。

## 1. 阶段门禁（每阶段共用）

- 根 workspace：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`。
- GPUI workspace：`cargo fmt --all -- --check`、`cargo clippy --all-targets --locked -- -D warnings`、`cargo test --locked`（交付前全量 ×2）。
- 静态门禁：`check-gpui-parity`、`check-gpui-tools`、`check-gpui-i18n`、`check-gpui-capability-ledger`、`check-gpui-ledger --strict`。
- 每阶段独立分支开发，单行中文 Conventional Commit，`--no-ff` 合并 `main` 并推送 `origin/main`；合并后 `main` 必须可编译。

## 2. 阶段一 · 功能对齐（预计 60 分钟）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| F1.1 后台分词回写重入修复 | `maybe_schedule_tokenize` 回写时跳过自身视图，仅通知其它共享视图；新增共享模型多视图/大文档回归用例，触发后台分词并等待完成 | 回归用例在修复前可复现重入 panic、修复后通过；`frame_probe` 滚动用例不再出现重入 panic | 15 min |
| F1.2 邮箱链接与 `mailto:` 白名单 | `qraft_editor::links` 在 URL 之外识别裸邮箱与 `mailto:`，去尾标点/括号规则与 URL 一致；`Link::open_target()` 输出 `mailto:`；`boot::link::open_external` 仅额外放行通过校验的 `mailto:`；编辑器下划线/修饰键点击沿用同一路径 | 模型单测覆盖裸邮箱、`mailto:`、尾标点、URL 内 `@` 不误报、邮箱与 URL 混排；组件测试验证打开回调收到 `mailto:` 且拒绝非白名单 scheme；宿主链接单测验证 `mailto:` 放行与非法输入拒绝 | 20 min |
| F1.3 补全加载态 / 空态 | `CompletionPopup` 增加 `loading` 状态；请求发起即显示加载态，返回空列表显示空态；新增 `CompletionLabels { loading, empty }` 与宿主本地化接入（zh/en 文案） | 异步 provider 测试：未完成时存在加载态、完成后空态文案可见、非空态展示候选；无 provider/只读/不触发时无浮层 | 15 min |
| F1.4 后台分析去抖定时器测试 | 用 `TestAppContext::executor().advance_clock` 覆盖：未到 120 ms 不应用、到点应用、过期版本结果丢弃、关闭/替换 Tab 后取消；必要时补可观测测试钩子 | 4 条确定性定时器用例通过，不依赖真实 sleep；测试隔离 `QRAFT_GPUI_EDITOR_WORKSPACE` | 10 min |

阶段一提交：`feat(gpui): 补齐链接/补全状态并修复分词回写重入`，合并 `main` 后推送。

## 3. 阶段二 · UI 优化（预计 45 分钟）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| U2.1 补全 / 悬停浮层表现力 | 浮层统一 `r=8`、边框、6px 模糊投影、`occlude()`、内边距与选中项主色指示条；加载/空态行样式与候选一致；悬停浮层同步阴影与视口夹取，预留 `editor-completion-popup` / `editor-hover-popup` 稳定 id | 组件测试断言浮层存在、空/加载/候选三态与边框/投影/夹取几何；浅/深/高对比主题下使用主题 token 无硬编码色 | 20 min |
| U2.2 Minimap 逐 token 配色 | minimap 采样的每行使用 `EditorModel::line_tokens_shared` 的语法 token，按 `TokenKind` 映射明暗主题可读 RGB（comment/string/keyword/type/number/function/attribute/plain），不再仅按首词分类；缓存仍按版本复用 | 单测验证 token RGB 映射与同行多 token 颜色输入；`minimap` 纹理重建探针不退化；100k 行重建测试通过 | 15 min |
| U2.3 视觉与交互走查 | 编辑器查找浮层/补全/吸顶/minimap 几何与交互测试；隔离环境启动真实进程并用现有捕获脚本复核关键画面；发现遮挡/截断/对比度问题当轮修正 | 截图非空并记录观察；`cargo test` 全绿；减少动效/高对比设置无新增硬编码样式 | 10 min |

阶段二提交：`style(gpui): 打磨编辑器浮层与 minimap 语法配色`，合并 `main` 后推送。

## 4. 阶段三 · 性能优化与交付（预计 75 分钟）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P3.1 查找绘制热路径 | 修复 overview ruler / minimap 在 `find.open` 时每帧遍历 2000 匹配并对每个匹配线性查视图行：新增查找标记桶缓存（按查找修订/当前项/版本/折叠/桶数），每桶至多绘制一次；`view_row_of` 改为二分定位模型行后再定位折行段 | `view_row_of` 单测覆盖折行/折叠/越界；查找绘制探针 p95 < 16 ms（100k 行、96 次输入）；同机记录优化前/后读数 | 25 min |
| P3.2 富装饰滚动 / 键入热路径 | 以 `QRAFT_EDITOR_PROFILE` 拆分 update/draw 定位富装饰 + minimap + 吸顶路径；按测量结果消除重复扫描/分配（仅改实测热点，不做投机优化） | 富装饰滚动探针 p95 < 8 ms；键入 p95 ≤ 16 ms；不回归普通滚动/CJK 滚动；记录前后数据与真实倍率 | 25 min |
| P3.3 探针稳定性与预算复核 | 修复探针间的状态污染（如任务残留）；重复运行 `frame_probe` 两次并留存输出；CJK 滚动如超预算按实测热点优化 | 两次探针运行结果一致且全部预算通过（或如实登记仅剩噪声内超差）；无不稳定 panic | 10 min |
| P3.4 生产交付 | 根/GPUI fmt、clippy、全量测试 ×2；GPUI `cargo build --release --locked`；隔离环境真实进程冒烟；静态门禁全绿；落盘 `95-round74-verification.md`、更新账本与性能基线；提交合并推送 | 所有门禁通过；`main == origin/main` 且工作区干净；验收文档含实际命令输出与未达标边界 | 15 min |

阶段三提交：`perf(gpui): 以缓存桶与二分定位消除查找绘制与装饰滚动热点`，合并 `main` 后推送；收口文档提交 `docs(gpui): 记录第74轮功能/UI/性能验收`，合并后推送。

## 5. 约束与边界

- 仅改动 `apps/desktop-gpui`、`crates/qraft-editor` 与共享双语 locale 片段；不改 Tauri 功能代码（仅冻结参考）、不改 Rune/NSH、不改 `toolId`/`config.json`/`history.jsonl` 契约。
- 不改 `gpui-kit`/`gpui` 版本锁；不引入新网络访问；`mailto:` 仅作为系统 shell 打开目标，与 http/https 共用白名单校验，拒绝任意其它 scheme。
- 新测试遵守既有测试隔离方式，不依赖真实 sleep（定时器用 `advance_clock`）；性能结论只写实测数据，≤2× 写实测倍率，不虚构 1000×。
- exthost / 完整 LSP / diff·merge 编辑器族 / Terminal / tree-sitter / BiDi 仍为架构边界，不在本轮扩张。

> 执行结果与门禁实测见 `prd/gpui-migration/95-round74-verification.md`。
