# 06 · desktop-nsh N11 基准功能缺口补齐计划（2026-12-20）

> 基线 `main` @ `b5948a7d`（N10 交付之后）；技术栈保持最新 **nsh 0.10.1** + **nsh Kit（nsh-base 0.10.1）**；
> 基准对象：`apps/desktop-tauri` 为功能/业务能力唯一真相源；视觉与交互沿用现有 Linear 设计语言与 NSH 原生原语。
> 账本：仓库根 `.goal-loop-ledger.md`「desktop-nsh N11」。

## 0. 缺口审计结论

以冻结的 Tauri 参考壳逐项复核 N9/N10 后的 NSH 实现（只读审计），确认 12 项用户可见能力仍缺失或简化；
按 P1（核心业务能力）/ P2（体验补齐）分级，拆为三个原子节点落地。

| 级别 | 缺口 | Tauri 基准 | NSH N10 现状 | N11 落地 | 节点 |
| --- | --- | --- | --- | --- | --- |
| P1 | 文件夹分析结果呈现 | 概览卡片 + 扩展名/分类/文本指标/最大文件表 + 搜索分组 + 单文件详情 | 仅原始文本输出；file 模式选择文件夹 | `FolderScanPanel`/`FolderSearchPanel`/`FolderInspectPanel` 结构化面板 + 文本切换 + 模式感知选择器 | N11.1 |
| P1 | 文本比较文件通道 / 补丁导出 / 折叠 | 双栏打开文件、导出补丁、折叠未变行 | 仅粘贴 + 复制补丁 | 左右栏打开文件、导出 `.patch`、`DiffView` 折叠未变（`expandAll`/`contextLines`） | N11.1 |
| P1 | JSON 格式化高级动作 | 转义/去转义、展开嵌套、时间戳互转、剪贴板粘贴、树展开/折叠 | 仅格式化/压缩/排序/转换/修复/树/JSONPath/历史 | `json-tools.ts` 纯函数 + 6 个工具条动作 + 树展开/折叠全部 | N11.1 |
| P1 | 全局搜索命中定位 | 点击命中跳到行列 | 仅切标签 | `revealEditorPosition` 1 基行列定位（状态栏 Ln/Col 同步） | N11.2 |
| P1 | 编辑器二进制文件护栏 | 二进制文件提示，允许确认后打开 | 静默按有损文本打开 | `files::looks_binary` + `ERR_BINARY_FILE` + 提示条「仍然打开/取消」 | N11.2 |
| P2 | 媒体剪贴板图片与 QR 读取模式 | 图片工具读取剪贴板图片；QR 选图/贴图切读取模式 | 无剪贴板图片入口；QR 仅读取模式可选图 | `clipboard-image.ts` 本地 URL 读取 + `img-paste`/`qr-paste` + 图像输入自动切读取 | N11.2 |
| P2 | 容器内 Markdown 分栏预览 | 编辑器内 Markdown 源码/分栏/预览 | 仅源码 | 编辑器工具条「预览」开关 + `TextView` Markdown 分栏 | N11.2 |
| P2 | Send-to 文本比较左右栏 | 分别发送到原始/修改侧 | 仅单载荷默认拆分 | `HandoffSide` + 两个扁平菜单项 | N11.1 |
| P2 | 正则模板库 | 5 类 24 条 + 搜索 | 6 条硬编码 | `regex-templates.ts` 同源 24 条 + 「更多模板」搜索面板 | N11.1 |
| P2 | 颜色取色器 | 原生取色入口 | 仅文本输入 | `nsh/base` ColorPicker（ColorArea/ColorSlider/ColorField）+ 12 预设色块 Popover | N11.2 |
| P2 | 重复行 TSV 导出 | 导出 `duplicates.tsv`（UTF-8 BOM） | 仅复制/写回 | `dup-export` 保存对话框 + BOM TSV | N11.1 |
| P2 | Markdown 外部修改冲突 | 保存前 mtime 校验与冲突处理 | 直接覆盖 | `write_text_encoded` mtime 校验 + 冲突条（覆盖保存/重新载入/取消） | N11.2 |

## 1. 原子节点与验收

| 节点 | 交付内容 | 验收条件（Oracle） |
| --- | --- | --- |
| N11.1 | 纯 TSX 补齐：文件夹分析结构化面板 + 模式选择器、文本比较文件/补丁/折叠、JSON 助手与动作、24 条正则模板 + 搜索、Send-to 左右栏、重复行 TSV 导出 | `nsh check` 0；`nsh test` 全绿；`check-nsh-parity` 扩展 N11 项通过；分支提交合并推送 |
| N11.2 | Rust + TSX 补齐：二进制护栏（`looks_binary`/`ERR_BINARY_FILE`/确认条）、全局搜索跳转行列、QR/媒体剪贴板图片、编辑器 Markdown 分栏预览、取色器、Markdown 冲突重载 | `cargo fmt/clippy/test` ext 绿；`nsh check`/`nsh test` 绿；`check-nsh-parity` 13/13；分支提交合并推送 |
| N11.3 | 文档/账本回填（README、00/02/03/05/06、账本）、N11 全量门禁、release 重新打包（含 N11 代码）、资产校验与性能 3 轮、真窗冒烟 | `nsh package` + 便携打包 + 资产校验 PASS；`nsh-perf.ps1 -Rounds 3` `BUDGET_OK`；根 workspace / Tauri 薄壳 / 参考壳前端门禁绿；`main == origin/main` |

## 2. 已登记剩余边界（不冒充完成）

> 第 56 轮（2026-12-22）已关闭：JSON 格式化器多文档标签（新建/关闭确认/固定/重命名/移动/拖拽排序 +
> `json_formatter_docs_v1` 持久化）、文本比较多文档标签（`text_compare_docs_v1` + `text_compare_options_v1`）
> 与 DiffView 分屏同步滚动核对、全局搜索按文件分组/行内命中高亮/50 条批次分页/逐文件替换、编辑器词级补全
> （`completion` + `onCompletionRequest` + 工具栏「补全」按钮）。详见 `prd/nsh-migration/08-round56-delivery.md`。

- 全局搜索文本模式：已按文件分组并支持每文件 50 条批次「加载更多」+ 行内高亮 + 逐文件/全部替换；命中统计按匹配行计，不提供 Tauri 的行内多命中独立计数。
- JSON 格式化器：已支持多文档标签（新建/切换/关闭确认/固定/重命名/移动/拖拽排序与持久化）+ 50 条格式化历史 + 大整数/高精度小数精度告警；每文档缩进覆盖（Tauri 的 per-doc indent override）仍为全局缩进设置。
- 文本比较：已支持多文档标签 + 左右文件打开 + 折叠未变 + 补丁导出 + 差异块双向应用；DiffView 分屏行对齐单纵向滚动天然同步滚动（nsh-base 原生），「隐藏未变行」由折叠未变 + 上下文 3 行覆盖。
- 编辑器：已接入 nsh/base Editor `completion` 词级补全（文档标识符前缀 ≥2、最多 50 条、10 万字符窗口，工具栏「补全」按钮触发）；仍无 LSP / Minimap / 吸顶 / hover / 括号着色。
- Markdown：不落盘粘贴图片资源、不提供打印导出（NSH 无打印通道）；外部修改冲突已由 N11.2 的 mtime 校验 + 冲突条覆盖。
- 图片工具剪贴板图片通过「粘贴图片」按钮读取（与 QR「粘贴图片 / 选择图片」），不注册全局 Ctrl+V 捕获以免影响文本输入。
- 颜色取色器使用 `nsh/base` ColorPicker + 12 预设色块，替代 Tauri 的原生 `<input type="color">`。

## 3. 执行结果（2026-12-20）

| 节点 | 结果 | 验证读数 |
| --- | --- | --- |
| N11.0 | 只读审计 Tauri 基准 → 12 项缺口分级（P1 5 / P2 7）；落盘计划与账本；分支 `nsh/n11-parity-gaps` | 审计清单；基线 `main == origin/main`（`b5948a7d`） |
| N11.1 | 纯 TSX 批次：文件夹分析结构化面板 + 模式感知选择器、文本比较文件/补丁/折叠、`json-tools.ts` 6 动作、24 条正则模板 + 搜索、Send-to 左右栏、重复行 TSV 导出 | 提交 `943ca038` → merge `976085a0` 已推送；`nsh check` 0；`nsh test` **295 passed**（Rust 264 + TSX 31） |
| N11.2 | Rust+TSX 批次：二进制护栏（`looks_binary` / `ERR_BINARY_FILE`）、搜索命中跳转行列（修 `goToLine` 列重置）、QR 图像输入自动切读取、剪贴板图片（`clipboard-image.ts` + parity 白名单）、编辑器 Markdown 分栏预览、`nsh/base` ColorPicker + 预设色块；修复 i18n 并行语言竞态；parity 增 N11 项 | 提交 `cc89321e` → merge `2e2c8f6a` 已推送；ext 264；`nsh test` **297 passed**（Rust 264 + TSX 33）；parity **13/13** |
| N11.3 | Markdown 保存 mtime 校验与冲突条（覆盖/重新载入/取消）+ 用例；README / `02` §10 / `03` §11 / 本计划回填；全量门禁 ×2；release 重新打包 + 便携打包 + 资产校验；性能 3 轮与真窗冒烟 | 提交 `e4728df5` → merge `f4590a5d` 已推送；`nsh test` **298 ×2**（40.3 s / 39.9 s）；`Qraft.exe` 81,452,032 B（77.68 MiB）；便携 zip 32,847,413 B（31.33 MiB，SHA256 `5a10c72c…91dc`）；更新归档 33,997,017 B；`latest.json` + SBOM 465 组件 + 资产校验 PASS；`nsh-perf.ps1 -Rounds 3` 中位 **333.9 ms / 84.98 MB / 0%** `BUDGET_OK`；真窗 `welcome/folder_analyzer/json_formatter` 标题 `Qraft`、截图 3 张非空 |
