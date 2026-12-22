# Rune 第 59 轮：三核心维度冲满分计划（2026-12-22）

> 目标（用户指令）：把 `desktop-rune` 的 **UI 表现力、功能覆盖、运行时性能** 全部优化提升并达到满分。
> 口径说明：独立核验评分为 **1–10 分 × 权重 = 100 分制**，“提升 100 倍”无法直接映射到 1–10 分标尺；
> 本计划按可验证的满分口径执行：**三个维度 19 个细分项全部达到 10 分档 → 总分 100.00**；
> 运行时性能已接近下界（首帧 28.9ms / RSS 71.42MB / 空闲 CPU 0%），因此性能侧以“保住 A 级证据、
> 补齐 P4 包体/多平台、P5 独立基准证据”为满分条件，不伪造倍率数字。
> 分支：`feat/rune-round59-fullscore`；范围：`apps/desktop-rune`、`scripts/check-rune-i18n.mjs`、
> `apps/desktop-gpui` 仅限 Rune 偏好互导所需改动、对应文档/账本/评分脚本。
> 每个节点完成即验证、提交，合并 `main` 并推送。

## 0. 基线与差距（独立核验版评分 Tauri 89.00 / GPUI 81.70 / Rune 86.40 / NSH 77.80）

Rune 当前 86.40 的失分点：

| 分项 | 当前 | 失分 | 满分缺口 | 本计划节点 |
| --- | ---: | ---: | --- | --- |
| U3 富内容渲染 | 8.0 | −1.40 | 完整 WYSIWYG（表格/公式/图片/HTML/任务）+ Office 版式还原 | N3 |
| U4 编辑器体验 | 7.5（在研 8.5） | −1.75（在研 −1.05） | hover/粘性（N0）+ 语义补全/转到定义/诊断（内建语言服务） | N0 + N2 |
| U5 可访问性与输入 | 4.5 | −1.65 | 高对比/键盘全路径/焦点环 + NVDA/IME 真机证据 | N4 |
| F2 工具能力深度 | 8.5 | −1.50 | 独立全量能力台账 + 剩余长尾 | N5 |
| F3 文件/文档工作流 | 8.5 | −1.35 | Office 版式 + Markdown 完整 WYSIWYG + 预览内高亮查找 | N3 |
| F4 系统集成 | 8.0 | −1.20 | ≥5 平台发布资产 + 更新验签闭环 | N5（外部 gate） |
| F5 数据契约 | 8.5 | −0.60 | Rune↔GPUI↔Tauri 双向迁移往返测试 | N0 + N6 |
| F6 双语 i18n | 8.5 | −0.45 | 独立双语缺失扫描 + CI 接线（N0 已落盘）→ 9.0+ | N0 + N6 |
| F7 发行闭环 | 8.5 | −0.45 | 多平台资产 + 签名清单 + 灰度/回滚 | N5（外部 gate） |
| P4 包体与平台 | 4.5 | −2.75 | 包体压缩 + ≥5 平台资产 + 签名更新 | N6 + N5 |
| P5 工具执行路径 | 9.0 | −0.50 | qraft-core 直连小输入 ≤0.2ms 的 A 级基准证据 | N1 |

## 节点表

| 节点 | 状态 | 内容 | 验收 |
| --- | --- | --- | --- |
| N0 | 进行中 | 收口工作区在研改动：编辑器 hover 卡片 + 顶部粘性作用域（U4）；GPUI 只读导入 Rune 偏好 + 侧栏状态修正 + 测试隔离（F5）；`scripts/check-rune-i18n.mjs` 独立双语扫描 + parity 24/24（F6）；修复 GPUI 测试误写真实 `config.json` | Rune `fmt/clippy/test` 618 passed / 2 ignored；GPUI `fmt/clippy/test` 655 passed；`check-rune-parity --release` 24/24；测试不再写 `%APPDATA%\cn.wait.qraft` |
| N1 | 待办 | P5 独立基准：运行 `cargo bench -p qraft-core --bench tool_execute -- --quick`（或等价 benchmark），记录小输入/1MB 直连耗时并回填 `performance-baseline.md` | 小输入 ≤0.2ms 且无 IPC 的 A 证据；P5 9.0→10.0 |
| N2 | 待办 | 编辑器内建语言服务：文档符号索引、转到定义（F12）、语言关键字/符号优先语义补全、当前行/括号/JSON 诊断；补 UI 状态提示与纯函数/UI 回归 | 新回归通过；`check.sh` 全绿；U4 9.0+ |
| N3 | 待办 | 富内容深水区：Markdown 富文本支持表格/任务/图片/公式（或完整富编辑路径）、预览内查找高亮；Office Word 版式渲染（标题/样式/对齐/表格/图片）与工作表版式增强 | 新场景截图 + 单测；U3/F3 向 10 靠拢 |
| N4 | 待办 | 可访问性与输入：高对比/焦点环/全键盘路径补强 + UIA 树/高对比自动断言；NVDA/IME 真机清单（外部依赖） | 自动断言通过；真机清单有记录（如环境可用） |
| N5 | 待办 | 能力台账 + 平台/发行：独立 Rune 全量能力台账（≤30% 降级/砍掉）；Rune Linux/macOS CI 编译与发布矩阵；更新签名/包体验证 | 台账校验通过；CI 矩阵与资产清单；外部 gate 如实登记 |
| N6 | 待办 | 性能/包体收尾：发布构建裁剪与压缩实验（zip ≤31MiB 当前 30.28MiB 不再膨胀，争取下探）；Rune 备份导入 GPUI/Tauri 往返；评分脚本与四壳报告刷新 | 新包体积/性能数据落盘；F5/F6 升档；复算通过 |

## 每节点验证命令

- Rune：`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`（在 `apps/desktop-rune`；Windows 无 bash 时逐条执行）
- 静态门禁：`node scripts/check-rune-parity.mjs --release`
- 双语扫描：`node scripts/check-rune-i18n.mjs`
- GPUI（仅 N0）：`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --locked`（设置 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` 隔离数据）
- 性能：P5 基准 + release 真窗 3 轮（D1）
