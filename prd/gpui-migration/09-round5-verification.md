# 第五轮平价验收记录（2026-12-07）

> 计划：`08-round5-completion-plan.md`。基线：`main` @ `e4960b5`（计划入库）。
> 本轮提交：`85c8dcb`（文本比较 / 文件夹分析 / 壳层交互）、`2a7e5f9`（JSON 格式化器）。
> 口径不变：布局与功能以 Qraft Tauri 为准，组件工艺 / 动效 / 性能范式参照 Argus；
> 43 个工具 + 4 页面 + 浮层（PDF / Office / Markdown 按 CAP-02/03/04 保持砍掉）。

## 1. 本轮落地

### 文本比较（`ui/tools/text_compare.rs`、`diff.rs`）

- 多文档 Tab：新建 / 切换 / 关闭确认 / 中键关闭 / 右键重命名 / 固定 / 固定置顶排序；
  标题由原始侧首行派生（>3 字符、32 字符截断），文件装入后改用文件名。
- 持久化：`tool_prefs.text_compare_docs_v1` + `tool_prefs.text_compare_options_v1`
  与 Tauri 共槽；hydrate 前不写盘，单侧落盘截断 20 万字符，300ms 防抖。
- 对齐差异列表：行号、红绿底、只看差异（前后 3 行上下文 + 文件头尾）、
  `+/-/=` 统计与相似度、>2MB 降级横幅。
- F7 / Shift+F7 与工具栏上一处 / 下一处：按差异块环形跳转、滚动并高亮当前块。
- WinMerge 式块拷贝（左→右 / 右→左），纯增 / 纯删插入锚点与 Tauri 同语义，含 CRLF 保持。
- `.patch` 落盘（rfd 另存为），文件名 `original-vs-modified.patch`；取消不做事。
- 两侧独立打开文件 / 拖放；交换内容与文件名；选项即时重算。

### 文件夹分析（`ui/tools/folder_analyzer.rs`、`service/tools.rs`）

- 新增 `ToolService::execute_stream` + `StreamSession`（事件流 + 取消令牌，不泄漏 Tokio）。
- 三模式 Tab：scan / search / file；目标选择后自动运行；拖放按目录 / 文件分流。
- 搜索选项：模式、Aa、正则、隐藏文件；空 pattern 禁用运行。
- 运行态：进度行（`Progress` + 已处理文件 / 目录）、禁用运行、取消按钮；
  取消后展示 `cancelled` 部分报告；视图 Drop 时取消会话。
- 扫描结果：四张摘要卡 + 四类明细 Tab（扩展名 / 分类 / 文本行数字数 / 最大文件表），
  truncated / cancelled 徽标、路径悬浮全名、`(no extension)` 兜底。
- 搜索结果：摘要（模式 / 命中数 / 文件数 / 截断）+ 按文件分组的 `L:C preview` 只读文档。
- 文件检查：路径 / 类型（分类 + magic）/ 大小（human + bytes）/ 编码 / 行词字符数 /
  SHA-256 复制 + 预览；错误展示 `CODE: message`。

### JSON 格式化器（`ui/tools/json_formatter.rs`、`json_ops.rs`）

- 工具本地历史（`tool_prefs.json_formatter_history_v1`）：格式化后自动记录、
  相同内容去重、8s 内合并、关闭非空 Tab 时快照、50 条上限（淘汰最旧未固定）、
  256K 上限；面板支持保存当前 / 恢复 / 固定 / 删除 / 清空（确认）。
- 空文档剪贴板填充条：一次性读取、只接受 JSON object/array、Fill / Dismiss
  （会话级黑名单），不逐帧轮询。
- 大数字精度警示：字符串感知扫描（整数 >2^53-1、>17 位有效小数、|指数|>308），
  可关闭，显示数量与首个样本。
- `JSONPath` / `JMESPath` 双引擎（新增 `jmespath = "0.5"` 依赖），查询左输入文档；
  Ctrl+Enter 运行；结果为单个 pretty JSON 文档，可复制 / 发送到。
- 正确性：350ms 自动格式化、Minify 改一次性、缩进 Select 接入
  `tool_prefs.json_formatter`、输出高亮随结果类型切换、加载 / 空输入禁用动作、
  发送到菜单、`set_handoff_text` 接收、历史时间字段写 Tauri 可读的 `timestamp`。

### 壳层与交互

- 「发送到」菜单：文本编辑器 / JSON / Base64 / Hash / 文本处理器 / 文本比较两侧；
  `SendToTool` payload action 冒泡到根节点后切换工具并注入。
- handoff 真正消费：`open_tool` 取走并分派 `ToolView::apply_handoff`（Base64 / Hash /
  Certificate / PublicKey / JWT / Timestamp / QR / Duplicate / List / TextProcessor /
  Toml / JSON / TextCompare / 文本编辑器新标签）。
- 快捷键热更新：设置保存 / 恢复默认后按 `config.shortcuts` 重建 keymap，
  只替换本应用动作，保留 gpui-component 输入默认键位；Ctrl+G 转到行、Ctrl+H 替换固定绑定。
- 捕获语义：Esc 取消录制、Backspace/Delete 清空绑定。
- Esc 返回：历史 / 扩展页按 Esc 回到当前工具或欢迎页。
- 拖放：媒体工具清单与 Tauri 对齐（color_blindness 取代 folder_analyzer），
  多文件逐个打开；色盲模拟器补图片拖放。
- popout：不再响应主窗口的全局浮层 / 快捷键。
- 编辑器 Tab 拖拽排序（拖影 + 落点插入，激活项跟随）。
- 侧栏折叠态设置 / 关于高亮 + 顶部指示条；收藏行去掉多余星标。
- 设置：字体列表改为首次打开设置页枚举（启动不枚举系统字体）；accent 非法值 Toast；
  JSON 重置不再翻转 useTabs；通用保存 / 快捷键重置 Toast。
- 文本比较 / JSON / 文件夹分析状态在切工具后保持（keepalive）。

## 2. 验证（本轮实测）

| 项 | 结果 |
| --- | --- |
| `cargo test -p qraft-gpui` | 376 passed / 0 failed |
| 根包 + `qraft-core` + `qraft-runtime` `cargo test` | 全绿 |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| 根 workspace `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo fmt --check`（workspace） | 通过 |
| `pnpm lint` / `pnpm typecheck` | 0 error（159 既有 warning） |
| `pnpm test` | 190 文件 / 2217 用例通过 |
| `pnpm prettier --check "apps/desktop-tauri/src/**/*.{ts,tsx,css}"`（CI 口径） | 通过 |
| `gen-gpui-{theme,i18n,about,catalog} --check` | 一致 |
| `check-gpui-tools.mjs` | 43/43 |
| `check-gpui-ledger.mjs --strict` | 通过 |

> `pnpm prettier --check .` 会在仓库既有的 32 个文件上报格式差异（locale JSON /
> 生成脚本 / 未跟踪 `.zcode` 计划），本轮未改这些文件；CI 实际只检查
> `apps/desktop-tauri/src/**/*.{ts,tsx,css}`，该项已通过。

## 3. 性能（release）

脚本 `C:/qraft-capture/perf.ps1`，JSON 格式化器页，3 轮：

| 指标 | 本轮 | 上一轮同脚本 |
| ---- | ---- | ------------ |
| 启动到窗口可见 | 545 / 579 / 590 ms | 454 ms |
| 稳定后工作集 | 63.2–63.4 MB | 62.6 MB |
| 空闲 CPU（5s） | 0.14–0.16% | 0.14% |

- 欢迎页空壳同口径也是 526–582 ms，慢的部分不在 JSON 页初始化；字体枚举已移到
  首次打开设置页，不在启动路径。外部计时含 PowerShell / 进程创建 / 句柄轮询，
  不是应用内部首帧。
- 43 工具 release 冒烟：`TOTAL 43 FAIL 0`。
- 详细记录见 `evidence/performance-gpui.md` 第五轮小节。

## 4. 已知差异 / 未收口

- 状态栏缩进 / 编码 / EOL / 语言弹层仍只支持鼠标，键盘上下 / Enter 未接。
- 文本比较为「双输入 + 对齐只读差异列表」，Tauri 的 Monaco 行内装饰 / 可编辑双栏
  仍不可复制；同步滚动由单一对齐列表天然保证，无独立开关。
- JSON 输入仍是严格 JSON；Tauri `parseSmart` 的 XML/YAML/TOML/JSON5/Properties/URL
  自动识别未移植（本轮范围外）。
- settings / about 仍是固定尺寸居中浮层，未实现 Tauri 的可拖动 / 四角缩放。
- popout 关闭时不会把工具状态写回主窗口（keepalive 实体各自独立）。
- 更新检查只显示版本状态与 Releases 链接，没有应用内下载 / 安装流程。
- PDF / Office / Markdown 与 Monaco 多光标 / Minimap / LSP 沿用既有能力决策。
- 文件关联注册仅覆盖 argv 打开，便携版不写注册表。
- `01-ui-parity-inventory.md` 未按本轮逐行重打分；本轮增量与证据以本文件为准，台账结构校验仍通过。

## 5. 证据与回退

- 截图：`evidence/r5-text-compare.png`、`r5-folder-analyzer.png`、
  `r5-json-formatter.png`、`r5-settings-font.png`。
- 43 工具 release 冒烟：`C:/qraft-capture/smoke.ps1` → `TOTAL 43 FAIL 0`。
- 性能：`evidence/performance-gpui.md` 第五轮小节。
- 回退：Tauri 壳与 `apps/desktop-tauri/src/` 前端未改；删除 `qraft-gpui` 构建产物即可回到 Tauri 版。
  数据层只新增 `tool_prefs.text_compare_*` / `tool_prefs.json_formatter_history_v1`
  槽位与 `jmespath` 依赖，`config.json` 其它字段原样保留。
