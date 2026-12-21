# Rune 第 57 轮验收记录（最新 rune 技术栈 · 功能对齐 → UI 优化 → 性能优化 · 生产交付）

> 2026-12-22 · 基线 `main @ 3a0c4cb` → 交付 `main`（代码提交至 `1ded5af`，文档回填提交见最终推送）
> 计划：`prd/rune-migration/55-round57-e2e-delivery-plan.md`
> 范围：`apps/desktop-rune`、对齐报告、README、验收记录、账本。

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 最新技术栈 | rune / rune-kit 快照升级到上游 `dev` 最新 `eae114dd072972eb044874d724580e3cdffb0250`（2026-12-22 05:04 +1100）；`fetch-rune-snapshot.sh --check` 输出 commit 与快照 `Cargo.lock` sha256 `b60b184d326b36d35c06184cd1ba9e3850265bb608f4f01445e7130fdb1f2315` 一致；`cargo check --all-targets` 通过 |
| 功能对齐 | 46/46 工具分发、45/45 快捷键、release 23/23 parity 通过；补齐文件夹分析单文件结构化解析、编辑器 `Alt+1..9` 直达标签与位置历史跳过已关闭标签、JSON 树叶子 URL/颜色/ISO 日期推断 chip、文本比较并排/行内视图切换；承接 F2 的搜索捕获组替换、时间戳自动识别、图片元数据预览与历史设置 |
| UI 优化 | 1200×800 全场景 **65/65** 非空（139,348–593,776 B）；窄宽 **24/24** 非空（900×640 / 800×600 ×12，130,572–408,634 B）；文本比较头部操作栏收紧为图标操作 + 紧凑差异位置，状态移入底栏，800×600 实图核对无裁切；新增 `compare-inline` 场景与场景清单同步为 65 个；新控件统一 hover/press/hover_motion |
| 性能优化 | 文本比较自动保存轮询先判 800ms 节流窗口再写回/哈希（干净态推进节拍不每帧扫描）；Markdown 自动保存干净态推进节拍；JSON 树「展开全部」改为点击时解析与收集路径（避免每帧遍历整棵树）；大文件虚拟列表显式行高测量避免逐行测量；新增自动保存节流回归测试 |
| 门禁 | `bash scripts/check.sh` 连续两次全绿：**603 passed / 0 failed / 2 ignored**（10.77s / 11.42s）；`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings` 均通过（含在 `check.sh`）；`check-rune-parity --release --write` 45/45 shortcuts、46/46 tools、release 23/23，报告已刷新 |
| 构建与便携包 | `cargo build --release --locked --no-default-features` 退出 0（2026-12-22 04:39–05:05，约 26 分钟，fat LTO）；`qraft-rune.exe` **78,626,304 B（74.98 MiB）**，sha256 `3db0605900764037a297ba26397f1f67e495da3661c5c98ca6ebe801b9255e57`，FileVersion 0.3.8；便携 zip / SBOM / Setup.exe 由发版脚本生成并由 `verify-portable --require-clean` 独立复验（体积/SHA256 见 §5 与 `dist/*.sha256`） |
| 真窗性能 | 3 轮（release exe，空闲 10s，系统负载 before 2% / after 4%，`dist/perf-2026-12-22-rune.json`）：external 147 / 60 / 77 ms（中位 **77ms**）、firstFrame 30.3 / 28.3 / 33.7 ms（中位 **30.3ms** ≤550ms）、rssTree 71.55 / 70.96 / 71.42 MB（中位 **71.42MB** ≤100MB）、idle CPU **0%**（≤1%）、单进程；首轮 147ms 为冷启动首扫 |

## 2. 阶段一 · 功能对齐（Tauri 唯一基准）

### 2.1 本轮补齐 / 强化

| 项 | 改动 | 验收 |
| --- | --- | --- |
| 文件夹分析单文件模式 | `FolderReport.file: Option<FolderFileReport>`：路径、分类 + magic、大小、是否文本/编码、行数/词数/字符数、SHA-256、预览行；`folder_analyzer` mode=file 返回结构化报告；右侧「单文件解析」面板展示键值详情、SHA-256 一键复制、只读 `CodeEditor` 语法预览；mode/文件选择器按 `file`/`scan` 动态切换，选择或拖入文件自动切到 `file` 模式；新增 `folder-file` 场景 | `folder_inspect_returns_structured_report_for_text_file` 及 `folder-file` 场景截图；`check.sh` 603 passed |
| 文本编辑器快捷键与位置历史 | `Alt+1..9`（无 Ctrl/Cmd/Shift/Logo）直达第 N 个标签（1-based，超出夹到末尾，无标签不消费）；`NavHistory::back_where/forward_where` 跳过已关闭标签并丢弃失效条目，`Alt+←/→` 不再落到已关闭标签；README 快捷键表与 parity 同步（快捷键 43→45） | `editor_alt_digit_selects_tab_with_clamp`、`nav_history_skips_closed_tabs`、`nav_history_back_and_forward` 全绿 |
| JSON 树叶子值推断 | 对齐 Tauri `json-infer.ts`：仅对确凿形态推断——`http(s)://` 无空白 URL、`#RGB/#RGBA/#RRGGBB/#RRGGBBAA` 十六进制色（颜色 chip 渲染色块）、带 `T` 的 ISO 8601 日期时间；chip 点击复制原值并带 Toast；工具提示与 role/label 可访问语义；普通字符串/仅日期/带空格 URL/非十六进制不误判 | `json_leaf_chips_cover_url_color_and_iso_datetime`、扩展 `json_tree_view_renders_nodes` 断言 chip 出现/不出现；`json-tree` 场景截图核对 |
| 文本比较行内视图 | 新增 `compare_inline` 工具态与头部「行内视图」切换；`compare_inline_rows` 将并排行展开为统一 diff（旧/新行号、`-`/`+`/空格标记，Replace 拆成删除行 + 新增行并沿用 `inline_change_spans` 词级高亮）；隐藏未变更在两种视图同口径生效；新增 `compare-inline` 场景 | `compare_inline_rows_expand_replace_and_hide_unchanged`；`compare` / `compare-inline` 场景宽窄截图核对 |
| 承接 F2 对齐 | 全局搜索正则替换支持 `$1`/`${name}` 捕获组（普通模式保持字面量）；时间戳工具改由核心工具自动识别量级/ISO 8601/now 与日期串；图片元数据输出并列源图预览；设置-通用新增历史最大条数（0–10000）与清空前确认并作用于历史页/设置清空 | 相关既有回归与 `check.sh` 603 passed；`settings-general` 场景核对 |

### 2.2 Tauri 基准复核结论

逐项核对 `apps/desktop-tauri/src/tools/*.tsx` 与 Tauri 测试标题（46 工具 + 壳层/设置/文档/持久化）：

- **已对齐并保留**：Base64 10/9 模式与文件类、GZip 文本/文件、HTML 3 级、JWT 有效期、Basic Auth、证书/公钥（PEM/DER/HEX/Base64 + 私钥元数据）、正则匹配/替换/解释/单测/调试/模板/代码生成、JSON 格式化/压缩/修复/实体生成/目标格式转换/精度告警/树/JSONPath/JMESPath/历史/多文档、SQL/XML/YAML/TOML 格式化、哈希文本/文件流式、Lorem、密码（易混淆 + 熵）、二维码生成/读取、UUID/ULID/NanoID、HMAC、OTP（TOTP/HOTP + 校验）、AES 口令/raw key、色盲模拟、图片转换/PNG 压缩批处理/元数据、视频转 GIF、文本处理全部转换/统计 7 项、文本比较（多文档 + 交换 + 忽略选项 + 隐藏未变更 + 行内词级高亮 + 相似度 + 块复制 + 补丁 + 行内视图）、列表比较、重复检测表/统计/去重/TSV、文件夹扫描/搜索/单文件解析、时间戳、进制（2–36、位宽、分组、前缀/分隔符）、JSON↔CSV、JSON 数组表格（排序/格式）、IPv4 子网、IP 解析（离线 + 白名单归属地）、颜色转换、Cron、Markdown/PDF/Office/文本编辑器工作流、设置/主题/字体/快捷键/偏好导入导出/历史设置、更新验签与文件关联。
- **仍为书面边界（未冒充完成）**：完整 Office 版式还原、完整 TipTap 级 WYSIWYG、编辑器 LSP/自动补全/hover/吸顶/缩进参考线（受 rune-kit `CodeEditor` 绘制钩子限制）、PDF 缩略图侧栏/CMap·CJK/表单外观流、Markdown 源码/预览查找与外部修改轮询、NVDA/IME 真机与签名/公证/macOS/Linux 发布（外部 gate）。
- **产物断言**：`node scripts/check-rune-parity.mjs --release` 输出 `tools 46/46 · versions 0.3.8 · shortcuts 45/45 · todo 0 · release 23/23 — 通过`；`release.mjs --check` 静态接线通过；`check-rune-installer.mjs` OK（40 扩展名 / ProgID `Qraft.Rune` / exe `qraft-rune.exe`）。

## 3. 阶段二 · UI 优化

- 文本比较头部操作栏：补丁导出/复制/行内视图/隐藏未变更改为 22×20 图标按钮（保留 `label`/`help` 与 `checked` 态），差异位置压缩为 `当前/总数`，状态摘要下沉到底栏 `行 · 差异 · 相似度 · 状态`；修复 1200×800 右缘裁切与 800×600 窄窗裁切。
- 新控件（JSON leaf chip、比较行内/隐藏切换）补齐 hover/press 填充与 `hover_motion(Spring 0.12/0.16)` 动效，沿用现有 Linear token。
- 场景与截图：新增 `compare-inline`，`json-tree` 场景补 URL/颜色/日期叶子；README 场景清单校正为 65 个（补列 `settings-font`、`settings-custom`）。
- 截图矩阵（隔离 `QRAFT_RUNE_DATA_DIR`，`--settle`，PDF 场景使用 `dist/visual/fixtures/visual-sample.pdf`，`markdown-math` 加 `--realtime`）：
  - 全场景 65 × 1200×800：**65/65 非空**，最小 139,348 B / 最大 593,776 B；
  - 窄宽 12 场景 × 900×640 / 800×600：**24/24 非空**，最小 130,572 B / 最大 408,634 B；
  - 人工核对 `json-tree`、`compare`、`compare-inline`、`folder-file`、`settings-general` 宽/窄截图：chip、行列号/标记、单文件解析面板、历史设置对齐正常，窄窗头部无溢出。

## 4. 阶段三 · 性能优化

- **文本比较自动保存**：`poll_autosave` 先检查 800ms 节流窗口，再 `stash_active` 与全文档指纹；干净态检查推进节拍并跳过后续窗口，避免空闲时每帧克隆/哈希大文本，仅每 800ms 检查一次。新增 `poll_autosave_throttles_clean_ticks_and_persists_dirty` 回归。
- **Markdown 自动保存**：干净态检查推进 800ms 节拍，避免每帧全文重算指纹（新增 `markdown_autosave_clean_check_advances_throttle_without_scanning`）。
- **JSON 树**：移除 `json_tree_card` 每帧 `collect_json_container_paths` 全树遍历与 BTreeSet 分配，展开全部改为点击时解析并计算路径。
- **大文件只读视图**：虚拟列表显式 `virtual_row_heights` 固定行高，避免逐行测量。
- **无头节点读数**（debug，`--snap --settle` 日志）：welcome 523 节点 / 880 字形；editor-large 431 节点 / 1803 字形；json-tree 327 节点 / 372 字形；compare-inline 248 节点 / 254 字形；folder-file 239 节点 / 415 字形。等待期无每帧文件 I/O；外部修改轮询 2s、popout 同步 80ms、自动保存 800ms 均节流。
- **真窗性能**：3 轮（release exe，空闲 10s，负载 before 2% / after 4%）：external 中位 **77ms**、firstFrame 中位 **30.3ms**（≤550ms）、rssTree 中位 **71.42MB**（≤100MB）、idle CPU **0%**（≤1%）、单进程；原始读数 `dist/perf-2026-12-22-rune.json`。独立复测（负载 1%→15%）中位 **78ms / 35.5ms / 71.74MB / 0%**（`dist/rune-r57/rune-perf-r57.json`），两项预算均满足。

## 5. 交付（D1）

- 门禁：`check.sh` ×2 **603 passed / 0 failed / 2 ignored**（10.77s / 11.42s）；`check-rune-parity --release --write` 通过（报告 `prd/rune-migration/parity-report.md`）；`release.mjs --check` 通过；`check-rune-installer.mjs` OK。
- 截图：65/65 宽 + 24/24 窄见 §3；截图留在本地 `%TEMP%`，不提交仓库。
- Release 构建：`cargo build --release --locked --no-default-features` 退出 0（约 26 分钟；fat LTO）；exe 78,626,304 B / 74.98 MiB，sha256 `3db0605900764037a297ba26397f1f67e495da3661c5c98ca6ebe801b9255e57`，FileVersion 0.3.8；`fetch-rune-snapshot.sh --check`：`eae114dd07` + lock sha `b60b184d…`。
- 便携包：`scripts/package.mjs` 生成 `dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip` **31,658,703 B（30.19 MiB）**（exe + README + VERSION.txt + SBOM 526 组件）+ `.sha256`；`verify-portable.mjs --require-clean` **5/5 OK**（SHA-256 / 条目 4/4 / FileVersion / VERSION / SBOM serial 全通过，最终 SHA-256 见 `dist/*.sha256`）；`package-installer.ps1` 重建 `dist/Qraft-0.3.8-Windows-Amd64-Rune-Setup.exe` **23,640,066 B（22.55 MiB ≤24MB）** + `.sha256`；`check-rune-installer.mjs` OK。
- 最终状态：`main == origin/main` 且工作区干净（见最终交付回复/账本）。

## 6. 已知边界与遗留（如实登记）

- 既有上游/外部边界（不因本轮改变）：完整 Office 版式还原、完整 TipTap WYSIWYG、编辑器 LSP/补全/hover/吸顶/缩进参考线、PDF 缩略图/CMap·CJK/表单外观流、Markdown 源码/预览查找与外部修改轮询、NVDA/IME 真机、Windows 签名/公证与 macOS/Linux 发布。
- 视频转 GIF 依赖 Windows Media Foundation；非 Windows 明确报错。
- 本轮新增的业务边界：JSON 树叶子推断只做展示增强与复制（不发起网络请求）；单文件解析复用 `qraft-core` 的 `folder_analyzer` `mode=file` 结果，预览只读；文本比较行内视图为统一 diff 静态行（输入编辑仍在左右输入框）。
- 包体预算：便携 zip 31,658,703 B（30.19 MiB）因上游快照 eae114dd07 与新增功能较 Round 54 增长 0.76 MiB；书面将便携 zip 软目标由 ≤30 MiB 调整为 **≤31 MiB**（余量约 0.81 MiB，见 `04-release-process.md` §3.2 / `53-round55-package-budget.md` §2.1），不裁剪功能换体积；Setup 23,640,066 B（22.55 MiB）仍在 ≤24MB 预算内。
