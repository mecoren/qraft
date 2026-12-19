# Qraft GPUI 平价收口计划（v2.0）

> 日期：2026-12-05 · 基线：`main` @ `8c05022`（43 工具视图已接入，壳层部分完成）
> 上游：`00-master-plan.md`（架构/验收）、`01-ui-parity-inventory.md`（台账）、`04-capability-decision-table.md`（能力决策）、`05-execution-plan.md`（首轮执行）
> 本文件替代 `05` 作为**当前开工基线**：05 的 P1–P5 已完成，本轮聚焦 P6–P9 的真实差距。
> 基准：布局/交互以 Qraft Tauri 壳（`apps/desktop-tauri/src/` + `apps/desktop-tauri/src-tauri`）为准；组件、视觉与性能范式以 `C:\Develop\project\00_AI\Argus` 为唯一参照。

---

## 0. 现状核对（2026-12-05 实测，含截图）

已完成（有代码与证据）：

- 43 个工具视图注册（`ui/tools/mod.rs` 的 `tool_views!`），`check-gpui-tools.mjs` 通过。
- 壳层骨架：32px 标题栏、侧栏、Welcome/Extensions/History/Tool 路由、命令面板、设置/关于浮层、popout、剪贴板检测轮询、窗口态、单实例。
- 数据：`config.json` 读取尚未接入设置页；`prefs.json` 承载 palette/语言/收藏/最近。
- 质量门禁：`cargo check` 绿；历史记录 250 tests（`m5.md`）。

实测差距（截图对比：`baseline/tauri-*.png` vs `evidence/current-*.png`）：

| 区域 | Tauri 基准 | GPUI 现状 | 结论 |
| --- | --- | --- | --- |
| 标题栏 | 左品牌 + 当前工具菜单栏（文件/视图），中工具图标+名称+popout，右窗控 | 仅品牌 + 文本名 + popout，**无工具菜单栏**、无图标 | 缺 |
| 侧栏 | 汉堡 + 搜索；所有工具 / 文本编辑器（固定）/ 收藏 / 8 分类（图标+展开箭头）/ 底部管理扩展·设置·关于；无每项星标 | 搜索 + “所有工具”文字；分类无箭头/图标；每项常显星标；缺固定文本编辑器与收藏区 | 缺 |
| 欢迎页 | Hero 图标+版本内联+tagline；KPI 带图标；最近使用/收藏为空隐藏；分类分组带计数；底部反馈栏 | Hero 卡片无图标；KPI 无图标；分类标题无图标/计数；缺反馈栏 | 缺 |
| 设置 | 880×620 可拖动模态，左菜单 5 项（主题/字体/通用/工具设置/快捷键），主题含“跟随系统”+自定义 accent；字体族/字号/字重/预览；通用（历史数/清空确认/语言/智能检测）；工具设置（编辑器展示 7 项+命名风格+JSON 缩进）；快捷键 26 项捕获；检查更新在关于页 | 单页：palette 卡 + 语言 + 4 条只读快捷键；无字体/通用/编辑器/命名/JSON/快捷键编辑；未读写 `config.json` | 缺 |
| 关于 | 4 分区（应用信息/更新日志/开源许可/开源组件），版本徽标+检查更新，20 版本双语日志 | 单页文案，无分区/日志/许可/组件 | 缺 |
| 全局搜索 | Ctrl+Shift+F：功能模式 245 条索引（工具/区块/设置/设置项/页面）+ 文本模式（打开编辑器搜索/替换、Aa/词/正则/替换开关） | 无 | 缺 |
| 命令面板 | 分组（检测建议/工具/操作）、模糊排序、结果计数、底部键位提示 | 简化列表，无分组/计数/操作项 | 缺 |
| 工具页 | 配置卡（边框+“配置”+headerHint+96px caption 行）；Monaco 编辑器；每面板 26px 标题栏 + 动作；底部状态栏（字符/行列/空格/EOL）；分隔缝两侧边框 | 配置区无卡片/常缺 headerHint；Textarea 无行号/状态栏；部分按钮溢出/空态未垂直居中 | 缺 |
| JSON 格式化器 | 多标签编辑器工作区 + 工具栏（格式化/修复/压缩/转义/去转义/展开嵌套/排序/转文本/树形/JSONPath）+ 双栏状态栏 | 简单配置 + 双 textarea，无标签/工具栏/树/JSONPath | 缺 |
| 快捷键 | 26 项可配置、冲突校验、恢复默认、逐项清除 | 仅 4 条只读 | 缺 |
| Toast/右键菜单/工具提示 | sonner toast、侧栏/编辑器右键菜单、title 提示层 | 无统一 toast；无侧栏右键菜单；title 提示缺失 | 缺 |
| 系统集成 | 文件关联 argv、拖放授权、窗口态恢复、更新检查 | 拖放已接；argv/关联/更新检查未接 | 缺 |
| 工具功能降级 | — | CAP-07 视频无解码、CAP-08 编辑器无高亮/多光标/折叠、CAP-09 图片粘贴、regex 无替换、YAML 丢注释、XSD 部分校验 | 需逐项收口 |

---

## 1. 完成定义（Oracle）

| # | 判据 | 验证 |
| - | ---- | ---- |
| O1 | 43 工具 + 5 页面 + 6 浮层全部可进入且无占位 | `node scripts/check-gpui-tools.mjs` + 逐页截图 |
| O2 | 壳层布局与 Tauri 版逐区域对齐（标题栏/侧栏/欢迎/设置/关于/搜索/命令面板） | `baseline/` 与 `evidence/` 并排截图 + 手工清单 |
| O3 | 设置项可写回 `config.json`（共享数据契约），重启保留；GPUI 专属项进 `prefs.json` | 集成测试 + 手工重启 |
| O4 | 工具页统一 chrome：配置卡、面板标题栏 26px、状态栏、空态双向居中、错误条 | 组件单测 + 截图 |
| O5 | 代码面板使用带行号/高亮的编辑器组件；JSON 工具含标签/工具栏/树/JSONPath | 截图 + 单测 |
| O6 | 质量门禁：fmt/clippy/test（qraft-gpui + 根包 + core + runtime）、生成物 --check、台账校验 | CI 等价命令 |
| O7 | 无 `todo!`/`unimplemented!`/占位文案；无功能缺失的已知降级（CAP-07/08/09 等逐项关闭或给出可验证替代） | `rg` + 台账 |
| O8 | 性能：release 冷启动 ≤ Tauri 基线、空闲 RSS < 150MB、万行列表滚动流畅 | `evidence/performance.md` |

---

## 2. 阶段与节点

> 时间按连续执行估算；每阶段一次提交（Conventional Commits 单行中文），可独立回滚。

### P0 计划与基线（2026-12-05，半天）

- 交付：本文件；`baseline/` 参考截图；`evidence/current-*.png` 现状截图；差距表。
- 完成标准：计划入库；基线截图可复现（脚本/命令记录在 `evidence/README.md`）。

### P1 壳层 chrome 对齐（2026-12-05，1.5 天）

| 节点 | 任务 | 交付标准 |
| ---- | ---- | -------- |
| P1-1 | 标题栏：品牌 + 当前工具菜单栏（文件/视图，随工具注册）+ 中段图标/名称/popout | 与 `baseline/tauri-*.png` 并排一致；菜单可键盘操作 |
| P1-2 | 侧栏重写：汉堡+搜索头、所有工具/固定文本编辑器/收藏/8 分类（图标+展开箭头+计数）、底部三项、无星标、右键菜单（收藏/弹出）、折叠态图标栏、搜索过滤 | 截图一致；点击/展开/折叠/右键可用 |
| P1-3 | 欢迎页重写：hero（图标+内联版本）、KPI 图标卡、最近/收藏（空隐藏）、分类分组+计数、反馈栏、滚动 | 截图一致；空态正确 |
| P1-4 | 历史页：行布局（图标+名称+输入/输出摘要+时间+耗时）、空态、清空确认 | 截图一致；清空可用 |
| P1-5 | 扩展页：与 Tauri ExtensionsPage 对齐（卡片/说明/操作） | 截图一致 |
| P1-6 | 剪贴板检测条：位置/样式/跳转/关闭；Toast 宿（sonner 等价） | 截图一致；跳转打开对应工具 |
| P1-7 | 侧栏折叠动画、hover/active 指示条、焦点环（Argus 范式） | 视觉核对 |

### P2 设置/关于/检索（2026-12-06，2 天）

| 节点 | 任务 | 交付标准 |
| ---- | ---- | -------- |
| P2-1 | 设置壳：880×620 模态、可拖动、左菜单 5 项、内容卡片、Esc/遮罩关闭 | 截图一致 |
| P2-2 | 主题：跟随系统 + 7 palette + 自定义 accent（颜色输入/校验/预览）→ `config.json` | 切换即时生效、重启保留 |
| P2-3 | 字体：系统字体枚举、UI/代码字体选择、字号/字重分段、预览 | 选择落盘并影响 UI/编辑器 |
| P2-4 | 通用：最大历史数、清空前确认、界面语言、剪贴板智能检测 | 保存/重置可用 |
| P2-5 | 工具设置：编辑器展示 7 项 + 命名风格顺序 + JSON 缩进/制表符 | 落盘并生效 |
| P2-6 | 快捷键：26 项捕获/清除/冲突校验/恢复默认 | 落盘并驱动 actions |
| P2-7 | 关于：4 分区、版本+检查更新、更新日志（双语 20 版本）、许可、开源组件 | 截图一致；滚动流畅 |
| P2-8 | 命令面板：检测建议/工具/操作分组、模糊排序、结果数、底部键位 | 键盘全路径 | 
| P2-9 | 全局搜索：功能索引（工具/区块/设置项/页面）+ 文本模式（编辑器搜索/替换、Aa/词/正则/替换） | 跳转定位高亮；Esc 关层 |

### P3 工具 chrome 与编辑器（2026-12-07，2 天）

| 节点 | 任务 | 交付标准 |
| ---- | ---- | -------- |
| P3-1 | 工具页骨架：配置卡（边框/标题/headerHint/96px caption）、面板标题栏 26px、分隔缝边框、状态栏、空态双向居中、错误条 | 单测+截图 |
| P3-2 | 代码面板组件：`EditorState` 行号/语法高亮/折叠/智能缩进；只读/可编辑；状态栏光标/字符/EOL；复制/清空动作 | 与 Tauri 截图对齐 |
| P3-3 | JSON 格式化器：多标签、工具栏动作、树视图、JSONPath、转文本、统计、CSV | 主路径+边界；截图一致 |
| P3-4 | 其余使用编辑器的工具迁移到 P3-2 组件（Base64/GZip/XML/YAML/SQL/TOML/JWT/JSON 等） | 行号/高亮/状态栏可见 |

### P4 工具功能收口（2026-12-08，3 天，按批次提交）

| 批次 | 范围 | 收口项 |
| ---- | ---- | ------ |
| P4-1 | 编码/格式化族（Base64/GZip/HTML/JWT/JSON/SQL/XML/YAML/TOML/JsonCsv/JsonArrayTable） | 对照 Tauri 工具逐项补动作/统计/错误定位；YAML 保注释；SQL 方言 AST；JSON 工具栏 |
| P4-2 | 生成/测试族（UUID/ULID/NanoID/Password/HMAC/OTP/Lorem/Regex/QrCode/Hash/Cron/IPv4/IpParser/ColorConverter/ColorBlindness） | Regex 替换页签；OTP 进度环；二维码读取；颜色多格式 |
| P4-3 | 文件/图像/文本族（FolderAnalyzer/DuplicateDetector/ImageMetadata/ImageConverter/PngCompressor/VideoToGif/TextCompare/TextProcessor/ListComparer/TextEditor） | 视频真实解码；图片粘贴；文本比较折叠/同步滚动/块复制；文本编辑器标签/文件树/查找替换/编码/外部变更 |

### P5 系统集成（2026-12-09，1 天）

- 文件关联 argv 打开对应工具；拖放授权与路由；窗口态原子写/prune；单实例转发；更新检查（关于页）；剪贴板图片。
- 完成标准：双击 `.json` 打开 JSON 工具；窗口位置恢复；更新检查状态可见。

### P6 验收与证据（2026-12-09，1 天）

- 台账回填零悬空；`baseline/` vs `evidence/` 全页面并排；交互清单；性能对照（release）；smoke 全绿；CI 等价命令全绿。
- 提交 `docs(gpui): 平价收口与验收证据`。

---

## 3. 统一技术规格

- **布局**：`ui/shell.rs` 根 = 标题栏 + 侧栏 + 内容 + 浮层；内容页面各自滚动。
- **主区**：`ResizablePanelGroup horizontal`，50/50，字符串百分比；两侧 `border-r`/`border-l`；面板标题栏 26px。
- **配置区**：`config_section(title="配置", header_hint=...)` 卡片（圆角 + 边框），行 = 96px caption + 控件列 `flex-wrap`；行级说明走 `captionHint`（原生 title 层）。
- **编辑器**：`EditorState`（`language()`、`line_number(true)`、`folding(true)`、`smart_indent(true)`）；只读结果面板用 `readonly(true)`；状态栏从 `value()`/游标计算。
- **设置持久化**：`qraft-runtime` 的 `UserConfig`（`config.json`）为主；GPUI 专属（palette 选择、侧栏折叠、窗口态）进 `prefs.json`；读写均原子写，解析失败回退默认。
- **Toast**：进程级队列 `Vec<Toast>` + 3s 自动消失；错误/成功/信息三色；右下角堆叠。
- **动画**：仅用 GPU 友好属性（宽高/透明度/位移），时长 120–180ms，easing `ease-out`；不引入每帧计时器。
- **性能**：列表一律 `uniform_list`；大文本切块；后台执行器跑哈希/压缩/图片/视频；render 内不做 IO。

---

## 4. 提交与验证

每个 P 阶段结束：

```bash
cd apps/desktop-tauri/src-tauri && cargo fmt --check && cargo clippy -p qraft-gpui --all-targets -- -D warnings && cargo test -p qraft-gpui
cd .. && node scripts/check-gpui-tools.mjs && node scripts/gen-gpui-i18n.mjs --check && node scripts/gen-gpui-theme.mjs --check
```

提交信息：`feat(gpui): <阶段成果>` / `fix(gpui): <修复>` / `docs(gpui): <文档>`；每阶段单独提交。

---

## 5. 风险与对策

| 风险 | 对策 |
| ---- | ---- |
| GPUI Kit 组件能力不足（菜单/模态/Toast） | 优先用 `Root` 对话框栈、`Popover`/`Menu` 原语；缺项自绘但复用主题 token |
| 43 工具逐一对齐工作量 | 先抽公共 chrome，再按批次对照 Tauri 源码逐工具收口；每批只保留可验证差异 |
| 设置写入破坏 Tauri 数据 | 复用 `qraft-runtime::store::config`，字段白名单 + 原子写；未知字段保留 |
| 编辑器性能（大文件） | `EditorState` 自带 rope/窗口化；10 万行只读模式 + 搜索虚拟化 |
| 证据不可复现 | 截图脚本与命令写入 `evidence/README.md`，固定窗口尺寸与主题 |

---

## 6. 执行进度（2026-12-05 本轮）

| 阶段 | 状态 | 交付 |
| ---- | ---- | ---- |
| P0 | 完成 | 本计划、`baseline/` 参考截图、`evidence/` 现状截图、采集说明 `evidence/README.md` |
| P1 壳层 | 基本完成 | 标题栏（品牌/工具菜单栏/中段工具名+popout/窗控）、侧栏（汉堡+搜索、所有工具、固定文本编辑器、收藏、8 分类展开、右键菜单、折叠 rail）、欢迎页（Hero/KPI 图标卡/最近/收藏/分类计数/反馈栏）、扩展页、历史页（相对时间/清空禁用）、剪贴板检测条（opt-in + handoff）、Toast 宿主 |
| P2 设置/关于/检索 | 完成主路径 | 880×620 设置面板 5 分区（主题/字体/通用/工具设置/快捷键）、920×640 关于 4 分区（信息/更新日志/许可/组件，数据生成自前端同源）、全局搜索（功能索引 + 文本模式 + 全部替换）、命令面板保留 |
| P3 工具 chrome | 部分完成 | 配置区卡片化（全工具生效）、JSON 格式化器去重复标题 + 状态栏（字符/行/空格/EOL） |
| P4 工具功能 | 主路径完成 | 43 工具可进入且主路径可用；台账回填显示仍有 405 个降级子项（次要菜单/批量/大文件等），逐项见 01 台账 |
| P5 系统集成 | 部分完成 | 命令行/文件关联打开文本文件、单实例互斥提示、系统外观跟随、外部链接 |
| P6 验收 | 台账完成 | 质量门禁与证据；1267 行台账零 `待实现`、`--strict` 通过；全量 1:1 视觉/交互差异仍以台账为准 |

### 6.1 剩余差距（按影响排序）

1. 工具内部功能：JSON 格式化器的多标签/树/JSONPath/工具栏未复刻；视频转 GIF 无真实视频解码（CAP-07）；文本编辑器无语法高亮/多光标/跨文件替换（CAP-08）；图片粘贴未接入（CAP-09）；正则测试器无替换页签；YAML 格式化丢注释；XSD 仅良构校验。
2. 工具页公共件：输入/输出编辑器仍用 `TextareaState`，无行号/语法高亮；仅 JSON 格式化器接入状态栏；其余工具状态栏后续按批接入。
3. 系统集成：单实例文件参数转发、拖放类型路由（文本/图片/超限）、更新检查（当前为打开 Releases 页）、窗口关闭冲刷未完成。
4. 台账：`01-ui-parity-inventory.md` 尚未按本轮实现回填。

## 7. 第二轮进度（2026-12-05 晚）

| 项 | 状态 | 证据 |
| -- | ---- | ---- |
| 代码编辑器 | 完成 | `EditorState` + `gpui-kit/syntect`；13 个代码工具 + 文本编辑器行号/高亮/折叠；文本编辑器按扩展名选语言 |
| JSON 工作区 | 完成主路径 | 多标签、工具栏（格式化/压缩/排序/树形/JSONPath/清空）、折叠树、`jsonpath-rust` 查询结果 |
| 正则测试器 | 完成 | 「替换」模式（`regex` crate、i/m/s/x、`$1/$name` 模板、结果复制） |
| 文本编辑器 | 完成主路径 | 左侧「打开的编辑器」、文件夹树（按需展开）、跨标签替换、未保存关闭确认（取消/放弃/保存） |
| 图片粘贴 | 完成 | image_converter / png_compressor / image_metadata / color_blindness / qrcode 五工具 |
| XSD | 子集完成 | sequence/all/choice、min/maxOccurs、必填属性、基础类型、enumeration；9 项单测 |
| 视频真实解码 | 完成 | `logic/video_decode.rs`（Media Foundation，`MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING`，RGB32→RGBA + stride 翻转）；`video_to_gif` 接入真实视频源并跑通 GIF 编码（640×360 / 201 帧 / 13.2s 样本；30 帧 · 256 色 · 1.9MB） |
| YAML 注释保留 | 完成 | `logic/yaml_fmt.rs` 按「键名 + 出现顺序」重挂整行/行尾注释；多文档与排序后注释跟随；5 项单测 |
| 台账回填 | 完成 | 1267 行按 GPUI 代码逐行回填：已实现 600 / 降级 405 / 砍掉 262，零 `待实现`；`check-gpui-ledger.mjs --strict` 通过；降级/砍掉均登记 CAP/DIFF 编号 |

## 8. 第三轮进度（2026-12-06）

本轮以「可直接使用」为目标，完成并逐项验证：

| 项 | 状态 | 证据/提交 |
| -- | ---- | -------- |
| 工具动作收敛 | 完成 | 31 个工具的标题栏按钮统一走 `config::header_action*`；修复 ghost 按钮 disabled 语义与未使用导入；`8f5a07a` |
| 工具 keepalive | 完成 | `QraftShell::ensure_tool_view` 按 toolId 缓存；切走再切回保留输入；换语言清理重建；单测 `tool_views_stay_alive_when_switching`；`b8aed89` |
| 配置行说明 | 完成 | `caption_hint` 接入标题浮层（420px 上限、GPUI 500ms 延迟）；`b8aed89` |
| 公共件 i18n | 完成 | 配置区标题与编辑器状态栏改走 `chrome.config_card.title` / `chrome.code_editor.*`；工具动态错误改 `i18n::current()`；`b8aed89`、`69867f2` |
| 浮层/Toast 动效 | 完成 | 浮层与 Toast 150ms 淡入；遵循 Argus「菜单/提示关闭投影」规范；`b8aed89` |
| 编辑器查找 | 完成 | 上一个/下一个（选中并滚动）、Aa/全词/正则、跨标签替换走 `regex` 引擎；4 项单测；`89f2790` |
| 外部修改检测 | 完成 | 2s 轮询 mtime；提示条提供覆盖/重新加载；保存前乐观校验；`f81d399` |
| 本地历史 | 完成 | 覆盖保存前快照到 `file-history/`（与 Tauri 共用）；File > 历史版本对话框可恢复/清空；`f81d399` |
| 工作区恢复 | 完成 | `editor-workspace.json` 持久化 Tab/文件夹/草稿（20 万字符截断），重启恢复已验证；`f81d399` |
| 更新检查 | 完成 | 关于页访问 GitHub `latest.json`（6s 超时），显示最新/新版本/不可达；`69867f2` 后提交 |
| 43 工具冒烟 | 通过 | `QRAFT_GPUI_TOOL` 逐个启动 43/43，FAIL 0 |
| release 便携版 | 进行中 | `qraft-gpui.exe` + `PORTABLE-README.md`；性能数据待写入 `evidence/performance-gpui.md` |

### 8.1 仍未收口（按影响排序）

1. 编辑器：文件树右键新建/重命名/删除、编码/EOL 切换、>20MB 大文件窗口化、Alt+←/→ 位置历史、Markdown 三视图（CAP-04 砍掉）。
2. 文本比较：多文档 Tab、F7 差异导航、WinMerge 块拷贝、同步滚动（现为单文档并排 + 统计/导出）。
3. 文件夹分析：进度/取消、search 模式、四类明细表（当前扫描主路径可用）。
4. JSON 格式化器：历史 popover、剪贴板填充条、精度警示、JSONPath/JMESPath 引擎切换。
5. 工具级「发送到」菜单与部分快捷键接线。
6. 安装包/文件关联注册：便携版不写注册表。

