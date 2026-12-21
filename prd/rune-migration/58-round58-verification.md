# Rune 第 58 轮验收记录（最新 rune 技术栈 · 功能对齐 → UI 优化 → 性能优化 · 生产交付）

> 2026-12-22 · 基线 `main @ 96a9090` · 分支 `feat/rune-round58-delivery`
> 计划：`prd/rune-migration/57-round58-e2e-delivery-plan.md`
> 范围：`apps/desktop-rune`、对齐报告、README、验收记录、账本。

## 1. 结论

> D1 生产交付回填中（功能 / UI / 构建 / 打包 / 性能 / 门禁最终证据见后续章节）。

| 项 | 结果 |
| --- | --- |
| 最新技术栈 | rune / rune-kit 快照升级到上游 `dev` 最新 `9c801146bf1fea6c7742718566d84a1931efaecf`（2026-12-22 09:01 +1100）；`fetch-rune-snapshot.sh --check` commit 与 lock sha256 `b60b184d326b36d35c06184cd1ba9e3850265bb608f4f01445e7130fdb1f2315` 一致；`cargo check --all-targets` 通过 |
| 功能对齐 | 46/46 工具分发、46/46 README 快捷键、release 23/23 parity 通过；新增 Markdown 源码查找/替换、外部修改轮询与保存冲突三选处理、文本编辑器词级补全 |
| UI 优化 | 新增 `markdown-find` / `markdown-external` / `markdown-conflict` / `editor-completion` 场景（共 69 个）；1200×800 与 800×600 截图逐屏核对无溢出；窄窗保存冲突条单行完整 |
| 性能优化 | Markdown 大纲与字数统计按 `(标签 id, TextEdit revision, 长度)` 缓存；外部修改 2s 节流、自动保存 800ms 节流；查找仅在开启时计算 |
| 门禁 | 待 D1 最终回填 |
| 构建与便携包 | 待 D1 最终回填 |
| 真窗性能 | 待 D1 最终回填 |

## 2. 阶段一 · 功能对齐（Tauri 唯一基准）

### 2.1 本轮补齐 / 强化

| 项 | 改动 | 验收 |
| --- | --- | --- |
| Markdown 源码查找/替换 | `markdown_find` 复用 `FindOptions`；匹配/步进/替换纯函数支持 Aa、整词、正则、替换开关、当前/总数、上一个/下一个、全部替换与 `$1`/`${name}` 捕获组；源码匹配全文底色高亮与当前匹配强调；`Ctrl+F` 打开（预览/富文本切分屏）、Enter/Shift+Enter 步进、Esc 关闭并归还源码焦点 | 新增 3 条回归（匹配/替换/正则捕获、预览切分屏、快捷键与 Esc 路径）通过 |
| Markdown 外部修改与保存冲突 | 2s 节流轮询有路径标签的磁盘 mtime/内容（>8MB 只比较 mtime），外部改写标记标签并在标签条显示警示图标；活动标签外部修改条（重新载入 / 保留本地）；保存冲突条（覆盖保存 / 重新载入 / 取消），覆盖后继续保存并关闭流程；重载/保存成功/取消清理冲突与挂起关闭态 | 新增 3 条回归（轮询+重载+保留本地、冲突覆盖+重载、悬停条动作/800×600 几何）通过 |
| 文本编辑器词级补全 | `word_completions` / `completion_prefix_at` 纯函数（Unicode 字母数字/下划线、前缀 ≥2、去重、按长度再字典序、上限 50、大文件 ±10 万字符窗口）；`Ctrl+Space` 或工具栏触发；补全条水平滚动，上/下/Shift+Tab 选择、Enter/Tab 接受、Esc 关闭、输入后刷新；大文件只读禁用；接受/关闭归还编辑器焦点 | 新增 3 条回归（纯函数、接受替换前缀、UI 键盘路径）通过 |

### 2.2 Tauri 基准复核结论

- **本轮补齐**：Markdown 源码查找/替换（Tauri 源码 Monaco 自带查找替换）、外部修改提示与保存冲突三选处理（Tauri `FileModifiedDialog` 语义）、文本编辑器词级补全（Tauri Monaco 基础建议、GPUI/NSH 同口径词级补全）。
- **仍为书面边界（未冒充完成）**：完整 Office 版式还原、完整 TipTap 级 WYSIWYG、编辑器语义补全/LSP/hover/吸顶/参考线、预览内直接高亮查找（Rune `Ctrl+F` 自动切分屏定位源码命中）、PDF 缩略图/CMap·CJK/表单外观流、NVDA/IME 真机、Windows 签名/公证与 macOS/Linux 发布（外部 gate）。

## 3. 阶段二 · UI 优化

- 新控件统一 Linear token 与紧凑尺寸：查找/替换条两行（查询行 + 替换行）、外部修改/冲突条 34px 高圆角提示条、编辑器补全条 32px 高。
- 窄窗 800×600 复核：冲突条说明缩短为 `保存冲突：{标题}`，完整说明经 `help` 悬浮显示，避免三按钮挤占导致文字截断；查找条两行 + 按钮完整显示；补全条候选水平滚动。
- 交互：新控件 hover/press/hover_motion；冲突标签警示图标；关闭查找/补全与接受候选后焦点回到编辑器；`role=alert` / `listbox` / `checked` / `label` 语义补齐；Esc 分层（先关查找/补全，再关浮层）。
- 场景与截图：新增 `markdown-find` / `markdown-external` / `markdown-conflict` / `editor-completion`（共 69 个）；1200×800 与 800×600 截图均非空、人工核对无溢出。

## 4. 阶段三 · 性能优化

- **Markdown 派生指标缓存**：`MarkdownDerived` 以 `(标签 id, TextEdit content_revision, 长度)` 为键缓存大纲与字数统计；大纲栏/状态栏不再每帧全量扫描文档；富文本同步、标签恢复、磁盘重载、清空等替换 `TextEdit` 路径显式失效；新增同修订复用与同长度改写失效回归。
- **轮询节流**：Markdown 外部修改轮询 2s、自动保存轮询 800ms（干净态推进节拍不每帧哈希）；仅在 Markdown 工具页且无浮层时执行外部修改轮询；文本编辑器/外部修改与自动保存互不阻塞。
- **按需计算**：Markdown 查找匹配与高亮仅在查找条开启且查询非空时计算；文档 >1.5MB 不生成高亮 spans 与语法 spans；编辑器词级补全仅按 `Ctrl+Space`/工具栏触发（输入后刷新），大文件仅扫描窗口，补全未开启时零开销。
- **无头指标（debug，1200×800，`--settle`）**：
  - `markdown`：first frame 471.86 ms，290 布局节点 / 429 字形；
  - `markdown-find`：first frame 501.40 ms，308 布局节点 / 420 字形；
  - `editor`：first frame 422.57 ms，307 布局节点 / 189 字形；
  - `editor-completion`：first frame 413.77 ms，319 布局节点 / 198 字形。
- **真窗性能**：D1 以 release 包 3 轮复测并回填。

## 5. 交付（D1）

> 待 D1 回填：全量门禁 ×2、parity、release 构建/打包/verify-portable、真窗性能、最终 `main == origin/main`。

## 6. 已知边界与遗留（如实登记）

- 既有上游/外部边界（不因本轮改变）：完整 Office 版式还原、完整 TipTap WYSIWYG、编辑器语义补全/LSP/hover/吸顶/参考线、预览内直接高亮查找、PDF 缩略图/CMap·CJK/表单外观流、NVDA/IME 真机、Windows 签名/公证与 macOS/Linux 发布。
- 视频转 GIF 依赖 Windows Media Foundation；非 Windows 明确报错。
- 本轮新增的业务边界：Markdown 查找仅覆盖源码（预览内高亮不做，`Ctrl+F` 切分屏后定位源码）；Markdown 外部修改轮询对大文件（>8MB）仅比较 mtime；词级补全非语义补全，不接 LSP。
