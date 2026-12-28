# 第 77 轮：desktop-rune 端到端全流程交付计划（2026-12-28）

> 基线：`main` @ `5580152f`（已同步 `origin/main`；远端仅 `main`，无待合并分支）
> 技术栈：Rune / Rune Kit 上游 `dev` 最新快照 `5cd6a1aea5cf4aabc5ffedd46853a6fdda01ea62`（2026-12-28 16:58 +1100；`lock sha256 7ddab8f4…`）
> 功能基准：`apps/desktop-gpui` 当前实现为唯一功能基准，页面布局参考 GPUI，视觉沿用 Rune 现有 Linear 设计语言。
> 交付方式：「功能对齐 → UI 优化 → 性能优化」三阶段，每阶段独立提交、`--no-ff` 合并 `main` 后推送 `origin/main`，主分支始终可编译可测试。

## 0. 基线核对

| 项 | 结果 |
| --- | --- |
| 主分支 | `git pull --ff-only` 已是最新；远端分支仅 `main` |
| Rune 快照 | 已切到上游 `dev` 最新 `5cd6a1aea5cf`（原 `9c801146bf`）；`cargo check --offline` 通过，`Cargo.lock` 已同步（5237 行） |
| 功能差距审计 | 对照 GPUI 第 65/66/73–76 轮提交与源码：Office 新版式字段、Markdown 编码/预览/图片资产、编辑器 Markdown 视图/诊断可视化/右键菜单/每标签换行、Text compare 内联折叠、Shell 搜索/面板/历史/Toast、Base64 PDF 预览等 |
| 基准测试 | Phase 0 运行 `cargo test --locked`（见验收记录）；既有门禁 `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` 在阶段收口复跑 |

## 1. 阶段一 · 功能对齐（功能第一）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| F1.1 Office 版式数据对齐 | 将 GPUI `logic/office_layout.rs` 的新版式字段同步到 Rune：Word `VMerge` / 表格 `col_widths`、工作表 `formatted_cells`（数字/日期 `numFmt`）、`MAX_SHEET_ROWS`；Rune 工作表单元格优先展示格式化结果，Word 表格按列宽/纵合并渲染 | `cargo test logic::office_layout` 新增 vMerge/列宽/数字日期格式断言通过；Office 渲染冒烟通过 | 35 min |
| F1.2 Markdown 文件编码保真 | Markdown 打开/保存复用 `qraft_runtime::media::text_encoding`（探测/解码/原编码写回，UTF-16 BOM 不误判二进制），每标签记录编码并在状态栏展示；外部冲突比对按解码文本 | 新增 GB18030/UTF-16LE/二进制用例通过；既有 Markdown 冲突/外部修改用例全绿 | 30 min |
| F1.3 Markdown 预览增强 | 支持 `![alt](src "=WxH")` 图片尺寸（复用共享 `logic::markdown::ImageSize` 并在 rune-kit `image_frame` 应用）；代码块经 `code_frame` 增加语言行 + 复制按钮；`mailto:`/邮箱链接可打开 | 新单测覆盖尺寸映射与代码块帧；无头预览场景渲染通过 | 35 min |
| F1.4 Markdown 图片粘贴/拖入 | 剪贴板位图与拖入图片写入数据目录 `markdown-assets/` 并插入 `mdasset:` 引用；预览 `markdown_image_path` 解析 `mdasset:`；标签打开/保存保持相对本地优先 | 新增 `mdasset` 资产写入与预览解析测试；拖入/粘贴路径不走网络 | 30 min |
| F1.5 文本编辑器 Markdown 视图 | `.md` 标签提供「编辑 / 分屏 / 预览」三态控件，按 Tab 记忆；预览复用 rune-kit `Markdown`（与 Markdown 编辑器同一渲染口径），分屏可拖拽 | 交互测试：切换三态、预览渲染、双 Tab 记忆互不串、非 `.md` 不显示控件 | 35 min |
| F1.6 编辑器诊断可视化 | `language_snapshot` 诊断接入编辑器：错误/警告行弱底色 + 行号槽标记；状态栏诊断徽标可点击跳转到首条诊断行并补 tooltip | 新测试断言诊断行 fill / marker 与徽标跳转；`cargo test` 全绿 | 30 min |
| F1.7 编辑器右键菜单与每标签换行 | 文本编辑器右键菜单经 `field_menu` 追加「切换字符命名风格 / 切换大小写」；标题栏「视图」菜单新增每标签自动换行开关 | 菜单项选择后选区文本变换断言；换行开关改变当前标签渲染并随正文持久化 | 30 min |
| F1.8 Text compare 内联折叠 | 行内视图新增「折叠未变更」开关：长 Equal 段收敛为上下文 2 行 + 「隐藏 N 行」占位行，切换视图/选项重建 | 新逻辑测试覆盖长段折叠/短段保留；现有 compare 测试全绿 | 25 min |
| F1.9 Shell 搜索 / 面板 / 历史 / Toast 对齐 | `ToastKind::Warning`（替换无匹配提示用 Warning）；搜索替换查询 trim 与开关可访问态（checked/tooltip/焦点环/非法正则警示）；命令面板匹配高亮 + 选中左侧主色指示条 + 空态图标；历史页展示输出摘要/耗时、行焦点环与右键菜单（复制输入/输出、打开工具）、空态补命令面板动作；`.mdx` 归入 Markdown 编辑器；根上下文 `Ctrl+F` 打开全局搜索（编辑器/Markdown 仍保留查找） | 新增/更新对应测试：trim、Warning、面板高亮/指示条、历史元数据/菜单、mdx 路由、根 Ctrl+F；`cargo test` 全绿 | 45 min |
| F1.10 Base64 PDF 预览 | 解码 PDF 结果生成首页位图预览（复用纯 Rust `hayro` 渲染链路），新增 `Preview::Pdf` 并在输出卡片展示 | 单测：合法 PDF 产出位图、非法字节返回 None；输出卡片渲染断言通过 | 25 min |

## 2. 阶段二 · UI 优化（功能对齐后）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| U2.1 历史页与浮层表现力 | 历史行 64px 双行元数据布局（工具名 + 输入摘要 + 输出摘要/耗时）、hover/press/focus ring、右键菜单视觉；搜索浮层开关选中主色背景/危险描边/tooltip；命令面板高亮与指示条统一 Linear 令牌 | 渲染测试 + 控件状态断言；浅/深主题色均走 Theme token，无硬编码色 | 25 min |
| U2.2 编辑器 chrome | 状态栏编码/EOL/缩进/语言徽标可聚焦 + `role/aria/tooltip` + Enter/Space 触发；诊断徽标图标/颜色/tooltip；Markdown 三态控件紧凑对齐；minimap 当前视口/悬停细节 | 交互测试断言键盘激活与 tooltip；窄窗 960 宽下工具栏不裁切（headless 几何断言） | 25 min |
| U2.3 Markdown / Office 预览视觉 | 代码块标题行 + 复制按钮 hover/press 反馈；`=WxH` 图片受 640×360 约束；Office 合并单元格边框/表头粘性保持；拖放悬停高亮统一主色边框 | 渲染测试与无头场景通过；浅/深主题截图走查（本地证据不入库） | 20 min |

## 3. 阶段三 · 性能优化（针对性优化）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P3.1 编辑器每帧派生缓存 | 文本编辑器的 `stats`、`language_snapshot`（诊断/符号）、`fold_ranges`、`line_count`、`minimap_buckets`、`sticky_scope` 按文本修订号缓存；编辑/打开/切换/替换/接受补全等变更统一失效；渲染期只读缓存 | 新增基准单测（大文档重复渲染/缓存命中与编辑失效）记录前后实测倍率；既有编辑器测试全绿 | 40 min |
| P3.2 minimap 与高亮热路径 | minimap 按语法 token 采色并随修订号缓存（避免每帧全量扫描）；高亮 spans 复用缓存；大文本阈值降级保持 | 单测 + 计时对比；帧渲染无回归 | 25 min |
| P3.3 交互响应收口 | 输入/搜索/面板热路径去除每帧全量扫描（如只在查询或数据版本变化时重算）；reduce-motion 分支保持 | 全量测试 ×2 全绿；记录实测数据 | 20 min |

## 4. 收口门禁

- Rune：`bash scripts/check.sh`（fmt --check + clippy -D warnings + test）全绿 ×2。
- 静态门禁：`node scripts/check-rune-parity.mjs --release`、`check-rune-i18n.mjs`、`check-rune-ledger.mjs`、`check-rune-release-assets.mjs`（如资产未重建则按脚本口径说明）。
- 文档：`prd/rune-migration/66-round77-verification.md` 落盘（含实测数据与未落地边界），账本更新，`main == origin/main` 且工作区干净。

## 5. 边界

- 不改 `toolId`、`config.json`、`history.jsonl` 已发布契约；新增字段一律 `serde(default)` 兼容旧文件。
- 不改 Tauri / GPUI / NSH / mobile-cmp 业务代码；仅读 GPUI 作为功能对照与复用 `#[path]` 共享纯逻辑。
- 不新增网络访问；不改变本地优先与单实例数据隔离。
- 编辑器完整 LSP 协议 / 扩展宿主 / diff 编辑器族等 GPUI 既定架构边界不在本轮扩张；Rune 既有 6 项能力降级按实际交付更新台账。
