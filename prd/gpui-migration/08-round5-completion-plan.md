# Qraft GPUI 第五轮平价收口计划（v5.0）

> 日期：2026-12-07 · 基线：`main` @ `9530b3d`（编辑器第四轮收口，43 工具视图接入）
> 参考：布局/交互/功能以 Qraft Tauri 壳（`apps/desktop-tauri/src/` + `apps/desktop-tauri/src-tauri`）为准；组件工艺、动效与性能范式以
> `C:\Develop\project\00_AI\Argus` 为唯一参照（Argus 为 AGPL-3.0，仅移植规范与手法，不拷源码）。
>
> 范围沿用 2026-12-04 的能力决策：PDF / Office / Markdown 三工具在 GPUI 侧保持砍掉
> （CAP-02 / CAP-03 / CAP-04，Tauri 壳继续提供），GPUI 交付 = 43 工具 + 4 页面 + 浮层。
> 本轮不新增 toolId、不改已发布数据契约、不动 Tauri 前端行为。

---

## 1. 目标与完成定义（Oracle）

**目标**：把 GPUI 壳从「主路径可用」推进到「可日常替代 Tauri 壳」：关闭 06 计划遗留的全部
用户可见差距，交互/视觉与 Tauri 逐区域对齐，性能有可复现证据，release 产物可交付。

**完成条件（全部满足才算完成）**：

| # | 判据 | 验证方式 |
| - | ---- | -------- |
| O1 | 质量门禁全绿：`cargo fmt --check`、`cargo clippy -p qraft-gpui --all-targets -- -D warnings`、`cargo test -p qraft-gpui`、根包 + `qraft-core` + `qraft-runtime` `cargo test`、`pnpm lint`、`pnpm typecheck`、`pnpm test` | 逐条命令实际退出码 0 |
| O2 | 生成物与台账一致：`gen-gpui-{theme,i18n,about} --check`、`check-gpui-tools` 43/43、`check-gpui-ledger --strict` | 脚本输出 |
| O3 | 43 工具 + 4 页面 + 浮层全部可进入；无 `todo!` / `unimplemented!` / 占位文案 | `rg` 扫描 + `QRAFT_GPUI_TOOL` release 冒烟 43/43 |
| O4 | 本轮清单全部落地：文本比较多 Tab/F7/块拷贝/同步滚动/隐藏未变更；文件夹分析进度取消/search 结果面板；JSON 历史 popover/剪贴板填充/精度警示/JMESPath；输出区「发送到」；侧栏折叠动效；编辑器 Tab 拖拽排序 | 对应单测 + 截图 |
| O5 | 设置项写回 `config.json` 后重启保留；GPUI 专属项进 `prefs.json`；`tool_prefs.text_compare_*_v1` 与 Tauri 同槽 | 集成测试 + 手工重启 |
| O6 | 视觉核对：标题栏/侧栏/欢迎/设置/关于/搜索/命令面板/工具页与 `baseline/` 并排无错位；本轮改动页面有新截图 | 截图证据 |
| O7 | 性能：release 冷/热启动、空闲 RSS、10 万行编辑器与大文件视图数据写入 `evidence/performance-gpui.md`；热启动与空闲 RSS 不劣于本轮基线，字体枚举移出首帧 | 实测记录 |
| O8 | 交付：release `qraft-gpui.exe`、便携 zip、冒烟脚本全过 | `scripts/package-gpui-portable.mjs` + 冒烟输出 |

> 说明：Argus 是任务管理器，页面内容与 Qraft 不同，「与 Argus 逐像素一致」不适用于页面内容；
> 本计划按可客观检查的口径把「一致」落为：相同 GPUI Kit 组件工艺、相同动效规范、同量级性能。

---

## 2. 基线核对（2026-12-07 实测）

- `cargo test -p qraft-gpui`：325 passed / 0 failed（1.99s）。
- `check-gpui-tools.mjs`：43 registered / 43 expected（3 cut）— OK。
- `check-gpui-ledger.mjs --strict`：1267 行，已实现 621 / 降级 385 / 砍掉 261，通过。
- 工作区仅有两个未跟踪的 `.zcode/plans/*.md`（前序会话产物，不纳入本轮代码提交）。
- 已知未收口（06 计划第 8.1 节 + 本轮审计）：编辑器 Tab 拖拽、状态栏弹层键盘导航、
  文本比较工作区、文件夹分析进度/取消/明细、JSON 历史/剪贴板/精度/JMESPath、工具级「发送到」、
  侧栏折叠动效、启动字体枚举。

---

## 3. 阶段、节点与交付标准

> 时间按连续执行的工作量估算（人日）；每个阶段一次独立提交（Conventional Commits 单行中文），
> 阶段内红即修，不把红留到下一阶段。提交直接进 `main`（用户本轮明确要求）。

### R0 审计与基线（0.5 人日）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R0-1 | 逐工具/逐区域对照 Tauri 源码，形成真实差距表（只列用户可见差异，剔除台账里已实现项） | 本文件 §4 差距表 | 代码对照 |
| R0-2 | 固化基线：测试数、工具数、台账分布、工作区状态 | 本文件 §2 | 实测输出 |
| R0-3 | 计划入库 | 本文件提交 | `git log` |

### R1 文本比较工作区（2 人日）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R1-1 | 多文档模型：`CompareDoc`（original/modified/文件名/标题/pinned/id），new/close/switch/rename/pin/swap；标题由原始侧首行派生 | 与 `textCompareStore.ts` 语义一致 | 纯函数单测 |
| R1-2 | Tab 栏：h-7 VSCode 风格、激活 3px 主色条、关闭确认、右键菜单（重命名/固定/关闭）、中键关闭、Tab 溢出滚动 | 截图 + 交互 | 无头单测 + 截图 |
| R1-3 | 持久化：`tool_prefs.text_compare_docs_v1` 文档槽 + `tool_prefs.text_compare_options_v1` 选项槽（防抖、hydrate 前不覆盖、20 万字符截断） | 重启恢复；与 Tauri 共槽 | 单测 + 重启 |
| R1-4 | 差异视图：对齐双栏、行号、红绿背景、隐藏未变更区折叠、相似度/统计、降级提示 | 与 Tauri `TextDiffView` 视觉对齐 | 单测 + 截图 |
| R1-5 | 差异导航：F7 / Shift+F7 在块间跳转并选中；工具栏上一处/下一处 | 跳转定位正确 | 单测 |
| R1-6 | 块拷贝：WinMerge 式按块替换对侧；纯增/纯删插入锚点语义与 Tauri 同口径 | 与 `applyDiffBlockCopy` 同结果 | 移植单测（表驱动） |
| R1-7 | 同步滚动：双栏共用滚动偏移（单一对齐列表天然同步）；隐藏未变更时保持块定位 | 滚动一致 | 手工 + 截图 |
| R1-8 | 文件装入：两侧分别打开文件/拖放、文件名与语言记录、补丁文件名头 | 拖放两文件各入一侧 | 手工 |
| R1-9 | 导出补丁：保存为 `.patch` 文件（非仅剪贴板），文件名与 Tauri 一致 | 文件落盘内容正确 | 单测 + 手工 |

### R2 文件夹分析完整面板（1.5 人日）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R2-1 | ToolService 增加流式执行句柄（事件流 + CancellationToken + 进度回调） | `execute_stream` 可用，不泄漏 Tokio | 单测 |
| R2-2 | 进度与取消：运行中显示已处理文件数/当前路径，取消返回 `cancelled` 部分报告 | 取消后 UI 回空闲并可重跑 | 单测 + 手工 |
| R2-3 | search 模式配置：模式/大小写/全词/正则/最大结果/包含隐藏 | 参数与后端白名单一致 | 契约测试 |
| R2-4 | 扫描结果面板：概览卡 + 四类明细（最大文件/类型/目录/最新修改）虚拟列表/表格 | 与 `ScanResultsPanel.tsx` 对齐 | 截图 |
| R2-5 | 搜索结果显示：命中摘要、文件分组、截断/取消徽标 | 与 `SearchResultsPanel.tsx` 对齐 | 截图 |
| R2-6 | file 模式：单文件解析面板（类型/大小/行数/编码/哈希） | 可用 | 手工 |

### R3 JSON 格式化器收口（1.5 人日）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R3-1 | 文档历史 popover：最近文档、固定、恢复、删除、清空；防抖持久化 | 与 Tauri 历史行为一致 | 单测 + 截图 |
| R3-2 | 剪贴板填充条：检测到 JSON 时提示一键填充；关闭后本次会话不再弹 | 填充进当前文档 | 单测 |
| R3-3 | 精度警示：超长整数/浮点被 `serde_json` 改写时显示告警（不静默） | 警示可见 | 单测 |
| R3-4 | JSONPath / JMESPath 引擎切换：查询结果表、错误定位、复制路径 | 两种语法各自可用 | 单测 |
| R3-5 | 工具栏/状态栏补齐：转义/去转义/展开嵌套/排序/压缩/修复/转文本/树形与统计 | 与 Tauri 按钮全集一致 | 截图 |

### R4 工具级「发送到」与快捷键（1 人日）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R4-1 | 共享 `send_to` 菜单：按目录过滤可接收工具、键盘可达、悬停说明 | 菜单可开可发 | 单测 |
| R4-2 | 接收通道：`ShellShared` 待处理载荷，打开目标工具后注入；消费一次即清 | 发送→打开→内容到位 | 单测 |
| R4-3 | 首批接线：Base64 / Hash / AES / BasicAuth / JSON / Certificate / TextCompare | 输出区菜单可用 | 单测 + 手工 |
| R4-4 | 全局快捷键补齐：Ctrl+Shift+A 关于、Ctrl+, 设置、Ctrl+Shift+F 搜索、Ctrl+H 历史与设置页录制一致 | 键位表与 Tauri 一致 | 单测 |

### R5 编辑器与壳层剩余项（1 人日）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R5-1 | 编辑器 Tab 拖拽排序（含固定 Tab 边界、持久化顺序） | 拖拽后顺序保留 | 单测 + 手工 |
| R5-2 | 状态栏弹层键盘导航（缩进/编码/EOL/语言：上下/Enter/Esc） | 全键盘可操作 | 单测 |
| R5-3 | 侧栏折叠动效：宽度 167ms 缓动 + 文字淡出，遵循 `reduce_motion` | 折叠不闪跳 | 截图 + 单测 |
| R5-4 | 菜单/浮层动效对齐 Argus：打开裁剪展开 167ms、关闭 83ms、无投影；对话框遮罩 167ms | 视觉核对 | 手工 |
| R5-5 | 按钮 hover/active/focus 统一 token，修复残留 ghost 语义 | 全工具无样式断裂 | 截图抽查 |

### R6 性能与交付（1 人日）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R6-1 | 启动：字体枚举移出首帧（设置页首次打开时惰性枚举并缓存），启动计时埋点（`QRAFT_GPUI_STARTUP_TRACE=1`） | 热启动较基线下降或持平 | release 实测 |
| R6-2 | 空闲：确认无轮询空转（剪贴板/外部修改/更新检查按需），空闲 RSS/CPU 记录 | 数据入证据 | 实测 |
| R6-3 | release 构建 + 43 工具冒烟 + 大文件/万行列表性能复测 | FAIL 0 | 冒烟输出 |
| R6-4 | 便携 zip + 运行/回退说明更新 | 产物可解压运行 | 手工 |

### R7 验收（0.5 人日）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| R7-1 | 全量门禁（O1/O2） | 全绿 | 命令输出 |
| R7-2 | 截图：本轮改动页面与 Tauri baseline 并排 | `evidence/` 新图 | 目视 |
| R7-3 | 台账回填（本轮已实现项）+ 计划文档收尾 | `--strict` 通过 | 脚本 |
| R7-4 | 遗留事项清单（只列真实未做，不粉饰） | 文档 | 审阅 |

---

## 4. 差距表（R0 审计产出）

> 状态：`本轮做` / `已在` / `砍掉(决策)`。仅列用户可见或影响日常使用的问题。
> 详细行号证据见各阶段提交说明与 `01-ui-parity-inventory.md` 回填。

| 区域 | 差距 | Tauri 基准 | GPUI 现状 | 状态 |
| ---- | ---- | ---------- | --------- | ---- |
| 文本比较 | 多文档 Tab（新建/关闭/切换/固定/重命名/持久化） | `TextCompare.tsx` + `textCompareStore.ts` | 单文档双输入 | 本轮做 |
| 文本比较 | F7 / Shift+F7 差异导航 | `TextDiffView.tsx` | 无 | 本轮做 |
| 文本比较 | WinMerge 式块拷贝 | `applyDiffBlockCopy` | 无 | 本轮做 |
| 文本比较 | 同步滚动 / 隐藏未变更 | `TextDiffView.tsx` | 单一列表，无开关 | 本轮做 |
| 文本比较 | 导出 `.patch` 文件 | `downloadText` | 仅复制剪贴板 | 本轮做 |
| 文件夹分析 | 进度 / 取消 | `useAnalyzerTask.ts` + 流式事件 | 只有忙碌禁用 | 本轮做 |
| 文件夹分析 | 扫描明细四类表 | `ScanResultsPanel.tsx` | 概览 + 最大文件列表 | 本轮做 |
| 文件夹分析 | 搜索选项（Aa/词/正则/上限）与结果面板 | `FolderAnalyzer.tsx` | 仅 pattern | 本轮做 |
| 文件夹分析 | file 模式 | `FileInspectPanel.tsx` | 无 | 本轮做 |
| JSON 格式化器 | 历史 popover（固定/恢复/删除/清空） | `JsonFormatter.tsx` | 无 | 本轮做 |
| JSON 格式化器 | 剪贴板填充条 | `JsonFormatter.tsx` | 无 | 本轮做 |
| JSON 格式化器 | 大数精度警示 | `JsonFormatter.tsx` | 无 | 本轮做 |
| JSON 格式化器 | JSONPath / JMESPath 切换 | `JsonFormatter.tsx` | 仅 JSONPath | 本轮做 |
| 工具 | 输出区「发送到」 | `send-to-menu.tsx` | i18n 键存在、无实现 | 本轮做 |
| 壳层 | 侧栏折叠动效 | CSS 过渡 | 瞬时切换 | 本轮做 |
| 编辑器 | Tab 拖拽排序 | `EditorTabsBar` | 无 | 本轮做 |
| 编辑器 | 状态栏弹层键盘导航 | Tauri 原生 select | 仅鼠标 | 本轮做 |
| 启动 | 首帧同步枚举系统字体 | 按需 | `all_font_names()` 构造时执行 | 本轮做 |
| PDF/Office/Markdown | 工具入口与编辑器 | Tauri 提供 | 砍掉（CAP-02/03/04） | 砍掉(决策) |
| Monaco 多光标/Minimap/LSP | 编辑器能力 | Tauri 提供 | 砍掉（CAP-01） | 砍掉(决策) |

---

## 5. 统一技术规格

- **布局**：`ui/shell.rs` 根 = 标题栏 + 侧栏 + 内容 + 浮层；内容页面各自滚动；
  工具页 = 配置卡 + 主区分栏（`ResizablePanelGroup` 等价 `split_half`）+ 26px 面板标题栏。
- **动效**：只动 GPU 友好属性（宽高/透明度/位移）；时长 167ms 开、83ms 关、悬停 120ms；
  `cx.reduce_motion()` 时跳过；不引入每帧计时器。
- **列表**：一律 `uniform_list`，行高固定；10 万行只渲染窗口；render 内不做 IO。
- **持久化**：`config.json` 已发布字段与 `tool_prefs.<slot>` 不变；GPUI 专属偏好进 `prefs.json`；
  写入走 runtime 原子存储；hydrate 完成前不覆盖用户操作。
- **i18n**：zh-CN 源 + en-US 同步；新文案先进 `apps/desktop-tauri/src/i18n/locales/**` 再跑 `gen-gpui-i18n.mjs`。
- **测试**：纯逻辑单测放模块内；交互/状态用 GPUI 无头测试；UI 视觉用截图对照。
- **提交**：每阶段一次；信息 `feat(gpui): …` / `fix(gpui): …` / `refactor(gpui): …` / `perf(gpui): …`；
  用户本轮要求直接进 `main`。

---

## 6. 风险与对策

| 风险 | 对策 |
| ---- | ---- |
| 文本比较 Tab/块拷贝改动面大 | 先写纯函数（块拷贝/标题派生/持久化规整）单测，再接 UI；复用 `diff.rs` 对齐行 |
| 流式执行引入 Tokio 泄漏 | 只在 `ToolService` 内持有 runtime；GPUI 侧只 await channel/事件 |
| 字体惰性化破坏设置页初值 | 保底默认列表，首次打开设置页后台枚举后刷新；失败回退"默认" |
| 截图证据不可复现 | 固定窗口尺寸/主题/语言，命令写入 `evidence/README.md` |
| 并行 agent 构建锁 | 子 agent 只写文件不跑 cargo；主会话统一编译与修 lint |
| 与 Tauri 数据抢写 | 复用 `JsonConfigStore` 原子写；工具文档单槽替换，保留其它槽 |

---

## 7. 本轮不做

- 不删除/回退 Tauri 壳；不修改 `apps/desktop-tauri/src/` 前端行为。
- 不新增 toolId；不迁移收藏/最近使用持久化格式。
- 不做 PDF/Office/Markdown（沿用已批准能力决策）。
- 不重写 GPUI Kit 自身组件；缺口以本仓库薄封装补齐。

---

## 8. 执行进度（2026-12-07）

- R0 完成：计划与差距表入库（`e4960b5`）。
- R1 / R2 / R4 / R5 主体完成：文本比较多文档工作区、文件夹分析流式进度 / 取消 / 三模式 /
  明细面板、发送到与 handoff 消费、快捷键热更新、Tab 拖拽、字体惰性枚举等
  （`85c8dcb`）。
- R3 完成：JSON 历史、剪贴板填充、精度警示、JSONPath / JMESPath、自动格式化与缩进接入
  （`2a7e5f9`）。
- R6 / R7 进行中：release 构建、43 工具冒烟、性能与截图证据见
  `09-round5-verification.md`。
- R5 的「状态栏弹层键盘导航」与 R5-4 的 Argus 式菜单裁剪动效未纳入本轮，
  已在 `09` 的已知差异中登记。
