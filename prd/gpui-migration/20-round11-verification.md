# 第十一轮验收（P2 清零 + P3 收口，2026-12-09）

> 计划：`19-round11-completion-plan.md`。
> 口径：布局 / 页面以 Qraft Tauri 为准；组件工艺、动效与运行时性能以本地 Argus
> 为工程基准。PDF / Office / Markdown 与 Monaco 高级能力维持 CAP-01..04，不在本轮范围。

## 1. 壳层与页面（8/8）

| # | 项 | 结果 |
| - | -- | ---- |
| 1 | 应用 Logo | 新增 `assets.rs` 自定义 `AssetSource`（内嵌 `assets/logo.svg`，其余委托 gpui-kit `AllAssets`），入口 `with_assets(QraftAssets)`；标题栏 16px、欢迎页 40px、关于页 56px 均改用品牌 Logo（`brand/logo.svg`），移除通用 `code-xml` |
| 2 | 侧栏搜索 | 前置 Search 图标（`Input::prefix`，14px），默认尺寸恢复 `Size::Medium` = 32px（原 `.small()` 24px）；顶栏 px12 / 开关 32px、列表 px8/gap2 对齐 Tauri；搜索框与折叠按钮补 `aria_label` |
| 3 | 欢迎页 | Hero 去图标底瓦片、`py-6`、Logo 40px；KPI 行改为窗口 ≥1024 四列 / 否则两列，卡片 `bg-card/90` + 双层 `shadow-card`、图标盒 ring、数值 `primary`、标签 11px（英文转大写）；区块标题 `mt-7/mb-3`；分类组 `gap-6`、标题 13px semibold + 计数；反馈栏 `shadow-card`；工具卡补 `shadow-card` / hover `shadow-card-hover` 与 primary/30 边框 |
| 4 | 历史页 | raw toolId（非名称）+ 独立 muted 时间 span（12px）+ mono 摘要；标题 14px；清空按钮补 Trash2 图标与 `aria_label`；header 16/8 |
| 5 | 设置页 | header 48、左栏 208、内容 p-24、圆角 12；卡片改 `p-6`、标题 16px + 20px 图标、说明 14px、`bg-card`；主题网格改 `grid-cols-3`，卡片 p12/预览 48px/标签 14px，选中 2px 主色边框 |
| 6 | 关于页 | header 48、nav 176、内容 p-24 + `max-w-3xl`（`mx_auto` 居中）、Logo 80px 品牌图（内边距 12、`bg-muted/50` + 轻阴影）、名称 16px semibold、副标题 `chrome.welcome.hero_title`、关闭按钮补 aria |
| 7 | 浮层 | scrim `hsla(0,0,0,0.8)` 与 Tauri `black/80` 一致；设置 / 关于 / 命令面板 / 全局搜索统一 12px 圆角（搜索面板此前 10px）；命令面板空态与全局搜索空态改为内容高（px24/py48/text14），不再固定 180/240px |
| 8 | 剪贴板条 / 命令面板 | 检测 chip 最多 3 个（`.take(3)`）；dismiss 补 `aria_label`；操作区行补 `role=Button` + `aria_label`；标题栏文件菜单的关闭项改用实际存在的 `close`/`close_all` key（原 `menu_close` 缺失会显示 key 原文） |

## 2. 工具 P2（24/24）

### 2.1 批次 A

| 工具 | 结果 |
| ---- | ---- |
| base64_codec | 文件解码恢复二进制预览：后端 `mode=binary` + `extra{base64,mime,bytes}`，图片走 `RenderImage`、其余下载卡片；Data URL 默认开；状态栏 `input → output bytes · ms`；文件信息补 MIME；另存文件名按 MIME 取扩展名 |
| public_key_decoder | 复制改为解析报告文本（Kind/Algorithm/Size/Modulus/Exponent/Curve/Point/Fingerprint/SPKI 大小，含单测）；空态 KeyRound 图标 |
| jwt_parser | 状态/时间行移入右侧结果区顶部；token/header/payload/signature 全部 `editor_pane` + 状态栏；去掉手动解析按钮（保留防抖自动解析）；签名面板标题渲染 `signature_hint` |
| regex_tester | 恢复 40/36/24 三栏（`split_three`），解释树常驻第三栏；Match 页不再内嵌 220px 解释树；缝边框由共享分栏提供 |
| xsd_tester | verdict 去 160px 上限；双编辑器 `editor_pane` 状态栏；XSD placeholder 改为 schema 片段、XML 移除误导占位 |
| json_formatter | 输入栏增加打开文件（rfd + 读取错误提示）与 OS 拖放入口；文档 Tab 栏改 28px 全高下划线式（右分隔线 + 3px 主色条），移除 32px 胶囊 |
| json_minifier | 恢复三排分组转换按钮（33 个既有转换）；进阶区默认折叠可展开；输入栏 paste/open/clear；两侧编辑器 22px 状态栏 + 统计串 tooltip |
| sql_formatter | minify 时隐藏缩进行；minify 开关不再重复显示「压缩输出」（caption + hint + accessible label）；补行图标/hint 与双编辑器状态栏 |
| xml/yaml_formatter | 错误 banner 叠在仍挂载的输出编辑器上方（保留上次结果）；补行图标与状态栏；移除多余格式化按钮（自动格式化）。YAML 统计 chip / `Lx:Cy` 错误 chip：现有视图状态无解析统计，登记为 DIFF-11-01 |
| lorem_ipsum | 三条 caption hint；数量输入清洗为纯数字并钳 1..999 回写；图标改 `refresh-cw` |

### 2.2 批次 B

| 工具 | 结果 |
| ---- | ---- |
| password_generator | 长度/数量改数字掩码 + 校验 + min/max，右对齐 80px；订阅输入变化实时重算强度条 |
| uuid/ulid | 行图标与计数 hint；复制仅在有输出时显示；ULID 标题固定 `ULID`、移除占位 |
| otp_generator | 位数 Select → 数字输入 6..8；计数器数字输入；验证码输入与结果移入右侧输出区 |
| color_blindness_simulator | 去根重复边框；空态 2×2 网格 + EyeOff；拖拽高亮；移除多余粘贴按钮（粘贴事件入口保留） |
| image_converter | WebP 质量隐藏（image crate 仅无损 WebP，登记 DIFF-11-02）；JPEG 背景色禁用、WebP 关闭背景时同样锁定；源图预览去 300px 上限；批量产物格式在 run 时固化 |
| png_compressor | 文件动作移到内容工具栏；切换无损/有损不再清结果；单图并排对比保留并补「原始/压缩后」标签 |
| image_metadata | 45/55 分栏；标签列 160px；空态图标 + 拖拽高亮 |
| video_to_gif | 产物 GIF 解回逐帧 RenderImage 动画预览（带每帧延时）；抽帧 done/total 进度；fps/px 单位；仅接受视频；载入时 end = min(3s, duration)；错误 banner 不再替换结果 |
| color_converter | 移除 OKLCH（7 格式）；11 段明暗梯度；逐值复制；右侧只读输出编辑器（`text_pane` + `code_editor`）；色样 64px 全宽 |
| list_comparer | 去重复 headerHint、去 Compare 按钮；结果编辑器常驻（placeholder 空态）；三栏 34/33/33 |
| folder_analyzer | 移除 Lines/Words 预扫描开关；模式 TabBar 移到页级；只读提示独立成行 |
| text_editor | 侧栏面板 `pr(2px)` 形成真实 2px 缝；状态栏 22px；语言徽章补文件图标 |
| cron_parser | 默认 `0 0 * * *` / 5 条；upcoming/previous 上下卡片；时区补齐 21 个；自然语言描述覆盖分/时/日/月/周常见组合（27 个新 key，双语）；数量数字输入 1..100 |
| number_base_converter | 26px 面板标题改 h2；错误内联在输入下方且四行结果保留为 `-`；溢出说明移入结果列表 |

## 3. P3 工程项

- **表格文本缓存**：vendored `gpui-pre` 已带 Argus 文本缓存补丁——`TextLayoutInner::cached_size`
  与 `shape_single_line_truncated`（`vendor/gpui-pre/src/elements/text/argus_text.rs:11,89`），
  普通/样式文本跨帧复用 keyed measurement 与最终布局（`vendor/gpui-pre/ARGUS-PATCHES.md`）。
  qraft 表格无自绘 Element：JSON 数组表只采样前 200 行估宽（`ui/tools/json_array_table.rs:579`）
  并以 `uniform_list` 虚拟化，无需再建 `CellValues/ShapePool`。
- **菜单键盘**：标题栏文件/视图菜单与侧栏右键菜单使用 gpui-component `PopupMenu`/`ContextMenu`；
  该组件内置 `up/down/left/right/enter/escape` KeyBindings 并在打开时 `focus_handle.focus`
  （`gpui-component-0.12.0/src/menu/popup_menu.rs:29-32,1158,1189`），qraft 侧菜单继承该模型。
- **Tooltip 与菜单互斥**：gpui-component 未暴露「菜单已打开」的全局状态，无法在不 vendored
  该组件的前提下实现全局互斥；登记为 DIFF-11-03，未在本轮引入额外浮层框架。
- **a11y 文本上报**：vendored GPUI 的字符串/`StyledText` 在 prepaint 自动
  `Window::report_a11y_text`（`vendor/gpui-pre/src/elements/text.rs:279,347,567`；
  patch 实现在 `vendor/gpui-pre/src/window/argus_a11y.rs:36`）。qraft 无自绘文本 Element，
  本轮为壳层控件补 `role`/`aria_label`/`aria_selected`/`accessibility_label`（侧栏、历史、
  命令面板、设置/关于/搜索关闭、工具标题栏动作、Switch）。
- **动效**：`ui/motion.rs` 常量（遮罩 167ms、浮层 96→100% 250ms、Toast 250/2500/167ms、
  侧栏 167ms）为 Argus Win11 规格，本轮未改。
- **可访问性完整树 / UIAutomation 遍历**：Windows 无头 CI 无 UIA 客户端，登记为人工验收项
  （DIFF-11-04）。

## 4. 门禁

| 项 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| workspace `cargo clippy --all-targets -- -D warnings` | 通过（仅既有 manifest 未用依赖提示） |
| `cargo test -p qraft-gpui` | 456 passed / 0 failed |
| `cargo test -p qraft -p qraft-core -p qraft-runtime --locked` | root 85 单测 + 31 集成（1 ignored）、core 261、runtime 82 全绿；doc-tests 0 |
| `pnpm prettier --check "apps/desktop-tauri/src/**/*.{ts,tsx,css}"` | 通过（CI 同口径）；本轮新增/修改的 8 个 tool locale JSON 也经 `prettier --write` 格式化 |
| `pnpm lint` | 0 error / 159 既有 warning |
| `pnpm typecheck` | 通过 |
| `pnpm test`（全量） | 190 文件 / 2217 用例通过 |
| `gen-gpui-i18n.mjs --check` | 2243 keys 一致 |
| `check-gpui-tools` / `check-gpui-ledger --strict` | 43/43；1267 行通过 |
| 43 工具 release 冒烟 | `TOTAL 43 FAIL 0` ×2（2026-12-09，最终二进制，`C:\wt\release\qraft-gpui.exe`） |

## 5. 性能

环境：Windows 11 x64，1536×1094 逻辑视口（scale 1.75），release（thin LTO + strip）。
脚本：`scripts/gpui-perf.ps1`（`QRAFT_GPUI_STARTUP_TRACE` + `MainWindowHandle` 轮询），
二进制：`C:\wt\release\qraft-gpui.exe`（59.5 MB）。

| 轮次 | 外部可见 | first-frame | window-open | RSS | 空闲 CPU |
| ---- | -------- | ----------- | ----------- | --- | -------- |
| 1 | 507 ms* | 313 ms | 346 ms | 68.0 MB | 0.16% |
| 2 | 358 ms | 283 ms | 310 ms | 68.0 MB | 0.00% |
| 3 | 337 ms | 311 ms | 333 ms | 68.1 MB | 0.00% |

- *首轮外部可见含 Defender 扫描新 exe，不计入中位数。
- 首帧中位数 **311 ms**（目标 ≤550 ms）✓；window-open 中位 333 ms；RSS **68.0 MB**（≤100 MB）✓；
  空闲 CPU **≤0.16%**（≤1.0%）✓。
- 条件备注：上方为安静窗口的最终读数；此前与另一项目并行构建（总 CPU 38–100%）时的
  三轮读数为 380/377/428 ms（中位 380 ms），同样在预算内。
- 相对第十轮（first-frame 324–359 ms / RSS 76.2–76.7 MB）首帧与内存均下降约 13–48 ms / 8.7 MB；
  工具卡阴影、Logo 资产与统一状态栏未造成可测回退。
- 同机 Argus 相对对照仍无法取得（Argus 使用单实例与 window-probe 驱动），
  以绝对门槛 + 第十轮基线验收，与第十轮口径一致。

## 6. 差异登记

- DIFF-11-01：YAML 统计 chip / 错误行列 chip 缺解析统计来源（视图层不重复解析）。
- DIFF-11-02：WebP 质量不可调（`image` 0.25 WebP 编码器仅 VP8L 无损）；Tauri 侧 canvas
  可调，属实现能力差异，控件已隐藏而非假装生效。
- DIFF-11-03：Tooltip 与菜单互斥未实现（组件库无菜单全局态）。
- DIFF-11-04：UIAutomation 完整树无自动化验证。
- 工具卡 hover 上浮/渐变光晕未做（GPUI 无 CSS transition / radial-gradient；保持 Argus
  「hover 填充不位移」语义，仅阴影与边框变化）。
- 欢迎页/区块标题的 `tracking-wider` 无法表达（GPUI TextStyle 无字距）；英文大写已按语言转换。
- 关于页/设置页少量 1–2px 内边距差异（26px 关闭按钮 vs 28px）。
