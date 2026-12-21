# Rune 第 53 轮：UI / 功能对齐 Tauri 并扩大局部超出计划

> 2026-12-21 · 基线 `main @ 065a62f1`（`main == origin/main`）
> 分支：`feat/rune-round53-parity-exceed`
> 范围：`apps/desktop-rune`、四壳评分脚本/报告与验收文档；逐节点提交、合并 `main` 并推送，主分支始终保持可运行。

## 目标

以第 52 轮四壳评分（Tauri 88.55 / Rune 85.25 / GPUI 82.20 / NSH 77.85）与差距清单为准，主做
`desktop-rune`：先把编辑器体验、Markdown 富内容与 Office/PDF 阅读工作流补齐到 Tauri 主体对齐；
再把工具长尾（正则调试器、文本比较块复制）与壳层可访问性/数据迁移收口；最后刷新四壳 19 项
评分报告、验收记录与 release 读数。

继续按真实边界登记、不伪装完成：Markdown 完整 TipTap 生态差异、Office 原版式还原、编辑器
LSP 语义补全、macOS/Linux 实机、NVDA/IME 真机、签名/公证与外部 gate 不在本轮伪造。

## Oracle

1. 四壳对比报告 `docs/four-shell-comparison-2026-12-21.md` 含填写说明、评分维度定义、权重分配
   依据、评分结果汇总四个模块；19 项（UI 6 / 功能 7 / 性能 6）均有 1–10 分档规则、权重、
   原始分、折算分与项目证据；`node scripts/four-shell-scorecard.mjs` 校验权重合计 100 且分数合法。
2. 计划表 N1–N4 全部落地：编辑器（跳转行 / 缩略图 / 查找匹配序号）、Markdown（基础所见即所得 /
   任务清单交互 / front matter / alerts）、Office/PDF 阅读增强、正则调试器 / 文本比较块复制、
   可访问性与偏好导出。
3. `apps/desktop-rune`：`bash scripts/check.sh` 连续两次全绿（测试数 ≥ 558 passed / 2 ignored，
   新增回归全过）；`node ../../scripts/check-rune-parity.mjs --release` 通过；fmt/clippy 0 警告。
4. 新增 headless 场景截图非空并核对关键 UI；release 构建/便携校验或等价构建验证通过；无编译回归。
5. 每个节点独立提交、`--no-ff` 合并 `main` 并推送；结束时 `main == origin/main`、工作树干净。

## 节点

| 节点 | 范围与改动 | 交付物 / 验收 |
| --- | --- | --- |
| N0 | **对比与计划**：先完成四壳 19 项评分口径/权重依据/逐项证据与结论报告，同步升级 `four-shell-scorecard.mjs`（权重/分档/证据/相对判定/日常优先级）；建立第 53 轮计划与账本 | 报告四模块齐全、评分脚本复算一致；计划/账本落盘并提交合并推送 |
| N1 | **编辑器体验（U4）**：① `Ctrl+G` 跳转行条（输入行号/Enter 跳转/Esc 关闭，状态栏同步，折叠块兼容）；② 文档缩略图（右侧 72px 采样条带、当前视口/行高亮、点击跳转，`>20k 行`/`>1.5MB` 自动隐藏，设置项 `editor_minimap` 默认开、可持久化）；③ 查找条显示当前匹配序号 `k / n`；④ README 快捷键/能力同步；⑤ 纯函数单测 + headless UI 测试 + 场景 | 纯函数与 UI 回归通过；`check.sh` 全绿；截图 `editor-minimap` / `editor-find` 核对正常；N1 提交合并推送 |
| N2 | **Markdown 富内容（U3/F3）**：① 基础所见即所得 `Rich` 视图（复用 `rune-edit` 富文本模型承载标题/段落/引用/列表/代码块/分隔线与粗斜删码内联，双向 Markdown 序列化、代码围栏语言保留，表格/公式/图片/任务列表诚实回退并提示）；② 预览 front matter 属性表、GitHub alerts、任务清单勾选写回源码、外链点击；③ 多文档切换/保存/持久化与 Rich 同步；④ 单测 + UI 断言 + headless 场景 | 纯函数/UI 回归通过；`check.sh` 全绿；Rich/frontmatter/task 场景截图非空；README 同步；N2 提交合并推送 |
| N3 | **Office / PDF 文档工作流（U3/F3）**：① Word 阅读视图标题大纲 + 块定位，通用导出改走原文档段落重写保留样式；② 幻灯片 16:9 画布/标题列/前后翻页；③ 工作表横向滚动 + sticky 表头 + 行号列；④ PDF 跨页全文搜索（命中列表/计数/点击跳页）、连续页滚动同步当前页、缩放 ± 步进与 Ctrl+滚轮；⑤ 单测 + UI 断言 + headless 场景 | 新增回归通过；`check.sh` 全绿；Office/PDF 场景截图非空；README 同步；N3 提交合并推送 |
| N4 | **工具能力长尾（F2）**：① 正则工作台新增「调试器」模式（复用已编译 `regex_debug_inner`，步骤表/捕获/限流）；② 文本比较差异块双向复制（扩展块线段范围 + `apply_diff_block_copy`，保留 CRLF/纯插入/纯删除）；③ JSON 格式化补数据格式转换组（复用 `logic::json_formats`）与大整数/长小数精度告警（复用 `find_json_precision_issues`）；④ JSON 树逐节点复制 JSONPath + 展开/折叠全部；⑤ 文本处理统计补齐 7 项并可复制、IPv4 补类别/作用域/二进制掩码；⑥ README 边界同步 + 单测/UI 断言 | 单测/UI 通过；`check.sh` 全绿；正则调试/比较块/JSON 转换 UI 断言通过；N4 提交合并推送 |
| N5 | **壳层可访问性与数据兼容（U5/F5/F6）**：① 全局快捷键过滤按键连发；② 搜索/命令面板/设置/工具输入补显式 `.label(...)`，错误横幅 `role("alert")`；③ 侧栏当前/展开、tab selected、主题卡/选项 pressed 语义，关于页更新日志卡片键盘化，JSON 标签 Enter 激活与 tablist；④ 搜索结果/分页按钮可读 label；⑤ 设置页偏好导出 JSON、更新下载/安装期间禁止误关模态；⑥ 回归断言 + README 同步 | a11y/导出/模态单测与 UI 断言通过；`check.sh` 全绿；N5 提交合并推送 |
| N6 | **交付验证与评分刷新**：`check.sh` ×2、parity `--release --write`、headless 截图矩阵（含新增场景）、release 构建/便携包与校验（或记录可复现构建读数）、真窗性能 3 轮；按实际证据刷新 `docs/four-shell-comparison-2026-12-21.md`/`four-shell-scorecard.mjs` Rune 列、`performance-baseline.md`、README、验收记录与账本；收尾合并推送 | 门禁/截图/评分复算全绿；`main == origin/main`；工作树干净 |

## 边界（不做）

- 不改冻结的 Tauri 参考壳；不越界改 GPUI / NSH / mobile-cmp / 上游 `.refs/rune`。
- Rich 模式明确支持基础块；表格、行内/行间公式、图片与任务列表回退源码/分屏，不把基础富文本冒充完整 TipTap。
- Office 只增强阅读/导航与既有编辑写回，不还原原版式；PDF 不新增外观流/CMap 栅格化；编辑器不引入 LSP。
- 不新增第三方依赖；不修改版本号。
