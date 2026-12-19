# 第十五轮验收（全量 1:1 终验：壳层/页面/搜索 + 动效 + 性能，2026-12-10）

> 输入：`26-round15-completion-plan.md` 与两轮只读审计（Tauri UI 対照 25 项、Argus 工程对照 16 项）。
> 口径不变：布局/交互以 Qraft Tauri+React 为唯一基准；组件工艺与性能以 Argus 为工程基准。
> 证据：`evidence/r15-*`（截图仅本地留存，未入库）。

## 1. 关闭项

| # | 审计项 | 交付 |
| - | ------ | ---- |
| S1 | Mica 结构层 | 根表面 / 标题栏 / 侧栏 / 历史页按 `layer-base`（亮 85% / 暗 72%）叠在 Mica 上，与 Tauri `*-layer` token 同口径 |
| S2 | Toast | 356px 双行卡片（标题 14 semibold + 描述 14 muted）、左侧 4px 类型色条、20px 图标、shadow-lg、圆角 12/padding 16、停留 4s；悬停暂停保留 |
| S3 | 工具主区 | 移除非编辑器工具的 8px 外卡片，只保留 `px-3 pt-2 pb-3` 留白，工具自身负责卡片（与 Tauri ToolPanel 一致） |
| S4 | 弹层表面 | 设置/关于 `bg-background + shadow-2xl`；命令面板/搜索 `shadow-lg`；搜索改 `bg-background` |
| S5 | 标题条与导航 | 设置/关于标题条 `bg-muted/30`；左导航未选中项 muted、hover 转 foreground |
| S6 | 命名风格 | 裸 Checkbox 两列网格 + 单一分隔列表容器（去掉逐行描边卡） |
| S7 | 字体预览 | UI 字体卡（18px 英文/中文 + 14px 字数字）与 mono 卡（SQL/TS 示例 + 数字小写）分开 |
| S8 | 通用设置 | 通用卡标题去图标；输入/下拉恢复常规高度；Reset 只还原表单，Save 才持久化 `confirm_on_clear` |
| S9 | 变更徽标 | feature=primary 实底、fix=destructive 实底、refactor=secondary、chore=outline；日期改 outline 徽标 |
| S10 | 开源组件 | 前端 / Rust 双页签（`TabsList` 同形）+ 可展开行（版本 outline 徽标、许可证 secondary 徽标、仓库/主页链接） |
| S11 | 侧栏 | 所有工具改 Home 图标；收藏/搜索结果深度 0（10px），分类子项 28px；分类/条目图标继承前景色；折叠栏 Menu 图标 + 分隔线；收藏上/下移首尾禁用 |
| S12 | 搜索目录 | 侧栏/命令面板搜索覆盖完整目录（含设置/扩展页），special 条目路由到页面 |
| S13 | 面板初始选中 | 命令面板打开后无高亮；首次 ↓ 选首项、↑ 选末项，Enter 在未选中时不动作 |
| S14 | 类别尾标 | 命令面板类别改 muted 圆角徽标 |
| S15 | 欢迎 KPI | 改 `grid` 2/4 列，消除 flex-wrap 的 3+1 换行（截图 `r15-new-welcome.png`） |
| S16 | 标题栏 | File 菜单新建/打开/打开文件夹补图标；Save All 仅在存在未保存标签时可用；工具名 hover 变前景色 + 描述 tooltip |
| S17 | 扩展页 | 内置扩展卡补 `shadow-card`，页头图标继承前景色 |
| S18 | 键盘可达性 | 侧栏（汉堡、折叠栏、分类、工具、底部入口）与设置/关于导航成为 Tab 停靠点，焦点环为 2px primary 描边（不填充透明行）；Enter/Space 激活，设置/关于内 ↑/↓ 在导航项间移动；历史列表 ↑/↓ 选择 + Enter 打开、选中行高亮 |
| I1 | 搜索打开 | 搜索结果只打开工具/页面，不再把查询词灌进工具 |
| I2 | 文本命中 | 结果行按查询做橙色内联高亮（半透明 24° 橙黄，nowrap 裁剪） |
| I3 | 模糊搜索 | 移植 Tauri `fuzzyScore`（子串最高档 + 子序列连续/词首/起始奖励 + 长度惩罚），同分稳定；`jsf` 命中 JSON 格式化器 |
| I4 | 复制反馈 | 新增 App 级 Toast 总线，70 处工具剪贴板写入统一走 `copy`：写剪贴板 + 「已复制到剪贴板」Toast（>80 字符截断预览） |
| I6 | 卡片光晕 | 左上角 120×80 模糊椭圆（外扩一圈、随 hover 淡入），近似 `radial-gradient(120px 80px at 10% 0%)` 的角落衰减 |
| I7 | 激活重检剪贴板 | 接通 `Context::observe_window_activation`：窗口重新激活时重跑智能检测并重显关闭过的建议条（Tauri 同语义） |
| I8 | 自动更新安装 | latest.json 提供 url + minisign 签名时显示「立即更新」：下载到临时文件 → 用 Tauri 同一把公钥验签 → 静默运行 NSIS 安装器并退出；无签名退回手动下载，验签失败绝不执行 | 
| I9 | WebP 有损 | 图片转换器改用 `image-webp` 的 VP8 有损编码，质量滑杆对 WebP 生效；提示文案与 Tauri 对齐 |
| S19 | 滚动条主题 | `--scrollbar-slider-{bg,hover,active}` 映射到 gpui-base `ScrollbarTheme`，滑轨/悬停/拖动色与 Tauri 一致 |

## 2. 性能与资源

| 项 | 结果 |
| --- | ---- |
| release 最终 3 轮 first-frame | 299 / 307 / 293 ms，中位 **299 ms**（≤550 ms 目标） |
| external（进程→窗口可见） | 395 / 266 / 260 ms |
| RSS | 77.4–77.5 MB（≤100 MB） |
| 可见窗口空闲 CPU | 0.16% / 0.16% / 0.00%（≤1% 目标） |
| 帧追踪 | 空闲时无后台 notify；最小化 10s 内 0 行 `qraft-region`、0% CPU |
| 计时器收口 | 时间戳横幅 / TOTP 倒计时随工具切走暂停（`ToolView::set_active`），切回恢复；避免隐藏工具每秒唤醒前台循环 |

> 说明：调试期间（两个只读审计代理同时跑满 CPU）曾观察到 7–8% 的可见窗口空闲读数；帧追踪显示那是系统负载下合成器触发的整窗重绘
> （高 DPI 2712×1928 光栅），应用侧无任何轮询。负载撤离后最终三轮回到 0–0.16%，最小化时 0% 且零重绘。

## 3. 仍存边界（书面登记）

| 项 | 说明 | 原因 |
| -- | ---- | ---- |
| 卡片光晕 | 模糊椭圆近似，非真正径向渐变着色器；无 transition（悬停瞬间终态） | GPUI 无径向渐变与 CSS transition |
| UIAutomation 全树 | 维持 DIFF-11-04 | AccessKit 全树需 GPUI 框架层补全，非应用代码可独立关闭 |
| CAP-01..04 | PDF / Office / Markdown / Monaco 高级能力 | 既定范围 |

## 4. 门禁（本地 = CI 等价）

| 项 | 结果 |
| --- | ---- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| workspace `cargo clippy --all-targets -- -D warnings` | 通过（仅既有 manifest 未用依赖提示） |
| `cargo test -p qraft-gpui` | **481 passed / 0 failed**（第十四轮 470，新增 11：模糊搜索/初始选中/special 路由/复制 Toast/Tab 焦点/设置键盘/历史选择/WebP 有损/更新验签×2/更新卡） |
| `cargo test -p qraft -p qraft-core -p qraft-runtime --locked` | 根包 114、core 261、runtime 83，全绿 |
| `pnpm exec prettier --check "apps/desktop-tauri/src/**/*.{ts,tsx,css}"` | 通过 |
| `pnpm lint` | 0 error / 159 既有 warning |
| `pnpm typecheck` / `pnpm test` | 通过；190 文件 / **2217 用例** |
| 生成物 `--check`（theme/i18n/catalog/about/search/regex） | 全部一致（i18n 2274 keys） |
| `check-gpui-tools` / `check-gpui-ledger --strict` | 43/43；1267 行通过 |
| 43 工具 release 冒烟 | `TOTAL 43 FAIL 0` ×2（新二进制） |
| 便携包 | `dist/gpui-portable-v0.3.8.zip` 19.6 MB |

## 5. 提交

| 提交 | 内容 |
| ---- | ---- |
| `32e18e9` | 第十五轮计划与审计基线 |
| `187c40f` | 壳层/页面/搜索 1:1 收口（Mica/KPI/弹层/关于/模糊搜索/复制 Toast/计时器暂停） |
| `fc9e71c` | Mica 不可用时结构层回退不透明 |
| `8938d93` | 键盘焦点/方向键、激活重检剪贴板、椭圆光晕 |
| `809ffa5` | House 图标修正与剪贴板诊断钩子 |
| 本轮收尾提交 | 验签自动安装、WebP 有损、滚动条主题、验收记录、账本与便携包 |
