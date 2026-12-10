# 第十六轮完成计划（三路审计驱动的 1:1 收口：壳层 / 工具 / Argus 工程范式）

> 基线：`main` @ `4a98e55`（481 GPUI 测试全绿、43/43 工具冒烟、台账 1267 行严格通过）。
> 输入：2026-12-10 三路只读审计（Tauri 壳层 25 项、43 工具 27 项、Argus 工程范式 20 项）+ 实测截图。
> 口径不变：布局/交互以 Qraft Tauri+React 为唯一基准；组件工艺与性能以 Argus 为工程基准。
> 交付形态：`main` 分支上可运行代码，每阶段一笔提交。

## 0. 本轮真实差距（P1 汇总）

### 0.1 壳层 / 页面（`29-round16` 审计 A）

| # | 差距 | 基准 | 现状 |
| - | ---- | ---- | ---- |
| S1 | 搜索命中高亮忽略大小写/整词/正则选项 | `SearchDialog.tsx:87-118,359` 用 `compileMatcher(query, options)` | `search_dialog.rs:575-628` 只做小写子串 |
| S2 | 全部替换无反馈、按钮恒可用 | `SearchDialog.tsx:259-285,506-517` toast 计数 + disabled | `shell.rs:2559-2615` 无 toast；`search_dialog.rs:189-195` 恒可用 |
| S3 | 折叠侧栏激活指示条与行底色同色（不可见） | `Sidebar.tsx:272-281` primary 渐变条 | `sidebar.rs` 原 `.bg(hover)` |
| S4 | 更新流程为内联卡片，无进度条，检查按钮不 disabled | `UpdateSection.tsx:24-36,48-108` 模态 + Progress | `about.rs:604-618` 内联卡 + 纯文本 |
| S5 | 快捷键录制行形态不符（28px/12px/常驻清空钮） | `SettingsPanel.tsx:722-760` 36px/14px/mono/按需清空 | `settings.rs:1238-1291` |
| S6 | 字号/字重档位为分段胶囊 | `SettingsPanel.tsx:448-486` 五个等宽描边按钮 | `settings.rs:1475+` |
| S7 | 折叠栏按钮无 tooltip/aria；激活行无 medium/inset ring | `Sidebar.tsx:256-281` | `sidebar.rs` |
| S8 | 标题栏工具名与 popout 间距/截断/左对齐 | `Titlebar.tsx:73-100`、`PopoutApp.tsx:129-140` | `titlebar.rs` |
| S9 | 设置/关于重开保留上次分区 | `App.tsx:547-562` keyed 重挂载 | `shell.rs:3420-3432` |
| S10 | 工具栏菜单快捷键为行内文本 | `ToolMenuBar.tsx:58,74` 右对齐 shortcut | `titlebar.rs:252-259` |
| S11 | 命令面板行高/字号/图标；检测行缺图标与类别徽标 | `CommandPalette.tsx:52-67,120-159` | `overlays.rs:252-467` |
| S12 | 侧栏搜索结果对设置/扩展页仍可收藏/弹窗 | `Sidebar.tsx:182-188` special 无菜单 | `sidebar.rs:198-211,780-830` |
| S13 | 扩展页/关于信息表排版与参考差 1–2px/字重 | `ExtensionsPage.tsx:41-64`、`AboutDialog.tsx:803-878` | `extensions.rs`、`about.rs` |
| S14 | 搜索面板表面色/圆角、输入高度、替换栏与分组头样式 | `command.tsx:320-405`、`dialog.tsx:44` | `search_dialog.rs` |

### 0.2 工具（审计 B）

| # | 差距 | 基准 | 现状 |
| - | ---- | ---- | ---- |
| T1 | 图片转换器 WebP 无质量滑杆 | `ImageConverter.tsx:393-416` 非 PNG 全部显示 | `image_converter.rs:90-92,1182` 仅 JPEG |
| T2 | JSON 树默认全展开、无展开/折叠全部与容器计数 | `JsonTreeView.tsx:281-328` 前两级展开 + 工具栏 | `json_formatter.rs:492-493,3802-3880` |
| T3 | 共享配置空 section 多出「配置」标题栏 | `config-card.tsx:47-79` 空标题不渲染头部 | `tools/config.rs:25-68` 恒渲染 |
| T4 | TOML 语法错误无行/列跳转 | `TomlFormatter.tsx:152-176,284-296` | `toml_formatter.rs:122-128` |
| T5 | JSON 输入右键菜单缺 JSON 动作 | `JsonFormatter.tsx:1314-1352` | `json_formatter.rs:2790` 无菜单 |
| T6 | JSON 非 JSON 输入不提示识别格式；缺失 10MB 预检；树无效输出误标空 | `JsonFormatter.tsx:200-207,748-766,2202-2220` | `json_formatter.rs:1015-1090,2787-2812,3809-3821` |
| T7 | JSON 树行无复制路径/值；统计缺顶层键 | `JsonTreeView.tsx:98-145`、`JsonFormatter.tsx:424-429` | `json_formatter.rs:3838-3878,245-281` |
| T8 | JSON Repair 非 JSON 输入错误不区分；JMESPath 永久禁用 | `JsonFormatter.tsx:859-870,347-390` | `json_formatter.rs:1160-1188,2107-2136` |
| T9 | 时间戳结果头缺 meta；本地时区缺 IANA 名 | `TimestampConverter.tsx:346-353,81-90` | `timestamp_converter.rs:478-503,170-173` |
| T10 | 子网每行复制带标签；拆分前缀无 `/` | `Ipv4SubnetCalculator.tsx:193-196,161-166` | `ipv4_subnet.rs:331-359,97-99` |
| T11 | 进制位宽/占位符、HTML 转义档、Lorem 粒度、TOML 缩进为原始标识符 | 对应 Tauri 文案 key | 各工具 select |
| T12 | AES 错误口令显示通用错误 | `AesCrypto.tsx:55-61` | `aes_crypto.rs:118-123` |
| T13 | 二维码非图片拖入报解码错误 | `QrcodeTool.tsx:126-130` | `qrcode_tool.rs:439-491` |
| T14 | Base64 执行无 loading 态；PNG 等拖放区无 drag-over 反馈 | `Base64Codec.tsx:840-848`、`PngCompressor.tsx:254-262` | `base64_codec.rs:1013-1026`、`png_compressor.rs:765-771` |
| T15 | 图片背景色无取色器；正则删除无确认；cron 描述回退 custom | 对应参考实现 | 各工具 |

### 0.3 Argus 工程范式（审计 C）

| # | 差距 | Argus | 现状 |
| - | ---- | ----- | ---- |
| A1 | 全应用无滚动条 | `frontend/scrollbar.rs` 自绘并挂 `ScrollHandle` | 仅主题变量，无 `Scrollbar` 实例 |
| A2 | 全局搜索每次渲染 3 次全量复制编辑器缓冲 + UI 线程扫描、无防抖 | `docs/architecture/frontend.md:65,136` | `shell.rs:2462-2527`、`search_dialog.rs:30-50` |
| A3 | 图片工具读/解码/缩放/编码在 UI 线程 | `AGENTS.md:54` | `image_converter.rs:380-500` 等 |
| A4 | 侧栏状态变化重建整窗（无 Navigation 区域） | `frontend/regions.rs:12-31` | `regions.rs` 仅 4 个区域 |
| A5 | 系统「减少动画」从未读取 | `shell.rs:216-227` SPI 查询 + `set_reduce_motion` | `cx.reduce_motion()` 恒 false |
| A6 | 窗口位置按系统 DPI 还原，混合 DPI/拔显示器会超出屏幕 | `window_state.rs:27-68` 原生放置 | `state/window_state.rs:86-108` |
| A7 | 单实例按标题查找 + `SW_RESTORE` 会取消最大化、置前常被拒 | `instance.rs:132-277` 消息窗口 + AllowSetForegroundWindow | `single_instance.rs:51-62` |
| A8 | 浮层非模态：背后全局快捷键仍生效、Tab 逃出 | `frontend/backend.rs:1520-1560` | `shell.rs:3937+` 仅判 popout |
| A9 | 列表选中项不滚动到可见；Ctrl+H 后焦点在搜索框 | `menus.rs:593-602`、`tables/body.rs:517-537` | `shell.rs:3563-3583`、`history.rs` |
| A10 | 显式暗色调色板不改 Mica 暗色 | `shell.rs:310-327` DWM 属性 | `platform.rs` 仅创建时选择 |
| A11 | 工具视图无上限、图片缓冲不释放 | `process_icons.rs` 有界缓存 | `shell.rs:479,1419-1432` |
| A12 | IME 合成期间全局键/浮层捕获无守卫 | `type_search.rs:93-216` | 无 composition 检查 |
| A13 | 打开工具/关浮层把焦点固定到侧栏搜索框 | `dialogs/frame.rs:320-330` | `shell.rs:1608-1650,3464` |
| A14 | 首次设置同步枚举系统字体 | `system_fonts.rs:9-12` | `shell.rs:3435-3453` |
| A15 | 偏好每次同步写盘 | `prefs.rs:103-127` 后台写 | `state/prefs.rs:160-172` |
| A16 | 最小化/后台仍轮询剪贴板与文件队列 | `frontend.rs:758-790` | `shell.rs:1749-1835` |
| A17 | 无页面切换/导航指示动效 | `widgets.rs:1812-1853` | 状态直切 |
| A18 | Toast 队列无上限 | `toasts.rs:126-146` 4 条 | `shell.rs:1915-1938` |
| A19 | 裁剪文本无省略号/tooltip | `tips.rs:21-29` | `sidebar.rs:860-866` 等 |
| A20 | 六套字节格式化函数口径不一 | `argus-view-logic::units` | 6 处独立实现 |

## 1. 阶段与交付标准

| 阶段 | 任务 | 交付标准 | 时间节点 |
| ---- | ---- | -------- | -------- |
| P0 | 计划与基线入库（本文件 + `r16-*` 截图） | 计划提交；481 测试基线 | T+0.5h |
| P1 | 壳层/侧栏/标题栏/设置：S3、S5–S13、T3 | 截图对照；`cargo test -p qraft-gpui` 绿 | T+3h |
| P2 | 搜索：S1、S2、S14 + A2 防抖/缓存 + A9 选中滚动 | 新增搜索高亮与替换反馈用例；输入不卡帧 | T+5h |
| P3 | 模态/焦点/动效：A5、A8、A12、A13、A17、A18、A19 | 浮层打开时背后快捷键不响应；IME 守卫；Toast 上限 | T+7h |
| P4 | 平台：A1 滚动条、A4 Navigation 区域、A6 窗口放置、A7 单实例激活、A10 Mica 暗色 | 真机窗口行为核对；帧追踪只重绘 Navigation | T+9h |
| P5 | 工具：T1、T2、T4–T15 + A3 图片后台化、A11 缓存上限 | 43 工具主路径回归；大图滑动不卡 | T+11h |
| P6 | 性能与资源：A14 字体异步、A15 偏好异步写、A16 隐藏降频、A20 字节格式统一 | 首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1% | T+12h |
| P7 | 门禁与交付：fmt/clippy/GPUI+workspace 测试/vitest/lint/typecheck/prettier/codegen/ledger/43 冒烟×2/便携包/验收文档 | 全部退出码 0；`TOTAL 43 FAIL 0` ×2 | T+14h |

## 2. 验收 Oracle（客观可检查）

1. `cargo fmt --all -- --check`、`cargo clippy -p qraft-gpui --all-targets -- -D warnings` 退出码 0。
2. `cargo test -p qraft-gpui` 全绿（≥481，新增用例计入）。
3. `cargo test -p qraft -p qraft-core -p qraft-runtime --locked` 全绿。
4. `node scripts/check-gpui-ledger.mjs --strict` 通过；`node scripts/check-gpui-tools.mjs` 43/43。
5. 生成物 `--check`（theme/i18n/catalog/about/search/regex）全部一致。
6. `pnpm test`（2217 用例）、`pnpm lint` 0 error、`pnpm typecheck`、prettier `--check` 通过。
7. release 重建后 `gpui-smoke.ps1` 两轮 `TOTAL 43 FAIL 0`。
8. `gpui-perf.ps1 -Rounds 3`（系统空闲）：first-frame ≤550ms、RSS ≤100MB、idle CPU ≤1%。
9. `dist/gpui-portable-v0.3.8.zip` 重新打包。
10. `29-round16-verification.md` + `.goal-loop-ledger.md` 记录本轮证据；按阶段提交。

## 3. 边界（本轮不做或维持既定决策）

- CAP-01..04（PDF / Office / Markdown / Monaco 高级能力）维持既定范围。
- UIAutomation 全树维持 DIFF-11-04（框架层能力）。
- cron 自然语言描述不重写完整 cronstrue（保留现有语法覆盖，`desc_custom` 作为边界）。
- 页面切换动效采用与 Argus 同级的 250ms 位移，不引入逐帧布局回流；减少动效时直接落终态。
- 截图证据只留本地，`evidence/` 只提交文字记录。
