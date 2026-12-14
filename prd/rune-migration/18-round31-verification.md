# Rune 第三十一轮验收记录：Cron 描述、IP 归属、PDF 提取/合并

> 2026-12-14 · 基线 `main` @ `136355f`（`desktop-rune` 0.3.8）
> 口径沿用 `00-implementation-plan.md`：Tauri 版为功能真相源；Rune 不引入
> WebView/JS，网络访问只走已登记白名单。

## 1. 本轮交付

### 1.1 Cron 自然语言描述

- 新增 `logic/cron_describe.rs`（纯函数、zh-CN/en-US 双语）：
  - 覆盖 8 个常用预设与常见「每 N 分/时、指定时刻、工作日、每周、每月、每年」形态；
  - 不支持的复杂组合回退「自定义 Cron 表达式：原文」，不输出近似误导描述；
  - 6 段表达式仅「每 N 秒 + 其余 *」单独描述，其余走分钟级通用路径。
- `tools/run.rs` 的 `cron_parser` 输出首行后新增「自然语言描述 / Description」行。
- 用例：`cron_describes_common_expressions_in_both_languages` 等 3 条纯函数用例 +
  执行层双语断言。

### 1.2 IP 归属地在线查询

- `Cargo.toml` 新增 `qraft-runtime` 依赖，复用两壳共用的
  `net::ip_lookup`（仅 ip-api.com 白名单，无遥测、无自动请求）。
- `tools/media.rs` 的 `ip_parser` 新增显式 `geo` 开关：离线 CIDR/分类结果不变，
  勾选后在结果尾部追加国家/地区、区域、城市、运营商、ASN、网络类型、时区、邮编、
  经纬度；网络失败只追加「查询失败」行，保留离线结果。
- `tools/fields.rs` 为 `ip_parser` 增加「查询归属地 / Look up geolocation」开关
  （默认关闭）。
- 联网用例 `ip_parser_online_geolocation_returns_country` 默认 `#[ignore]`，本轮
  手动执行一次通过（8.8.8.8 → United States）。

### 1.3 PDF 提取当前页 / 合并多份 PDF

- `logic/pdf_edit.rs` 新增纯函数：
  - `extract_pages(bytes, &[page])`：提取 1-based 页为新 PDF，重建 Pages/Catalog，
    跳过原 `/Parent`，不保留书签/表单/全局命名树；
  - `merge_documents(&[bytes])`：按输入顺序合并多份 PDF，空列表报错。
- `ui/documents.rs` PDF 工具条新增「提取本页 / Extract page」与
  「合并 PDF / Merge PDFs」：
  - 提取：读当前文件 → `extract_pages` → 另存为 `<stem>-p<page>.pdf`；
  - 合并：`open_files` 多选 → 逐份读取 → `merge_documents` → 另存为 `merged.pdf`。
- 用例：`merge_and_split_preserve_page_counts` 覆盖合并/拆分/越界/空输入。

## 2. 快照与复现

本机原 `rune-dev` 快照与源码 API 不一致（缺 `on_input_press`/`thumb_press`，无法编译）。
本轮验证改用仓库同级 `.refs/rune`（git `82bf8554`），并在 `Cargo.toml` 中显式指向；
`release-meta.mjs` 已改为从 `Cargo.toml` 解析快照目录，不再硬编码 `rune-dev`。
当前快照 `Cargo.lock` SHA-256：`68077cb112b8f5ba747f7c31713e3cb35745e0de51405ff155ee19130772fa05`。

侧栏 `nav_row`/`rail_icon` 的 `key: impl Into<String>` 先收敛为 `String` 再交给
`.key()`；该写法对旧/新快照都成立，不改变行为。

### 1.4 正则工作台：解释树 / 单测 / 快速参考

- 复用 GPUI/Tauri 同源的 `logic/regex_lab.rs`（`#[path]`，不复制规则）：
  `regex_live_inner` 提供逐 token 解释树，`regex_tests_inner` 提供用例断言。
- 运行模式从 2 档扩为 5 档：匹配 / 替换 / 解释 / 单测 / 快速参考
  （配置栏 `Select`；替换模式才显示替换输入，参考模式隐藏表达式输入）。
- 单测模式输入每行一个用例：`text`（应匹配）、`!text`（不应匹配）、
  `text => expected`（整体匹配严格相等）；输出 PASS/FAIL 与失败原因。
- 快速参考为静态 Rust 语法表（`logic/regex_reference.rs`，25 条），按输入
  子串过滤 token/说明；不列 lookaround/反向引用等 Rust 引擎不支持的能力。
- 用例：`regex_explain_tests_and_reference_modes` + `regex_reference` 过滤用例 +
  `regex_lab` 自带 12 条。

### 1.5 跨壳偏好导入（只读）

- 设置 → 工具 → 跨壳导入：二次点击确认后读取
  `%APPDATA%\cn.wait.qraft\prefs.json` 与 `config.json`（含 `tool_prefs.shell_ui`），
  合并收藏、最近使用与主题；未知 toolId 丢弃，重复项去重，最近使用截断到 12。
- 只读旧目录、不写回；不导入窗口/编辑器会话。用例
  `import_merges_known_tool_ids_and_keeps_first_palette`。

### 1.6 Office Word 段落写回

- 复用 GPUI 共享 `logic/office_edit.rs`：从 `word/document.xml` 提取真实段落，
  写回时保留 `<w:pPr>` 与首个 `<w:rPr>`，其余 run 收敛为单 run。
- Office 工具条新增「编辑文本 / 退出编辑 / 保存 DOCX」；编辑区每行一个段落，
  保存为 `<原文件名>-edited.docx`，不覆盖原文件。
- 只改段落文本，不还原版式；xlsx 仍只读。用例
  `extracts_and_rewrites_paragraph_text` 覆盖提取/写回/pPr/rPr 保留。

## 3. 质量门禁

```text
cargo test（apps/desktop-rune）           403 passed / 0 failed / 2 ignored
cargo clippy --all-targets -- -D warnings exit 0
node scripts/check-rune-parity.mjs --release
  tools 46/46 · versions 0.3.8 · shortcuts 40/40 · todo 0 · release 20/20
```

两个 ignored：GitHub `latest.json` 联网用例 + 本轮新增 ip-api.com 联网用例
（后者手动执行已通过）。

## 4. 仍保留的边界

- 正则解释树/单测/参考目前以「模式 + 文本结果」呈现，不是 Tauri 的三栏页签；
  单测用例格式为行文本，不是可视化用例编辑器。
- Office 仍不还原版式；xlsx 只读，Word 仅段落文本写回（未变更段落也会收敛为单 run）。
- IP 归属查询需用户显式勾选；离线解析不受影响。
- PDF 提取/合并不保留表单、批注、书签等全局结构；加密 PDF 直接报错。
- macOS/Linux 发布验证、安装器/签名、屏幕阅读器验收仍按既有边界保留。
