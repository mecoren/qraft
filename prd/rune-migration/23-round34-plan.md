# Rune 第三十四轮计划：编辑器文件语义与状态栏对齐

> 2026-12-15 · 基线 `main` @ `0b2d8b8`（`desktop-rune` 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局与工具目录以 Qraft Tauri 为真相源；
> 组件工艺与运行时性能以 Argus 为质量基准。

## 0. 差距判定

第三十三轮关闭了 Windows 安装器，Rune 的发版形态已与 Tauri/GPUI 同级。
本轮转向编辑器**文件语义**与**状态栏**：Tauri 的编辑器用
`qraft-runtime::media::text_encoding` 探测/解码/编码文件，状态栏提供
「编码 / 行尾 / 缩进 / 语言」四组可操作控件；Rune 仍只做 `read_to_string`
/ `std::fs::write`，状态栏只有只读统计，且 `spaces: 2` 是硬编码。

具体缺口（以 Tauri 为真相源）：

| 能力                          | Tauri                                       | Rune（本轮前）                          |
| ----------------------------- | ------------------------------------------- | --------------------------------------- |
| 打开 GB18030/UTF-16/Big5 文件 | `fs_read_text_file_encoded` 探测 + 解码     | `read_to_string` 失败即不打开           |
| 按编码保存                    | `fs_write_file_encoded`                     | 只写 UTF-8                              |
| UTF-8 BOM                     | 识别并保留                                  | 当正文首字符处理                        |
| 行尾                          | 状态栏 LF/CRLF，保存按所选写回              | 原样保存；CRLF 的 `\r` 进入正文         |
| 缩进                          | 状态栏选择空格/Tab 与宽度、检测、转换、裁剪 | 固定 4 空格；状态栏显示假的 `spaces: 2` |
| 语言模式                      | 状态栏语言选择器                            | 只按扩展名推断                          |
| 自动换行                      | 设置项默认开                                | 关闭且无设置项                          |

## 1. 阶段拆解与验收

| 阶段 | 交付物                                                                                                             | 验收条件                                                                                                              | 预估 |
| ---- | ------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------- | ---- |
| S0   | 本计划 + 基线读数 + 快照指纹                                                                                       | `fetch-rune-snapshot.sh --check` 0；`check.sh` 408 passed；计划提交                                                   | 15m  |
| S1   | `tools/editor.rs` 文件模型：`EditorTab.encoding/eol/indent/language`，`LoadedText` 读写助手，CRLF 归一化，草稿字段 | GB18030 / UTF-16LE / UTF-8 BOM 往返；CRLF→LF→CRLF；旧 drafts.json 兼容；`cargo test` 绿                               | 70m  |
| S2   | 编辑器状态栏四组菜单（编码 / 行尾 / 缩进 / 语言）与动作                                                            | 选编码「重新打开/保存」生效；行尾切换标记脏并写回；缩进影响 CodeEditor 与 Tab/Enter；语言覆盖高亮与注释；单元测试覆盖 | 80m  |
| S3   | 自动换行设置项（`editor_word_wrap`，默认开）                                                                       | 设置开关热更新；CodeEditor 水平滚动与换行互斥；测试覆盖                                                               | 25m  |
| S4   | 文档、对齐校验锚点、验收记录、阶段提交                                                                             | `check.sh` ×2、parity `--release` ×2、README/PORTABLE 更新；每阶段提交进 `main`                                       | 40m  |

## 2. 设计约束

- 正文内部统一存 **LF**：打开时把 CRLF 归一化为 LF，保存时按标签 `eol` 写回；
  `saved` 基准同样归一化，脏标记不受行尾影响。
- 编码标识复用 `qraft_runtime::media::text_encoding`（与 Tauri 同一实现、同一
  9 项 `ENCODING_IDS`）；不在 Rune 壳内另写编解码。
- 打开/保存失败保持现有 Toast 语义；「通过编码重新打开」遇到脏标签先拒绝并提示，
  不静默丢弃未保存修改。
- 每标签编码/行尾/缩进/语言随 `drafts.json` 持久化；旧文件缺字段按
  `utf-8` / `lf` / 跟随设置 / 按扩展名回退。`drafts.json` 只增字段，不改既有字段名。
- 状态栏控件统一用 `Menu` 触发（20px 文本徽标），不把 28px 的 `Select` 塞进 22px 状态栏。
- 缩进默认值对齐 Tauri `DEFAULT_EDITOR_DISPLAY`：空格、`tabSize = 2`；
  设置页可改新建标签默认值，标签内菜单只覆盖当前标签。

## 3. 非目标

- Minimap / 吸顶滚动 / 缩进参考线 / 括号着色：rune-kit `CodeEditor` 未提供对应
  绘制钩子（滚动偏移无回调），需上游能力或独立自绘立项；本轮只做自动换行。
- 大文件只读查看（Tauri >20MB 分支）、Office 版式还原、LSP、macOS/Linux 发布、
  Authenticode 签名与 NVDA 真机验收维持既有决策。

## 4. 验证命令

```bash
cd apps/desktop-rune
bash scripts/check.sh
cargo test editor
cd ../..
node scripts/check-rune-parity.mjs --release
```

无头渲染：

```bash
cd apps/desktop-rune
cargo run -- --scene editor
cargo run -- --scene editor-tabs
```
