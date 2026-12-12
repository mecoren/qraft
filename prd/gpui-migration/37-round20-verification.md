# 第二十轮验收记录（全量交付：Argus 工艺收口 + 工具页契约清扫 + 运行时性能）

> 口径同第十九轮：**布局与信息架构**以 Qraft Tauri+React 为基准；**组件工艺、交互状态、
> 动效、运行时性能**以 Argus（GPUI Kit 0.12）为基准。Argus 的任务管理器业务页面、
> 48px 标题栏整页搜索、顶部页签与 22px 状态栏不复刻（十九轮 §4 已登记）。

## 1. 本轮交付

| 范围 | 内容 |
| ---- | ---- |
| 浮层渲染正确性 | **修复区域缓存导致关于/设置内容不刷新**：浮层区域改为不缓存渲染树；语言/字体/主题变更刷新全部区域（`regions.rs`、`shell.rs`） |
| 关于页键盘 | 更新日志版本卡、开源组件页签、组件行、仓库/主页链接：`track_focus` + Tab + Enter/Space + 2px 焦点环 + role/aria（`about.rs`） |
| 壳层交互 | 标题栏 popout、设置/关于/搜索关闭按钮键盘化；搜索模式页签焦点；历史行 `aria_selected` + press；调色板/搜索开关/历史行 hover 原地填充（`titlebar.rs`、`settings.rs`、`about.rs`、`search_dialog.rs`、`history.rs`、`overlays.rs`、`sidebar.rs`） |
| 工具页布局 | aes/hmac/hash/html/json_csv/toml 六处分栏改共享 `split_half`（缝两侧 1px 边框 + `min_w_0`）；list_comparer 空态双向居中；cron_parser/json_array_table 结果面板 `overflow_hidden`；folder_analyzer 模式页签与关于页组件页签改为 `w-fit`（不再拉通栏） |
| 工具页可访问性 | list_comparer/toml_formatter/png_compressor/image_converter 共 6 个 Switch 补可访问名称；regex `trash-2` 缺失图标改 `trash`；正则参考/模板分类与 JSON 树箭头改 lucide chevron + role/aria |
| 运行时性能 | TextCompare 120ms 轮询与 TextEditor 700ms 节拍仅在工具可见且窗口激活时运行，切走/失焦/浮层遮挡即停（编辑器切走前冲刷工作区）；页切换改 `LiveTransformValue` 绘制期位移；共享工具栏/侧栏/调色板/历史行 hover 只做原地底色；JSON 格式化器渲染去掉 2×2MiB 文本复制 |
| 会话持久化 | Regex Lab 会话（模式/标志/文本/替换/单元测试用例）写入 `data_dir/regex-session.json`，800ms 防抖；测试构建禁用读写 |

### 1.1 关键修复：浮层区域缓存不随状态刷新

第十六轮把浮层做成 `ViewElement::cached` 区域后，`set_about_section` / `set_about_components_rust` /
`toggle_about_version` / `toggle_about_component` / `set_settings_tools_tab` 等只调用 `cx.notify()`。
vendor `view.rs` 的缓存语义是“实体未被 notify 前复用已渲染子树”，于是：

- 关于页点击「更新日志 / 开源许可 / 开源组件」后内容不切换；
- 设置页工具子页签、快捷键录制态、语言/字体变更后的文案不更新；
- 新增的无头测试 `about_disclosures_are_reachable_with_tab` 在组件页签上失败，暴露该缺陷。

修复：浮层区域返回 `div().refine_style(style).child(view)`（不缓存），打开/关闭浮层同时
`cx.notify()`；全局语言/字体/主题变更调用 `refresh_all_regions()`。动画帧仍由
`redraw_region(Overlay)` 单独重绘，不重建壳层。

## 2. 门禁结果

| 项 | 结果 |
| ---- | ---- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy --release --all-targets -- -D warnings` | 通过 |
| `cargo test --release` | **528 passed / 0 failed**（新增 `about_disclosures_are_reachable_with_tab`） |
| 46 工具 release 冒烟 | `TOTAL 46 FAIL 0` ×2 |
| 性能（release，预热后冷却三轮） | first-frame **231 / 231 / 231 ms**；window-open **263 / 261 / 259 ms**；RSS **69.2 / 69.0 / 68.8 MB**；空闲 CPU **0 / 0 / 0.47%** |
| `check-gpui-tools` | 46 registered / 46 expected — OK |
| `check-gpui-ledger --strict` | 通过 |

## 3. 截图证据（本地 `evidence/r20-*.png`，PNG 不入库）

| 截图 | 核对点 |
| ---- | ---- |
| `r20-welcome` / `r20-welcome-dark` | 欢迎页 46 工具、KPI、分类、两行省略、明暗主题 |
| `r20-settings` / `r20-settings-dark` | 设置浮层、主题卡选中态、浮层不缓存后内容正确 |
| `r20-about` | 关于页四分区导航 |
| `r20-focus-about` / `r20-about-components` | 更新日志折叠卡 + 版本卡 Tab 焦点环、开源组件页签（`w-fit` 轨道，分区切换后重新渲染） |
| `r20-search` / `r20-palette` | 搜索双模式、命令面板分组与分类徽标 |
| `r20-tool-{base64_codec,json_formatter,text_editor,image_converter,text_compare,folder_analyzer,list_comparer,regex_tester}` | 配置栏 caption、26px 面板头、左右分栏缝边框、空态居中、folder 页签 w-fit |
| `r20-focus-about` | 关于页版本卡 Tab 焦点环 |

## 4. 显式保留边界

| 项 | 说明 |
| ---- | ---- |
| Argus 任务管理器页面/图表/48px 标题栏/顶部页签/22px 状态栏 | 产品信息架构不同，不复刻（十九轮 §4 口径）。 |
| Fluent `control_edge` 控件面 | Qraft 视觉基准是 Tauri 的 shadcn 控件面（1px 描边 + 聚焦 ring）；改用 Fluent 底边会改变整套控件视觉身份。 |
| 菜单/提示投影 | Tauri `TooltipContent` 使用 `--shadow-card-hover`；与 Argus「菜单无投影」是两套设计系统。 |
| PDF 页面渲染/AcroForm、Office 版式与写回、Markdown WYSIWYG/Mermaid/KaTeX | 已登记 CAP-B（十八轮 §3），本轮不扩范围。 |
| TextCompare 工具栏 glyph 与工具级 TabBar 24px | glyph 与 Tauri 的图标差异属 P2 视觉打磨；TabBar 24px 是 gpui-kit `Size::Small` 组件尺寸，与 Tauri 28px 轨道相差 4px，未找到不破坏组件内边距的显式覆盖方式，登记为后续统一批次。 |
| 正则用例逐条结果 PASS/FAIL | Tauri 只在汇总处显示通过/失败计数；GPUI 逐条状态为英文，属 P2 文案打磨，新增 i18n key 需改 Tauri 共享 locale 与生成物，留待下一轮。 |
| 窗口最小化时的短周期轮询 | 已用窗口激活观察者暂停当前工具轮询；剪贴板/转发的 1–1.5s 轮询仍按既有节流运行（P2）。 |

## 5. 结论

本轮关闭了四路审计的 P1 项，并修复了一个由区域缓存引入、此前无头测试覆盖不到的
**浮层内容不刷新**回归：关于页分区/组件页签与设置子页签现在即时生效，且可用 Tab 到达新内容。
工具页补上了六处分栏缝边框、空态居中、可访问名称与缺失图标；运行时把两个常驻轮询
收敛到“可见且激活”才运行，页切换不再触发布局回流。

门禁全绿：528 GPUI 测试、46/46 冒烟 ×2、首帧 231ms、RSS 68.8–69.2MB、空闲 CPU ≤0.47%。
