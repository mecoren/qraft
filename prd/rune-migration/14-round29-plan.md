# 第二十九轮实施计划：双语错误收口、全工具健壮性回归与交付复核

> 2026-12-14 · 基线 `main` @ `9b1944e`（desktop-rune 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局/信息架构以 Qraft GPUI/Tauri 为准，
> 工艺/动效/性能以 Argus 为基准；本轮不再扩张功能面，集中收口「可投入使用」的
> 正确性、双语一致性与交付证据。

## 0. 本轮目标与 Oracle

前二十八轮已交付 46 工具、壳层/浮层/编辑器、popout、PDF/Office/Markdown 与发版链路，
`check.sh` 326 用例、parity 20/20 全绿。本轮以「用户可见缺陷」为准绳做一次横向扫描：

- **Oracle 1**：`bash scripts/check.sh` 退出码 0（两遍）。
- **Oracle 2**：`node scripts/check-rune-parity.mjs --release` 退出码 0（20/20）。
- **Oracle 3**：46 工具空输入/垃圾输入扫描无 panic、无原始 i18n 键泄漏，且有回归用例。
- **Oracle 4**：发版链路 `release.mjs --check`、`verify-portable.mjs --history` 退出码 0。
- **Oracle 5**：新增行为有测试；验收文档与账本回填；按逻辑分组提交。

## 1. 差距来源

对 46 个工具逐项执行「空输入 + 垃圾输入」扫描（同一份默认参数），未发现 panic，
但发现三类用户可见缺陷：

1. `cron_parser` 直接把共享逻辑的 i18n 键 `tools.cron_parser.error_*` 当错误文本展示。
2. `number_base_converter` 把 `tools.number_base_converter.error_*` 嵌进错误文本，
   且 `{{base}}` 占位未替换。
3. `json_formatter` 的实体生成错误硬编码中文；英文界面下同样输出中文，并且
   `generate_entity_code` 固定传 `Lang::ZhCn`，根不是对象时的注释无法跟随界面语言。
   共享逻辑 `EntityLanguage::label()` 也只有中文标签，英文注释会出现「Java 类」。

## 2. 阶段与节点

| 节点                | 交付                                                                                                                             | 验收                                                                                              | 预估       |
| ------------------- | -------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------- | ---------- |
| P1 双语错误收口     | `run::execute_controlled` 接收 `Lang`；cron/进制错误翻译；JSON 实体生成与错误跟随语言；共享 `json_entity.rs` 标签按 `Lang` 输出  | 新增 `tool_errors_follow_the_interface_language`、`root_not_object_comment_follows_language` 通过 | 1 工时段   |
| P2 全工具健壮性回归 | `every_tool_survives_empty_and_garbage_input`：46 工具 × 空/垃圾输入，断言不 panic、错误非空、输出/状态/错误不含 `tools.` 原始键 | 用例通过；扫描零泄漏                                                                              | 0.5 工时段 |
| P3 UI 场景复核      | 重新生成欢迎页 / 工具页 / 设置 / 关于 / 命令面板 / 英文界面截图，检查布局、空态、双语与浮层                                      | 截图人工核对；发现偏差即修                                                                        | 1 工时段   |
| P4 性能与发版复核   | release 构建；启动/RSS/空闲 CPU 三轮；46 冒烟 ×2；`release.mjs --check`；`verify-portable --history`                             | 指标不劣于第二十八轮；命令退出码 0                                                                | 1 工时段   |
| P5 交付收口         | 回填 `15-round29-verification.md`、账本；更新 README 若行为变化；按逻辑分组提交                                                  | `check.sh` 两遍全绿；工作区干净                                                                   | 0.5 工时段 |

## 3. 明确不做

- 不引入新工具、不改 toolId、不改已发布数据格式。
- 不为通过测试而放宽断言；不以重跑掩盖 flaky。
- 外部环境限制（macOS/Linux 真机、签名证书、NVDA）沿用既有书面边界。
