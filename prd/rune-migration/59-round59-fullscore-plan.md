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
| N0 | 完成 | 收口工作区在研改动：编辑器 hover 卡片 + 顶部粘性作用域（U4）；GPUI 只读导入 Rune 偏好 + 侧栏状态修正 + 测试隔离（F5）；`scripts/check-rune-i18n.mjs` 独立双语扫描 + parity 24/24（F6）；修复 GPUI 测试误写真实 `config.json` | Rune `fmt/clippy/test` 618 passed / 2 ignored；GPUI `fmt/clippy/test` 655 passed；`check-rune-parity --release` 24/24；测试不再写 `%APPDATA%\cn.wait.qraft`（提交 `3862869` / `119ff34`） |
| N1 | 完成 | P5 独立基准：`cargo bench -p qraft-core --bench tool_execute -- --quick`，记录小输入/1MB/10MB 直连耗时并回填 `performance-baseline.md` | `gpui_execute_small` **25.2μs ≤0.2ms** 且无 IPC；1MB 38.5ms、10MB 387.3ms；P5 9.0→10.0 |
| N2 | 完成 | 编辑器内建语言服务：`logic/lang_service.rs` 文档符号索引、`F12` 转到定义、符号→关键字→内建语义补全 + 词级合并、JSON/括号/Markdown 围栏诊断 + 状态栏诊断徽标；`editor-language` 场景 | 新增 5 条纯函数/UI 回归通过；截至 N2 **623 passed / 2 ignored**；`check.sh` 全绿；U4 9.0+ |
| N3 | 完成 | 富内容深水区：Markdown 富文本支持任务（可切换）/图片（pill）/行内与行间公式（pill）/GFM 表格（`▦/▥` 结构化行编码），HTML 块保留回退；预览内查找高亮并区分当前命中（`Ctrl+F` 保留预览）；Office Word 版式 `office_layout.rs`（标题/字符样式/对齐/缩进/间距/表格跨列底纹/嵌入图片）与工作表列宽/合并单元格/数字右对齐；新增 `office-word` 场景（71 场景） | 新单测 + UI 回归通过；全量 **632 passed / 2 ignored**；71 场景 ×1200×800 + 71 ×800×600 = **142/142** 非空（61,578–593,776 B）；`office-word`/`office-sheet`/`markdown-find` 截图目检通过；U3 9.0 / F3 9.5 |
| N4 | 完成 | 可访问性与输入：焦点环 50%→90%（叠加对比度 Obsidian 3.79 / Daylight 3.30 ≥3:1，WCAG 2.4.11）；低对比自定义强调色自动混亮焦点环；主按钮前景按对比度自动选择深/浅墨色；全部 7 档 + 4 强调色 WCAG 对比度自动断言（正文 ≥7 / 次文本 ≥4.5 / 主按钮 ≥4.5 / 状态色 ≥3 / 焦点环 ≥3）；Word 版式 `role=document` + 标题 `role=heading` UIA 断言；NVDA/IME 真机清单记录于验收文档（外部依赖 BLOCKED） | 自动断言全部通过；U5 4.5→7.0；NVDA/IME 外部 gate 如实登记未执行 |
| N5 | 完成 | 能力台账 + 平台/发行：`prd/rune-migration/60-rune-capability-ledger.md` + `scripts/check-rune-ledger.mjs`（46/46 工具、101 行、证据 `file:line` 校验、降级 9=8.9% ≤30%）；`ci.yml`/`release.yml`/`release.mjs --check` 接入 i18n 与台账门禁；`rune-hosted-compile.yml` 扩为 Windows/Linux/macOS 含 release 无打包编译矩阵；`scripts/check-rune-release-assets.mjs` 校验 zip/Setup/SHA256/SBOM/预算通过；外部签名/公证/多平台发布资产如实登记 BLOCKED | 台账/资产校验/i18n/parity 24/24 全通过；CI 矩阵已接线（外部 runner 未在本轮实跑，如实登记）；F2 9.5 / F6 9.5 / F7 9.0 |
| N6 | 完成 | 性能/包体收尾：`[profile.release] opt-level = "s"` + fat LTO 重建 release（33m40s），exe 64,216,576 B（61.24MiB）/ 便携 zip 25,732,248 B（24.54MiB，较第 58 轮 −5.74MiB）/ Setup 19,496,863 B（18.59MiB，−4.03MiB）；`verify-portable` 5/5、`check-rune-release-assets` 通过；真窗口两次 3 轮采样 firstFrame 110.3–113.5ms、RSS 68.42–69.54MB、CPU 0%（负载 25→74% / 31→13%，如实记录 external 192–272ms 与首帧回退）；Rune `export_json_roundtrips_gpui_rune_backup_schema` 往返测试；`four-shell-scorecard.mjs` 与 `docs/four-shell-comparison-2026-12-22.md` 刷新（Rune **93.50**，Tauri 89.00 / GPUI 83.40 / NSH 78.60） | 新包体积/性能数据落盘（`dist/rune-r59/rune-perf-r59.json`、`rune-perf-r59-retry.json`）；F5 9.0；四壳复算 `validate()` 通过；外部窗口/签名/公证/NVDA/IME 按 BLOCKED 保留 |

## 每节点验证命令

- Rune：`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`（在 `apps/desktop-rune`；Windows 无 bash 时逐条执行）
- 静态门禁：`node scripts/check-rune-parity.mjs --release`
- 双语扫描：`node scripts/check-rune-i18n.mjs`
- GPUI（仅 N0）：`cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --locked`（设置 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` 隔离数据）
- 性能：P5 基准 + release 真窗 3 轮（D1）
