# Rune 第三十四轮验收：编辑器文件语义与状态栏

> 2026-12-15 · 基线 `main` @ `0b2d8b8`（`desktop-rune` 0.3.8）· 计划
> `23-round34-plan.md` · 真相源：Qraft Tauri 编辑器与
> `qraft-runtime::media::text_encoding`。

## 1. 结论

本轮关闭了编辑器与 Tauri 之间最后一组**文件语义**差距：

- 打开文件不再假定 UTF-8：按 BOM → 严格 UTF-8 → GB18030 / Big5 / Shift-JIS /
  EUC-KR → Windows-1252 探测并解码，正文统一归一化为 LF。
- 保存按标签当前编码与行尾写回（UTF-8/BOM、UTF-16 LE/BE 等 9 种），
  `utf-16` 自动补 BOM；`saved_encoding` / `saved_eol` 参与脏标记，
  仅切换编码或行尾也会提示保存。
- 编辑器状态栏新增四组菜单（文件编码 / 行尾 / 缩进 / 语言模式），
  编码菜单支持「通过编码重新打开」「通过编码保存」；缩进菜单支持
  空格/Tab、宽度、从内容检测、转换为空格/Tab、裁剪行尾空白。
- 设置页新增自动换行、空格缩进、缩进宽度，与 Tauri
  `DEFAULT_EDITOR_DISPLAY`（wordWrap / insertSpaces / tabSize）同默认值。
- 草稿、已关闭标签与跨启动恢复携带编码 / 行尾 / 缩进 / 语言；旧
  `drafts.json` 缺字段时按默认值回退，不改既有字段名。

## 2. 文件语义（S1）

新增 `Eol`、`IndentSettings`、`LoadedText` 与
`read_text_file` / `read_text_file_with_encoding` / `write_text_file`：

| 能力                  | 实现                                                   | 测试                                                     |
| --------------------- | ------------------------------------------------------ | -------------------------------------------------------- |
| CRLF / 孤立 CR 归一化 | `normalize_newlines`，编辑态只存 LF                    | `newline_normalization_keeps_lf_and_folds_crlf`          |
| GB18030 探测 + 解码   | `detect_encoding` / `decode_text`                      | `read_text_file_detects_gb18030_and_crlf`                |
| UTF-16 BOM 剥离       | `encode_text("utf-16le")` → BOM 识别 → 解码            | `read_text_file_detects_utf16_bom_and_strips_bom`        |
| UTF-8 BOM / CRLF 往返 | `write_text_file` → `read_text_file`                   | `write_text_file_round_trips_encoding_and_eol`           |
| 按编码保存            | `save_with_encoding`                                   | `save_with_encoding_writes_selected_codec`               |
| 按编码重开            | `reopen_with_encoding`，脏标签拒绝                     | `reopen_with_encoding_reads_file_and_rejects_dirty_tabs` |
| 编码 / 行尾进入脏标记 | `EditorTab::dirty` 比较 `saved_encoding` / `saved_eol` | `dirty_tracks_encoding_and_eol_changes`                  |
| 旧草稿兼容            | 新字段全部 `Option` + `serde(default)`                 | `old_drafts_without_encoding_fields_parse_with_defaults` |

读写调用点全部收口：打开对话框/拖放/文件夹树、外部修改轮询与重新加载、
保存 / 全部保存 / 保存并关闭 / 另存为、保存前 mtime 冲突比对、草稿恢复。
冲突比对固定使用 `saved_encoding`，避免用户只切换编码时把未改动的磁盘
内容误判为外部修改。草稿恢复按磁盘**实际探测**编码解码（不强制草稿里的
待保存编码）：只切编码、正文未改时草稿正文为空，强制按新编码读会把
正确正文替换成乱码；现在 `saved_encoding` 取磁盘编码、待保存编码的差异
由脏标记表达。

## 3. 状态栏（S2）

状态栏从只读统计改为「左侧四组菜单 + 右侧字符/行列」：

| 菜单     | 条目                                                                  | 已验证动作                                                    |
| -------- | --------------------------------------------------------------------- | ------------------------------------------------------------- |
| 文件编码 | 9 种编码；有路径时额外提供「通过编码重新打开 / 通过编码保存」二级菜单 | 点选 GB18030 后徽标变为 `GB18030 (GBK)`；保存后磁盘字节为 GBK |
| 行尾     | LF / CRLF（当前项打勾）                                               | 切到 CRLF 后徽标变 `CRLF`，脏标记保留，保存按 CRLF 写回       |
| 缩进     | 空格/Tab、宽度 1/2/4/8、从内容检测、转换为空格/Tab、裁剪行尾空白      | 空格/Tab 与宽度即时影响 `CodeEditor` 的 Tab/Enter 行为        |
| 语言模式 | 跟随扩展名 + 常用 / 编程语言 / 配置与脚本三组二级菜单                 | 选 Python 后徽标变 `Python`，高亮与 `Ctrl+/` 注释符改用该语言 |

语言列表按组收敛：40 项平铺会超出 800px 窗口高度（实测菜单项排到
y=1108），改为二级菜单后根菜单 121px、编程语言子菜单 564px，均在视口内。

## 4. 自动换行与设置（S3）

- `editor_word_wrap`（默认开）接到 `CodeEditor::wrap`；实测输入 400 字符
  单行后逻辑行仍为 5、列 401，画面折成 5 个视觉行，无水平溢出。
- `editor_insert_spaces`（默认开）与 `editor_tab_size = 2` 作为新标签默认值，
  接到 `CodeEditor::use_tabs` / `tab_width`；标签内菜单覆盖不写回设置。
- 设置 → 工具 → 文本编辑器新增三行：自动换行、空格缩进、缩进宽度（1/2/4/8）。
  行位于「所有工具」列表与跨壳导入之后，超出一屏时随设置内容滚动。

## 5. 门禁

| 门禁                             | 结果                                                                                              |
| -------------------------------- | ------------------------------------------------------------------------------------------------- |
| 快照指纹                         | commit `82bf8554…`、lock `68077cb1…` 一致；工作区干净                                             |
| `bash scripts/check.sh` ×2       | `fmt` 0 / `clippy -D warnings` 0 / **419 passed / 2 ignored** ×2                                  |
| `check-rune-parity --release` ×2 | tools 46/46 · versions 0.3.8 · shortcuts 42/42 · todo 0 · **release 22/22**                       |
| `release.mjs --check`            | 退出 0（发版静态接线通过）                                                                        |
| 无头渲染                         | `editor`、`settings-tools` 场景通过；状态栏四菜单、编码菜单、行尾/缩进/语言菜单实点截图核对       |
| 对齐锚点                         | `check-rune-parity` 新增「README 编辑器文件语义锚点」（文件编码 / LF/CRLF / 语言模式 / 自动换行） |

新增测试 11 项（408 → 419），覆盖编码探测/往返、CRLF、草稿兼容、
缩进检测与转换、脏标记、语言覆盖、编码重开与保存、选项唯一性。

### 5.1 发版制品

| 项            | 结果                                                                                                                                                     |
| ------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| release 构建  | 快照恢复后全量 `cargo build --release --locked` 23m23s；补丁后增量重建 8m56s；exe 79,330,816 B / 0.3.8                                                   |
| release 冒烟  | `--snap editor` 退出 0，首帧 83.94ms、268 instances；安装目录内 exe 首帧 35.54ms                                                                         |
| 便携包        | 30.1 MB，SHA-256 `d2564854…18b5cd`；`verify-portable --require-clean` 4/4 条目 + SBOM 734 组件一致                                                       |
| 安装器        | 22.0 MB（预算 24MB 内），SHA-256 `2B41AEBC…65CD55`                                                                                                       |
| 安装/卸载冒烟 | 静默 `/S /D=临时目录`：ProgID/`OpenWithProgids`/开始菜单/卸载项建立；`uninstall.exe /S` 后目录与 ProgID 清除，既有 `C:\Develop\IDE\Qraft` 安装项未被误删 |

## 6. 性能与布局读数

- `editor` 场景（debug、1200×800、scale 2）：layout nodes 180–436，
  glyphs 180–501；长行换行后 glyphs 501，无额外面板/图层。
- 状态栏菜单为浮层：编码菜单 220×317、缩进菜单 220×246、
  语言根菜单 200×121、编程语言子菜单 160×564，均落在 800px 视口内。
- 自动换行只在打开时改变 `CodeEditor` 排版参数，未新增每帧扫描；
  编码/行尾/缩进菜单的状态均为应用级字段，渲染成本与既有设置页一致。

## 7. 仍保留的边界

- Minimap、吸顶滚动、缩进参考线、括号着色：rune-kit `CodeEditor` 无对应
  绘制钩子（滚动偏移无回调），维持「上游能力或独立立项」决议。
- 大文件只读查看（Tauri >20MB 分支）、Office 版式还原、LSP、
  macOS/Linux 发布、Authenticode 签名与 NVDA 真机验收沿用既有边界。
- 单个标签的编码/行尾/缩进/语言随 `drafts.json` 恢复；干净标签重启后
  编码/行尾按磁盘重新探测，缩进回到设置默认值（与 Tauri 会话语义一致）。

## 8. 提交

- `6e0522e` docs(rune): 第三十四轮编辑器文件语义与状态栏计划
- `62dbebd` feat(rune): 编辑器编码/行尾/缩进/语言状态栏与自动换行
- `b988c52` test(rune): 覆盖按编码重新打开与脏标签拒绝
- `42269d1` docs(rune): 第三十四轮验收与对标报告
- `ad338c2` docs(rune): 校正第三十四轮提交哈希
- `2e44ee3` fix(rune): 草稿恢复按磁盘实际编码解码
