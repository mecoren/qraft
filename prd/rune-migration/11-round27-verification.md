# 第二十七轮验收记录：第二十六轮遗留边界清零

> 2026-12-13 · 基线 `main` @ `d56738a`（desktop-rune 0.3.8）
> 口径：布局 / 信息架构 / 工具能力以 Qraft GPUI/Tauri 版为准；工艺 / 动效 / 性能 / 资源占用以 Argus 为基准。

## 1. 本轮关闭的边界（对应 `10-round26-verification.md` §4）

### 1.1 popout 快照 → 实时同步

- 新增同进程同步槽（`SYNC_SLOT` + 单调 `epoch` + `origin` 窗口 id）：两窗口各自在 400ms 节流点
  比较工具状态指纹，本地变化即发布、本地无改动时应用对方较新快照；应用时不切换页面。
- 冲突策略：最后一次编辑胜出；超过 1 MB 的文本跳过轮询，仍走关闭时快照回写。
- 单测：双向发布/拉取、拉取后不回发（防回声）、超大文本跳过。

### 1.2 批量队列持久化 + 左栏列表拖拽

- `prefs.json#batchQueues`（工具 → 路径）在入队/清空时落盘；打开图片工具时恢复仍存在的文件为
  「待处理」，缺失文件自动剔除。
- 左栏「打开的编辑器」列表支持纵向拖拽排序（`claims_drag_axis(false)`，窗口矩形换算列表局部坐标），
  与标签条共用重排逻辑与固定区约束，落点行显示 2px 强调色。
- 单测：prefs 往返、缺失文件剔除、`list_index_in` 命中、headless 纵向拖拽重排。

### 1.3 查找全文匹配底色

- 在语法 spans 后追加 `Span::bg`：全部命中淡底色、当前选中命中强底色（>1.5 MB 或 >5000 匹配降级）。
- 单测：区间/当前色/上限；`selection_range` 方向归一化。

### 1.4 Markdown 内联 HTML

- 新增白名单转换 `logic::html::inline_html_to_markdown`：`b/strong/i/em/del/s/code/a/img/br/h1-6/ul/ol/li/blockquote/pre/hr/p/div`
  转 Markdown 等价语法；`script/style/iframe/object/embed/template` 连内容丢弃；`javascript:/vbscript:/data:/file:` URL 拒绝；
  围栏代码与行内代码原样保留。
- 单测：常见内联标签、块与列表、危险标签/URL、代码块保护、未知标签保留文本。

### 1.5 PDF 表单填写与标注写入

- 表单：`extract_form_fields` 读取 AcroForm 文本/复选/单选/选择域；保存写 `/V`（复选/单选同时写
  widget `/AS`）并置 `NeedAppearances`。左栏新增「页面 / 表单 / 标注」页签；表单页支持文本输入、
  复选开关、候选项点击。
- 标注：`text / note / highlight / strike` 直接写入页面内容流（坐标按 MediaBox 归一化比例换算，
  y 轴翻转，Helvetica 文本转义、非 ASCII 转 `?`）；预览区拖拽放置并实时叠加显示，标注页签可编辑
  文字与删除。
- 单测：表单夹具写入往返、内容流追加与字体资源、文本转义；页面尺寸/坐标换算由夹具断言覆盖。

### 1.6 Office 写回 + docx 实体解析修复

- `workbook_to_xlsx`：最小工作簿（inlineStr，不建共享字符串），工作表名/单元格内容保留；
  `word_to_docx`：标题（Heading1-3 样式）、段落、列表（numbering.xml 项目符号）、表格。
- Office 工具栏：「导出」按类型写 xlsx/docx，工作表另提供 CSV。
- 修复共享 docx/pptx 解析器不处理 `quick-xml` `GeneralRef` 事件导致 `&amp;/&lt;` 等实体丢失的缺陷
  （影响两个壳的阅读器）。
- 单测：xlsx 经 calamine 回读逐格一致、docx 经解析器回读标题/段落/列表/表格一致、列字母 A/Z/AA/AB。

### 1.7 CI 编译门禁

- 新增 `.github/workflows/rune-compile.yml`：在预置 rune-dev 快照的自托管 runner（标签 `rune-dev`）
  上执行 `scripts/check.sh` 与 46 工具无头冒烟 ×2；托管 runner 仍跑 `rune-static` 静态对齐。
- parity 静态项扩到 14 项（新增编译作业结构校验）。
- 边界说明：rune 框架未发布 crates.io，仓库内 vendoring 需 ~185 MB，故编译作业只能落在具备快照的
  runner；托管 runner 的完整编译在框架发布后才能启用。

## 2. 质量门禁

```text
cargo fmt --check                       通过
cargo clippy --all-targets -D warnings  通过
cargo test                              301 passed / 0 failed / 1 ignored
node scripts/check-rune-parity.mjs --release
  tools 46/46 · versions 0.3.8 · shortcuts 40/40 · todo 0 · release 14/14 — 通过
```

新增回归：同步 3、批量持久化 2、列表拖拽 2、查找底色 2、HTML 转换 5、PDF 表单/标注 3、预览映射 3、Office 导出 3。

共享 docx/pptx 解析器改动在 apps/desktop-gpui 跑 `cargo check --locked`（GPUI 为 binary-only，
无 lib target）；仅新增 `GeneralRef` 事件分支，与同文件 `json_ops` 既有写法一致。

## 3. 冒烟与制品

| 项                       | 结果                                                                                       |
| ------------------------ | ------------------------------------------------------------------------------------------ |
| 46 工具 headless 冒烟 ×2 | **FAIL 0 ×2**（`1 passed / 301 filtered`）                                                 |
| release 构建             | 退出码 0；增量 9m47s（全量 14m02s），`qraft-rune.exe` 74,764,288 B（71.3 MiB），`FileVersion 0.3.8` |
| 便携包 + SHA256 + SBOM   | zip 28.4 MB；SHA256 `9d12194697d110355d07d936f6cbe4d47cfe68cd73636e6ee9014294b769b943`；SBOM 741 组件 |
| 热启动 / RSS / 空闲 CPU  | 79 / 63 ms（首轮 224 ms 为 Defender 首扫）；84.9–85.0 MB；0–0.16%（`gpui-argus-perf.ps1` 三轮，10s） |
| 应用内启动阶段           | `enter run` 0.5–0.6 ms、`app created` 1.1–1.5 ms、view theme 0.08–0.09 / titlebar 0.08 / sidebar 0.40–0.51 / page 0.91–1.12 ms |
| 场景截图                 | `r27-pdf-form`（表单页签）/ `r27-pdf-mark`（标注叠加）/ `r27-markdown-html`（HTML 转换）/ `r27-editor-find`（匹配底色），仅本地 |

## 4. 仍保留的边界

- popout 实时同步是 last-writer-wins；两窗口同时输入同一字段时后一次编辑覆盖前一次（框架无共享实体）。
- PDF 表单不新增/删除字段，外观流由阅读器按 `NeedAppearances` 重建；标注写盘后为页面内容。
- Office 导出保留内容模型（标题/段落/列表/表格/单元格），不还原原版式与样式细节。
- GitHub 托管 runner 仍无法编译 rune 壳（path 依赖仓库外快照）；编译由自托管 `rune-dev` runner 执行。
