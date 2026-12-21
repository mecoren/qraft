# 第 56 轮 · desktop-nsh 端到端三阶段交付（2026-12-22）

> 范围：`apps/desktop-nsh`（TSX 混合壳，nsh 0.10.1，ext `qraft-native`）。
> 基准：`apps/desktop-tauri` 为功能 / 业务能力唯一真相源；保持现有 Linear 设计语言。
> 计划与账本：`prd/round56-nsh-gpui-delivery.md`、`.goal-loop-ledger.md`「第 56 轮 NSH/GPUI 三阶段交付」。

## 1. 技术栈核验

| 依赖 | 互联网最新（2026-12-22 核验） | 项目锁定 |
| --- | --- | --- |
| nsh CLI | **0.10.1**（crates.io 2026-12-18；GitHub tag `v0.10.1` = `b799cb0`） | `%USERPROFILE%\.cargo\bin\nsh.exe` = `nsh 0.10.1 (b799cb0)`；`nsh.json` `nsh >= 0.10.1` |
| nsh-core / nsh-base / nsh-updater | **0.10.1**（crates.io 2026-12-18） | ext `qraft-native` `nsh-core = "0.10.1"` |
| nsh nightly（预发布） | 2026-12-21 `31e5a00` | 不采用：main 快照版本仍为 `0.10.0`，与 `nsh-core 0.10.1` 不兼容（非更新版本） |

## 2. 阶段一 · 功能对齐（Tauri 唯一基准）

| 节点 | 交付内容 | 验证 |
| --- | --- | --- |
| N1 JSON 多文档工作区 | 复用 `TabStrip`（新增可选 `onNew` 新建按钮）：新建 / 切换 / 关闭确认 / 固定 / 重命名 / 左右移动 / 拖拽排序 / 中键关闭；每文档独立内容 + 首行派生标题（`json-N` 自动命名 / 手动重命名后不再派生）；`prefs.load_tool/save_tool` 持久化 `json_formatter_docs_v1`（800ms 防抖 + untouched 守卫 + 字段守卫）；所有内容变换 / 历史 / 剪贴板 / 发送到统一 `setActiveContent` | `nsh test` **301 passed**（新增多文档用例）、`nsh check` 0 错误、parity 13/13 |
| N2 文本比较多文档 + 同步滚动 | `TabStrip` 多文档（左/右内容独立、`compare-N` / 首行派生标题、关闭确认 / 固定 / 重命名 / 移动 / 拖拽排序）；持久化 `text_compare_docs_v1` 与 `text_compare_options_v1`（忽略空白/大小写/换行，Tauri 同契约）；交换 / 差异块应用 / 发送到统一 `setActiveCompareSides`；DiffView 分屏行对齐单纵向滚动，两侧天然同步滚动（nsh-base 原生） | `nsh test` **302 passed**、`nsh check` 0 错误、parity 13/13 |
| N3 全局搜索增强 | `searchEditorGroups` 按打开标签分组（真实命中行 `count` / 批次截断 `truncated` / 单行预览 300 字符窗口 + 匹配区间）、`editorSearchRanges` 行内命中高亮、每文件 50 条批次 + 「加载更多」、头部 `已载入 / 总数`、`replaceInEditorDoc` 逐文件替换 + toast；保留 `searchEditorTabs` 兼容包装与全部替换 | `nsh test` **303 passed**、`nsh check` 0 错误、parity 13/13 |
| N4 编辑器词级补全 | `editorWordCompletions`：文档 `[A-Za-z0-9_]` 标识符、前缀 ≥2 字符、更长的前缀匹配词、去重、长度再字典序、最多 50 条、大文件光标前后各 10 万字符窗口（与 GPUI `completion.rs` 同口径）；`nsh/base Editor` `completion` + `onCompletionRequest` → `presentCompletions`（延后一拍覆盖工具栏触发焦点切换）；工具栏「补全」按钮（`editor-complete`） | `nsh test` **304 passed**（含候选过滤/排序纯函数断言）、`nsh check` 0 错误、parity 13/13 |

已登记的剩余边界（不冒充完成）见 `prd/nsh-migration/06-n11-parity-gap-plan.md` §2（Markdown 图片粘贴资源 / 打印、
编辑器 Minimap / 吸顶 / hover / 括号着色；JSON per-doc 缩进覆盖；全局搜索多命中行内独立计数）。

## 3. 阶段二 · UI 优化

- 文本比较工具栏与 JSON 输出头部改为 `flex-wrap` 可折行（`min-h-10` / `min-h-7` + 纵向内边距），修复 720px 最小窗宽下的横向溢出。
- `TabStrip` 外层 `role="tablist"`、标签项 `role="tab"` + `accessibilityState.selected`，读屏可识别活跃标签。
- 新视图（JSON / 比较多文档）沿用现有 Linear 面板与工具栏规范（`rounded-[14px]` 卡片、`h-7` 面板头、`ToolHeader` 12px 标题区）。

## 4. 阶段三 · 性能与发版产物

| 项 | 读数 |
| --- | --- |
| `nsh check` | 通过（无类型错误） |
| 隔离环境 `nsh test` | **304 passed / 0 failed**（40.6s，最终 U1 后复跑；N1→N4 逐节点 301→304） |
| `nsh package --target windows --out .nsh/out` | 通过（3.7s，复用缓存 release runner）：TSX bundle **657.5 KB js / 740.3 KB bytecode** |
| `package-windows.mjs --skip-build` | 通过：`Qraft.exe` **81,452,032 B**（77.68 MiB）；便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip` **32,857,711 B**（31.33 MiB）；更新归档 `Qraft-0.3.8-windows-x86_64.zip` **34,007,302 B**；`latest-nsh.json` sha256 `30209679…823869`；SBOM **465 组件** |
| `check-nsh-release-assets --dir dist/nsh` | **PASS**（7 资产哈希 / SBOM 字段一致） |
| `nsh-perf.ps1 -Rounds 3 -IdleSeconds 3 -Enforce` | **BUDGET_OK**（`dist/perf-2026-12-22-nsh.json`）：启动中位 **346.7ms**（首轮 496.3 / 346.7 / 313.7；预算 550）、RSS 中位 **85.17MB**（预算 100）、空闲 CPU **0%**（预算 1%）。首次采样处于并发构建负载 55%（中位 1919ms）不作定稿，安静窗口复测通过 |
| `check-nsh-parity` | **13/13**（nsh 0.10.1 (b799cb0)） |

## 5. 边界与未变项

- 非目标 / 未变：Markdown 图片粘贴资源与打印（NSH 无打印通道）、编辑器 LSP/Minimap/吸顶/hover/括号着色、JSON per-doc 缩进覆盖。
- 外部 gate 仍 BLOCKED：`nsh.json` 未配置生产 `updater.publicKey`、真实 Release 更新下载→验签→安装未端到端执行（`node scripts/check-three-shell-external.mjs` 如实登记）。
