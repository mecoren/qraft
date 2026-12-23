# GPUI 第 65 轮：端到端三阶段交付验收（2026-12-24）

> 目标：按「功能对齐 → UI 优化 → 性能优化」三阶段在 `apps/desktop-gpui` 完成与 Tauri 参考壳的
> 功能/数据完整性/交互对齐，并交付可编译、可运行、可验证的生产构建。
> 计划：`prd/gpui-migration/78-round65-plan.md`。
> 版本基线：`gpui-kit 1.1.0` / `gpui 0.3.0`（crates.io 最新正式版，无更新预发布；`gpui-kit` GitHub
> main 的 `crates/kit/Cargo.toml` 版本仍为 1.1.0，当前锁版即最新版本，无旧版替代）。

## 1. 阶段一 · 功能对齐

### 1.1 数据完整性

| 改动 | 实现 | 验证 |
| --- | --- | --- |
| DOCX 导出不再压平未修改段落 | `logic/office_edit.rs`：文本未变的段落原样保留（含多 run/超链接/样式）；`office_editor` 仅提交编辑行 | `unchanged_paragraph_keeps_all_runs_and_links` 回归；全量测试通过 |
| Markdown 非 UTF-8 编码保真 | `markdown_editor.rs` 复用 `qraft_runtime::media::text_encoding` 探测/解码/原编码写回；UTF-16 BOM 不误判二进制；状态栏显示真实编码 | `load_file_preserves_legacy_encodings_and_handles_utf16_bom`（GB18030/UTF-16LE/二进制/强制打开） |
| Markdown 外部修改冲突 | 冲突条四选：覆盖保存 / 重新加载 / 磁盘快照对比 Tab / 取消；再次保存不再静默覆盖 | `markdown_external_conflict_requires_choice_and_overwrites` 覆盖冲突条渲染、未覆盖磁盘、点击覆盖后写盘与收起 |
| Markdown 文件/格式快捷键 | `EDITOR_KEY_CONTEXT` + `on_action`（新建/打开/保存/另存/关闭）；`Ctrl+B/I/E`、`Ctrl+Alt+1/2`、`Ctrl+Shift+X` | 编译期 key context / 全量测试通过 |
| Markdown 图片粘贴/拖入与二进制强制打开 | 剪贴板位图与拖入图片写入共享 `markdown_assets` 目录并插入 `mdasset:` 引用；预览解析 `mdasset:`；二进制错误条提供「仍要打开」 | `valid_asset_name`/`mdasset` 解析与强制读取单测；全量测试通过 |

### 1.2 壳层与交互

| 改动 | 实现 | 验证 |
| --- | --- | --- |
| 语言切换保留工具状态 | `set_language` 保留文档/编辑类视图（text_editor / markdown / pdf / office / text_compare / json_formatter），仅刷新缓存文案；其余轻量工具重建 | `markdown_relocalize_keeps_document_and_updates_language`；全量测试通过 |
| Popout Toast 归属本窗 | `toast_bus` 改为按 `AnyWindowHandle` 登记多窗口壳，创建窗口时安装，`notify` 按活动窗口路由 | 编译与全量测试通过；主窗/popout 共享工具实体仍反馈至所属窗口 |
| 快捷键录制取消 | 点击设置面板/标题栏/外部区域取消录制；再次点击同一字段关闭录制；Esc 保持 | 全量测试通过 |
| 搜索替换输入隔离 | 替换框聚焦时不再被面板捕获 ↑/↓/Enter | 全量测试通过 |
| 标题栏最大化图标刷新 | 窗口 bounds 观察到最大化状态变化时刷新 Titlebar 区域 | 全量测试通过 |
| 设置搜索跳转二级页签 | `settings_tools_tab` 按字段锚点自动切 Editor/JSON 子页签，滚动偏移按子页签内顺序计算 | 全量测试通过 |
| 全局搜索模糊匹配 | 功能模式工具/工具区块/页面/设置字段改为 `fuzzy_score`，同类内按相关度降序 | `global_search_scores_tools_and_features_with_fuzzy_matching`；全量测试通过 |
| 更新检查平台资产与安装方式 | latest.json 按当前平台/架构取资产（不再固定 Windows），更新弹窗展示安装方式（静默 NSIS / 手动下载；新增 zh/en i18n 键） | 全量测试通过；`check-gpui-i18n` 通过 |

### 1.3 工具能力对齐

| 工具 | 改动 |
| --- | --- |
| Base64 | 切换编码/解码方向清空输出/告警/文件状态并按新方向立即重算；渲染期改用 SharedString 避免 MB 级克隆 |
| Hash Calculator | handoff 自动切回文本模式；切换文本/文件模式清理旧结果 |
| Gzip | Ctrl+L 同步清空文件通道结果与状态 |
| QR Code | 粘贴/选择图片自动切到读取页；预览图上限提升到 1024px（不再 160px 模糊缩略） |
| HTML Codec | 补齐希腊命名实体解码（Alpha/Beta/…/pi）；All 模式 NBSP 转 `&nbsp;`（仅 ASCII 空白保留） |
| XML Formatter | 严格单根校验：拒绝多根、根外文本/CDATA、未闭合，保留合法尾部注释 |
| Basic Auth | `Basic` 方案前缀大小写不敏感且接受任意空白（空格/Tab） |
| JWT Parser | 仅含 `nbf` 且已生效判定为 Valid；接受整数/有限浮点时间声明并展示本地时间 |
| XSD Tester | 单侧输入上限由 2 MB 提升到 10 MB（与 JSON 后端上限一致） |
| JSON Formatter | JSONPath/JMESPath 查询与树视图改用智能解析（XML/YAML/TOML/Properties/URL 等）；Tab 栏支持横向滚动并跟随活动 Tab；输入次要动作收敛进「更多」菜单并按输出/折叠态缓存树形解析结果 |
| Regex Tester | 单元测试用例改为多行输入；会话持久化模式（match/replace/tests/tools）；Ctrl+Enter 运行；编译错误点击定位并选中出错字符；窄宽参考列表改为上下排版 |
| Markdown | 见 §1.1；能力提示与 Office/PDF 文案同步校正（中英） |

## 2. 阶段二 · UI 优化

- 设置 → 通用：修复「从 Rune 导入偏好」「剪贴板智能检测」卡片文本列溢出导致导入按钮被裁切（`flex_1 + min_w_0`，按钮 `flex_shrink_0`）。
- JSON 格式化器工具栏：输入区仅保留 输入 / 打开文件 / 格式化 / 更多 / 历史；修复与压缩、转义、展开、排序、转换、时间戳、清空移入「更多」下拉；960×640 下不再截断主格式化按钮。
- Regex 三栏比例调整为 32/34/34，参考列表改为语法行 + 说明行上下排版；960×640 下模式页签与复制按钮保持完整可见（复制收敛为 24px 图标按钮 + tooltip），解释树节点加 `min_w_0/flex_wrap` 换行约束，逻辑说明不再越界或逐字换行。
- PDF 空态工具栏：无文档时「合并全部 Tab / 打开 PDF」按钮附带文字标签（有文档时保持 Tauri 同款 28px 图标按钮），并补悬浮提示与 aria 标签。
- 能力文案校正（zh-CN 源 + en-US 同步，重新生成 i18n）：
  - About → 能力边界（PDF/Office/Markdown/Editor/Tauri 提示）；
  - Office 工具底部说明（版式还原、DOCX 保真、xlsx 合并、PPT 图片）；
  - Markdown 工具能力提示（表格/HTML 内联编辑、mdasset 图片、编码、冲突处理）；
  - PDF 工具说明（连续多页位图、表单/标注/页面图片导出）。
- 截图走查（1200×800 与 960×640）：欢迎页浅/暗色、设置通用/工具、关于能力边界、JSON、Regex、Markdown、Office 均目检；
  并新增无头回归 `json_formatter_overflows_secondary_actions_into_more_menu` 锁定工具栏收敛；证据存于本地 `dist/ui-r65-p2b/`、`dist/visual/r65/`（不入库）。

## 3. 阶段三 · 性能优化

- JSON 树形视图缓存（`TreeCache`，按输出文本哈希/长度 + 折叠态 + `tree_touched` 缓存解析结果、容器路径与行）：避免每帧/悬停重解析与重建。
- Base64 渲染路径去除输入/输出大文本 `String` 克隆（改用 `SharedString` 借用）。
- 既有 Mermaid / 数学公式缓存继续受 `MATH_CACHE_MAX = 256` 约束；工具视图 LRU 上限 8（与 Tauri keepalive 对齐）。
- 动效 reduced-motion 审计：遮罩/面板/Toast/页面切换/侧栏/图标动效均已有 `cx.reduce_motion()` 分支；本轮未新增绕过分支的动画。

### 3.1 实测结果

| 项 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check`（GPUI + 根） | 通过 |
| `cargo clippy --all-targets -- -D warnings`（GPUI） | 通过 |
| `cargo test --locked`（GPUI） | **697 passed / 0 failed** ×2（26.88s / 26.11s；另 3 次全量均 697 passed） |
| `node scripts/check-gpui-parity.mjs --release` | **20/20** |
| `node scripts/check-gpui-i18n.mjs` | zh 2354 / en 2354 · 静态引用 1743 全命中 · 硬编码 0 违规 — 通过 |
| `node scripts/check-gpui-capability-ledger.mjs` | tools 46/46 · rows 106 · 已实现 102 / 降级 4 = 3.8% — 通过 |
| `node scripts/check-three-shell-external.mjs` | PASS 0 / BLOCKED 13（状态一致） |
| release 构建（`cargo build --release --bin qraft-gpui`） | 完成；exe **71,144,960 B（67.85 MiB）** |
| 打包 / Setup / SBOM / SHA256SUMS | `dist/gpui-r65-release/`：便携 zip **25,295,038 B（24.12 MiB，sha256 3013a152…067165）**；Setup **18,324,003 B（17.48 MiB，sha256 34b96107…d9ea13）**；SBOM **363,957 B / 1052 组件**（sha256 b8aba7ac…352f7）；`check-gpui-release-assets` 3/3 哈希一致；`check-gpui-budgets --strict` 通过（exe 71.14≤90MB / zip 25.30≤32MB） |
| 冒烟（`gpui-smoke.ps1`，46 工具） | **TOTAL 46 FAIL 0 ×2**（两轮连续通过） |
| 启动 / RSS / 空闲 CPU（`gpui-perf.ps1 -Rounds 3 -IdleSeconds 10`） | external 410/312/301ms（中位 **312ms**）、firstFrame 342/354/335ms（中位 **342ms**）、RSS **76.5MB**、空闲 CPU 0.31/0/0.62%（中位 **0.31%**）；测量期间存在并行 workspace rustc 构建负载；预算门禁（首帧 550ms / RSS 100MB / CPU 1%）全部通过，RSS/CPU 达到目标（≤80MB / ≤0.5%）；复测（无外部构建负载，`dist/perf-2026-12-24-gpui-r65-quiet.json`）：external 452/250/444ms（中位 444ms）、firstFrame 342/279/554ms（中位 342ms）、RSS 76.6MB、空闲 CPU 0.47%，同样全部通过预算与目标 |
| 长会话 3 轮（12 工具 × 3） | **36/36** 切换完成；baseline 77.29MB → steady 132.00MB → final 137.08MB / peak 143.11MB，steadyGrowth **3.8%** ≤20% — 通过 |
| UIA 走查（`gpui-a11y.ps1`） | **nodes=65 / interactive=64 / unnamedInteractive=0 / passed=True**（非 NVDA） |
| 视觉矩阵（`run-visual-matrix.ps1 -Shell gpui`） | welcome/editor/pdf × 1200×800 + 960×640 共 6 张截图非空（`dist/visual/r65/`） |
| 根 workspace rust 门禁 | `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` 通过；`cargo test --workspace --locked` 全部通过（根包 85、runtime/core/tauri 集成等） |

## 4. 遗留边界（不伪装完成）

- 外部 gate 仍 BLOCKED：NVDA 真机、Microsoft 拼音真机组合输入走查、Windows Authenticode 签名、macOS 公证、
  非 Windows 真机发布资产（`check-three-shell-external.mjs` 登记 13 项）。
- 能力降级 4 项：外部 LSP、加密 PDF、Base64 音视频内嵌播放、非 Windows 视频转 GIF；Markdown 仍非完整
  TipTap 级 WYSIWYG（表格单元格与 HTML 块可内联编辑）。
- 仅 Windows x64 实测发布；macOS/Linux 由源码与 CI 矩阵覆盖。
- 基线既有现象（非本轮引入）：`gpui 0.3.0` 的 debug 断言在窗口被外部激活时对重复 AccessKit node id 触发 panic；
  已在 `31163a3` 基线 debug 复现；release 构建按上游逻辑静默丢弃重复节点、不受影响（本报告实测均基于 release）。
