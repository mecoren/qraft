# 第 73 轮：rscode 编辑器差异审计、全面对齐与性能验收计划（2026-12-26）

> 参考项目：`D:/DevTools/project/refproj/rscode` @ `c1f17b1d733`（2026-12-25，RSCode，VS Code 1.151.0 的 Rust/GPUI 原生移植）
> 本项目：`main` @ `c8f7a693`（已包含第 68–72 轮 rscode 编辑器对齐提交）
> 对齐对象：`crates/qraft-editor`（纯模型）+ `apps/desktop-gpui/crates/qraft-editor-gpui`（GPUI 组件）+ `apps/desktop-gpui/src/ui/tools/text_editor`（文本编辑器工作区）

## 0. 结论：仍不完全一样

第 68–72 轮已把编辑器模型、GPUI 交互、跨标签撤销、字形 minimap 与后台分析等能力补齐到较高覆盖，但对照当前 `rscode` 源码，**不能判定「完全一样」**：

- `rscode` 是完整 VS Code 1.151.0 工作台的 Rust/GPUI 移植（约 1,100 个 Rust 文件，含扩展宿主、Terminal、编辑组、diff/merge、Notebook、完整 workbench 与设置系统）。
- Qraft 是工具箱内的可复用编辑器组件 + 文本编辑器工作区，不承载扩展宿主与完整 IDE 工作台。
- 即使只看编辑器，第 69 轮可核数据仍是：模型约 22,263 行（rscode 31,886 行的约 70%）、编辑器命令 113 个（rscode 引用 122 个 id）、模型测试 241 个（rscode 741 个）；第 70–72 轮继续补齐了字形 minimap、视图状态 LRU、跨标签撤销、文件撤销与 IME 合并，但仍有下列真实差距。

## 1. 本轮范围

**纳入：** 编辑器组件 + `text_editor` 工作区 + 宿主注入的语言能力表面（completion / hover / diagnostics / semantic tokens / ghost text）。

**非目标（架构边界，记录不伪造覆盖）：**

- 扩展宿主（exthost）、完整 LSP 客户端 / rename / peek / code action 协议实现；
- diff / merge / multi-diff / Notebook 编辑器族；
- Terminal、完整多窗口 workbench、VS Code 设置/键位编辑器；
- TextMate + tree-sitter 引擎替换（Qraft 保持 Syntect + 宿主 semantic tokens）；
- BiDi 排版（与 rscode 当前边界一致）；
- 文件操作撤销的 >10 MB 字节快照与非空目录递归删除（维持现有内存安全上限，不引入无限快照）；
- 多字符 IME 的语言学词边界推断（改为按组合会话分组，不做输入法专属词典）。

## 2. 当前差距与本轮对应阶段

| 差距 | 当前状态 | 本轮处理 | 阶段 |
| --- | --- | --- | --- |
| 非整行 `before` 富装饰 | 仅按起始列叠加绘制，不推动列宽/选区/命中映射；整行 `before` 已在第 70 轮支持 | 建立每行共享 inline geometry，渲染/命中/选区/IME/高亮统一使用 | S2 |
| 链接交互 | 无 URL/邮箱检测、修饰键下划线、Ctrl/Cmd+点击打开 | 纯模型链接扫描 + 组件悬停/点击 + 既有宿主打开能力 | S2 |
| 编辑器命令/键位 | 113 个变体，部分命令仍需宿主 API 调用 | 按审计补齐编辑器范围内剩余命令与默认键位 | S2 |
| 补全 / 悬停浮层 | 简化弹层，文档/类型/滚动/鼠标交互不完整 | 类型标签、多行文档、选中态、滚动、鼠标、边界夹取、空/加载态 | S3 |
| minimap 字形 | 自建 3×5 点阵，轮廓与 rscode 预烘焙字形不一致；run 只带单一颜色 | 移植 rscode 预烘焙 `CharRenderer`（scale 1/2、normal/light、block、设备像素），run 带 token RGB | S3 |
| 视觉回归 | 编辑器场景覆盖有限 | 补编辑器场景几何/快照测试 + 隔离环境实拍浅/深/高对比/reduce_motion | S3 / S6 |
| IME 撤销合并 | 仅按「≤8 字节、无换行、750 ms」启发式合并 | 按 IME 组合会话合并全部提交，会话结束/换行/粘贴断开 | S4 |
| 大文档后台分析生命周期 | 120 ms 去抖 + 版本校验已有，缺定时器级自动化测试 | `advance_clock` 确定性测试：未到点不执行、到点执行、过期丢弃、切/关 Tab 取消 | S4 |
| release 编辑器帧耗时 | 只有模型探针与 minimap run 探针，无整帧探针 | 新增 ignored release 帧探针：滚动/键入/查找/装饰/minimap，设 8 ms / 16 ms 预算 | S1 |
| 查找性能 | `find_matches_limited` 100k 行约 7.3 ms 同步全量路径，查找栏输入每次阻塞 | matcher/结果缓存、字面量快路径、大文档分块后台扫描与取消、过期结果丢弃 | S5 |
| 后台分析拷贝 | 大文档每次编辑把整篇文本克隆进后台任务 | 改共享不可变快照（`SharedString`/`Arc`），保留版本/取消校验 | S5 |
| 渲染热路径 | 部分叠加层/缓存仍需用整帧探针确认无每帧 O(N) | 以 S1 探针定位，缓存可见行几何/装饰/标记/吸顶/section/minimap；已达标路径不做投机改写 | S5 |

## 3. 已确认对齐、本轮只回归不重做的能力

- 文本 / 选区 / 光标 / 行号槽 / 折叠槽 / 缩进参考线 / 活动缩进 / 括号匹配与跨行引导；
- 语法高亮（Syntect + 延迟缓存 + 后台 tokenize）、semantic tokens 注入、诊断下划线/行标记；
- 查找替换浮层（大小写、全词、正则、保留大小写、选区内、计数与高亮）；
- 光标闪烁、80 ms 光标滑动、平滑滚动、中键滚动、缩放、拖放、IME 基础组合/提交；
- 多光标 / 列选择 / 字素模型 / 只读阻断 / 自动闭合 / 自动缩进 / 片段 / 冻结区块；
- 富装饰 `before`/`after`/`hidden_text`（整行布局、跨行隐藏）、marker 渲染、颜色字面量装饰；
- 字形 minimap（模型与缓存框架已有，本轮只替换字形图集与颜色）、吸顶标题语法着色与点击跳转；
- 视图状态 LRU memento、跨标签文本/文件撤销、选区快照恢复、连续输入合并；
- 后台分析去抖（64 KB 阈值 + 120 ms + 版本校验）。

## 4. 验收口径

### 4.1 功能与 UI

- 上表 S2/S3/S4 项全部落地并有模型/组件/工作区测试；未纳入项写入 §1，不宣称覆盖。
- 保持 Qraft 自有 Linear 主题 token，不照搬 VS Code 配色；浅色 / 深色 / 高对比 / `reduce_motion` 下无遮挡、截断、错位。
- 不改 `toolId`、`config.json`、`history.jsonl` 契约；新增配置字段必须 `serde(default)` 兼容旧文件。

### 4.2 运行时性能（release，同机对比）

- 100k 行文档滚动帧 p95 ≤ 8 ms（并记录 median/p99/max）；
- 100k 行文档键入/编辑帧 p95 ≤ 16 ms；
- 100k 行文档查找栏输入帧 p95 ≤ 16 ms；
- 新增路径若从每帧 O(N) 降为 O(可见行)/O(1)，给出同机 release 前后倍率；**仅实测 ≥1000× 才写 ≥1000×**，其余写真实倍率；不以「缓存标量读取对比全量扫描」冒充收益（第 68 轮教训）。
- 启动 / RSS / 空闲 CPU 沿用 `scripts/gpui-budgets.json`：550 ms / 100 MB / 1%；启动主要耗时在 GPUI 平台层，不设 1000× 目标。

## 5. 分阶段交付（每阶段独立提交并 `--no-ff` 合并 `main`，不推送远端）

| 阶段 | 交付 | 验收 | 提交信息 |
| --- | --- | --- | --- |
| S0 审计 | 本文件 | `git status` 干净；范围/差距/口径固化 | `docs(gpui): 落盘第73轮 rscode 编辑器差异审计与范围` |
| S1 帧探针 | `qraft-editor-gpui/tests/frame_probe.rs` + 基线数据 | release 探针可复现；门禁辅助函数自测通过；基线写入文档 | `test(gpui): 建立编辑器 release 帧耗时探针与基线` |
| S2 功能对齐 | inline `before` 布局、链接交互、剩余命令 | 模型/组件/交互测试全绿 | `feat(editor): 补齐内联装饰布局、链接交互与剩余编辑器命令` |
| S3 UI 表现力 | 预烘焙字形 minimap、补全/悬停浮层、视觉场景 | 字形/缓存/浮层测试 + 实拍检查 | `feat(gpui): 对齐预烘焙字形 minimap 与补全/悬停浮层` |
| S4 交互正确性 | IME 组合会话分组、后台分析生命周期测试 | 确定性时钟测试 + IME 回归 | `fix(gpui): 按 IME 组合会话合并撤销并验证后台分析生命周期` |
| S5 性能 | 查找后台化/缓存、分析快照共享、渲染热路径缓存 | 帧探针达标并记录前后实测倍率 | `perf(gpui): 以帧预算驱动优化查找、后台分析与渲染热路径` |
| S6 收口 | 全量门禁、隔离环境实走、验收文档 | 根/GPUI fmt/clippy/test 全绿；静态门禁通过；`main` 干净 | `docs(gpui): 记录第73轮编辑器对齐与性能验收` |

## 6. 约束

- 仅改动上述编辑器相关 crate 与文本编辑器工作区，不触碰 Tauri / Rune / NSH / mobile-cmp。
- 移植 rscode 代码保留 Apache-2.0/MIT 版权头与来源注释。
- 新后台任务必须按文档版本丢弃过期结果，并在切 Tab / 关 Tab / 隐藏工具时取消；测试用 `advance_clock`，不靠真实 sleep。
- 尊重 dirty worktree：每阶段开始前确认 `main` 干净；若出现并发改动先读清楚，不回滚非本轮修改。

## 7. S1 帧探针基线（2026-12-26）

运行命令（`probe` profile：opt-level=2、thin/无 LTO、codegen-units=16，避免测试目标 fat-LTO 编译崩溃；读数比正式 release 保守）：

```text
cd apps/desktop-gpui
cargo test --profile probe -p qraft-editor-gpui --test frame_probe -- --ignored --nocapture --test-threads=1
```

基线为当前 `main` 未做任何性能优化时的读数（窗口 1200×800，headless `window.draw`，不含 GPU 呈现）：

| 场景 | 样本数 | median | p95 | p99 | max | 预算/结论 |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| 普通文本滚动 10k 行 | 300 | 3.083 ms | 4.891 ms | 8.459 ms | 12.854 ms | p99 超 8 ms |
| 普通文本滚动 100k 行 | 600 | 2.975 ms | 4.907 ms | 6.723 ms | 15.669 ms | 通过 8 ms |
| CJK 长行滚动 100k 行 | 300 | 5.965 ms | 20.143 ms | 37.357 ms | 61.464 ms | 超 8 ms |
| 富装饰 + minimap + 吸顶滚动 100k 行（每行诊断 + marker） | 8 | 2490.087 ms | 3154.347 ms | 3154.347 ms | 3154.347 ms | 严重超 8 ms，每帧 O(行数×标记数) |
| 键入 100 次（100k 行，minimap + 吸顶） | 100 | 159.685 ms | 207.419 ms | 284.357 ms | 284.357 ms | 超 16 ms |
| 查找栏连续 96 次输入（100k 行） | 96 | 124.186 ms | 164.841 ms | 208.740 ms | 208.740 ms | 超 16 ms |
| minimap 缓存重建（100k 行，60 次编辑） | 60 | 188.303 ms | 270.940 ms | 381.255 ms | 381.255 ms | 超 16 ms |

结论：滚动主路径在无装饰时已接近预算，但非 ASCII、富装饰、编辑、查找与 minimap 重建存在数量级问题；S5 以这些读数作为优化前基线，不把缓存命中对比全量扫描当作收益。
