# GPUI 第 66 轮：端到端三阶段交付计划（2026-12-24）

> 目标：在 `apps/desktop-gpui` 按「功能对齐 → UI 优化 → 性能优化」三阶段完成与 Tauri 参考壳的新一轮
> 功能/交互对齐、UI 缺陷修复与性能收口，每个阶段提交、合并 `main` 并推送 `origin/main`，保持主分支
> 始终可运行；最终以 release 产物、冒烟/性能/可访问性/视觉证据交付。
>
> Oracle：`cargo fmt --all -- --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --locked` 全绿；
> `node scripts/check-gpui-parity.mjs --release`、`check-gpui-i18n.mjs`、`check-gpui-capability-ledger.mjs`
> 通过；release 重建 + 资产/预算校验 + 冒烟 ×2 + perf 3 轮 + 长会话 3 轮 + UIA 走查有实测证据。

## 0. 基线核对（已完成）

| 项 | 结果 |
| --- | --- |
| 主分支 | `git pull --ff-only` 已到最新 `83edfeb`（含 NSH 第 66 轮 Phase 2）；远端 3 个 feature 分支（`mobile-cmp-v1.7` / `rune-round52-parity-exceed` / `rune-round59-fullscore`）均已合入 `main`，无待合并提交 |
| gpui / gpui-kit 版本 | crates.io 最新：`gpui-kit 1.1.0`（2026-12-21）、`gpui 0.3.0`（2026-12-09），无更新预发布；`gpui-kit` GitHub `main` 最新提交 `0bcd7f8`（2026-12-23）仅清依赖 advisory，`crates/kit/Cargo.toml` 仍为 1.1.0，无更新发布版本。当前锁 `gpui-kit = "=1.1.0"` / `gpui 0.3.0` 即最新发布版 |
| 基线测试 | `cargo test --locked`：**697 passed / 0 failed**；`clippy --all-targets -- -D warnings` 通过 |
| 基线门禁 | parity **20/20**、i18n zh/en 2354 一致、能力台账 46/46（102 已实现 / 4 降级 / 0 砍掉 = 3.8%） |
| 差距审计 | 壳层 15 条 + 工具 10 条（只读对照 Tauri 源码，已排除第 65 轮已修项与已登记降级）；另实测复现 debug 版 AccessKit 重复节点断言崩溃 |

## 1. 阶段一 · 功能对齐（功能第一）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| F1.1 欢迎页可访问性/焦点 ID 去重 | 欢迎页「最近 / 收藏 / 所有工具」三区共用 `tool-card-{id}`，最近/收藏工具与「所有工具」重复渲染 → 同一全局 ElementId 重复，debug 版在窗口激活（AccessKit 激活）时触发 `Duplicate a11y node id` panic，release 版静默丢节点；卡片 ID/焦点键按分区加前缀（`tool-card-recent-*` / `tool-card-favorite-*`，所有工具保持原 ID） | 新增回归：带最近/收藏的欢迎页在 `simulate_accessibility_activation` 后绘制不 panic 且 a11y 树含两份节点；`tool_card_is_reachable_with_tab` 等既有测试不回归 | 25 min |
| F1.2 配置归一化保留禁用态 | `normalize_user_config` 不再把空快捷键填回默认（空串 = Tauri 的禁用语义）、不再把 `max_history = 0` 改写为 100（0 = 不限制）；只修补旧数据的空语言/accent/字号等 | 新增单测：`max_history=0` 往返保持 0、清空快捷键保存重载后仍为空；既有配置测试不回归 | 20 min |
| F1.3 启动语言以共享 config 为准 | 初始化 `Lang` 改为 `config.general.language`（空则回退 prefs），与设置页下拉初始索引和 Tauri 共享契约一致，避免 Tauri 改英文后 GPUI 首启中文/下拉英文 | 新增单测：config.general.language=en-US + prefs zh 时首启为英文；既有语言切换测试不回归 | 15 min |
| F1.4 快捷键录制 Esc/Tab | 设置面板捕获阶段在录制态优先处理：Esc 取消录制不再关闭设置面板，Tab 可录入为组合键；非录制态保持 Esc 关闭、Tab 走焦点 | 新增 UI 回归：录制中按 Esc 面板仍在且录制取消；录制中按 Tab 写入 `Tab` 绑定 | 20 min |
| F1.5 剪贴板智能检测开关收口 | 关闭智能检测时显式刷新 Content 区域（建议条立即消失）；轮询只在启用时存在；启动/激活各读一次，关闭后零剪贴板读取 | 新增/更新回归：关闭后建议条不可见；关闭态不启动轮询；开启态首次读取仍展示 | 20 min |
| F1.6 搜索替换查询 trim | `replace_global_in_file` / `replace_global` 与搜索结果一致地 trim 查询（仅做匹配模式，不裁剪替换文本） | 新增单测：查询 `" foo "` 能替换 `foo` 并计数正确 | 10 min |
| F1.7 编辑器显示设置传播 | 全局显示项变化时推送给所有已缓存/当前 TextEditor 视图（含 `wordWrap` / `tabSize` / `insertSpaces` 与 4 个开关），不依赖当前工具恰为编辑器；新建视图读取最新全局值 | 新增回归：设置 wordWrap=off/tabSize=4 后已有编辑器 Tab 与新开 Tab 生效 | 25 min |
| F1.8 公钥解码完整展示与逐项复制 | RSA 模数 / EC 点 / Ed25519 原始串不再按 64 字符截断；字段行提供独立复制按钮（mono 值可复制），完整值仍进入综合报告 | 新增 UI/单测：长模数完整可见（无 `…`）且复制按钮复制完整十六进制 | 20 min |
| F1.9 JSON 树内容推断标签 | 移植 Tauri `json-infer` 规则（http(s) URL / #RGB[A] / #RRGGBB[AA] / ISO 日期时间）：字符串叶子行尾 chip（颜色色块）、点击 chip 复制原值；复用未用文案 | 新增单测覆盖 URL/颜色/日期/误报样例 + UI 回归 chip 渲染/点击复制 | 25 min |
| F1.10 正则命名分组与解释树折叠 | 匹配卡片展示命名捕获组（`named_groups`）；解释树节点可折叠/展开（默认展开，点击箭头切换）并保持既有缩进/换行 | 新增回归：命名分组标签与值展示；折叠后子节点隐藏、再次展开恢复 | 30 min |
| F1.11 Markdown 预览增强 | 图片语法 `=WxH` 解析并在预览按宽高渲染（上限约束）；代码块标题栏复制按钮；http(s) 链接点击外部打开、`#anchor` 链接跳转标题 | 新增单测/UI 回归：`=300x200` 尺寸生效、代码块复制、链接解析 | 35 min |
| F1.12 文本比较内联折叠 | 内联模式提供「折叠未变更区域」开关（复用 `tools.text_compare.inline_fold`），折叠时长等块收敛为上下文行 + 可展开；不影响并排模式与统计 | 新增单测：长 equal 块折叠/展开行数断言 + 既有比较测试不回归 | 25 min |
| F1.13 文件路由与编辑器细节 | `.mdx` 归入 Markdown 编辑器；文本编辑器标题栏 View 菜单补 per-tab 自动换行开关（复用 `chrome.editor_menu.word_wrap`） | 新增单测/回归：`.mdx` 路由；视图菜单切换后 Tab 持久化 word_wrap | 20 min |

阶段一门禁：fmt / clippy / `cargo test --locked` ×2 / parity / i18n / ledger；提交 → 合并 `main` → 推送。

## 2. 阶段二 · UI 优化（保持 Linear 设计语言）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| U2.1 字号档位真正生效 | 当前 539 处绝对 `text_size(px(N))` 让 5 档字号设置几乎无效；把数值字号统一转为 rem 基准（`rems(N/15)`，标准档像素值不变），由 `window.rem_size = 15 × scale` 驱动整壳文本随小/标准/大/特大/超大缩放（动态编辑器字号等保留绝对像素） | 定向单测：改档位后 shell 文本 rem 变化；截图/目检 960×640 + 1200×800 的小/标准/超大不裁切；`cargo test` 全绿 | 40 min |
| U2.2 UI 字体族应用与默认重置 | 根表面文本样式应用 `theme.font_family`（侧栏/欢迎/设置/工具标签跟随设置）；选择「默认 UI/代码字体」重置为启动默认族，不再残留上一选择 | 新增单测：设置自定义族后根样式/主题生效；选默认后回退 `.SystemUIFont` 默认族 | 25 min |
| U2.3 设置/欢迎/工具视觉走查与修复 | 1200×800 + 960×640 浅/暗色走查欢迎、设置（通用/字体/工具/快捷键）、关于、JSON、正则、Markdown、PDF、文本比较；修复发现的对齐/溢出/空态瑕疵 | 截图矩阵非空且目检通过；相关无头回归 | 40 min |
| U2.4 字体与缩放下的布局校验 | 在超大字号档与默认档抽查主布局（欢迎网格列宽、侧栏、工具工具栏、设置行），修复换行/裁切 | 定向截图对比；`cargo test` 全绿 | 20 min |

阶段二门禁：同上 + 截图矩阵证据；提交 → 合并 `main` → 推送。

## 3. 阶段三 · 性能优化（动效/视觉/交互/运行时）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P3.1 剪贴板轮询去除 | 智能检测由 1.5s 后台轮询改为激活/首次读取（F1.5），空闲前台唤醒次数下降且行为对齐 Tauri | 空闲 CPU 与启动后线程唤醒检查；长会话/性能脚本不回归 | 20 min |
| P3.2 悬停/重绘热路径 | 欢迎页悬停动画 16ms 刷新 Content 区域时重建 46 张卡片与焦点句柄；缓存 row focus 句柄/卡片派生数据（如可测），减少每帧分配；复核 JSON 树/Base64 渲染缓存不回退 | 定向微测/代码路径确认；perf 读数不劣于基线；全量测试绿 | 35 min |
| P3.3 生产构建与全量验证 | release 重建（`cargo build --release --bin qraft-gpui`）；便携 zip + Windows Setup + SBOM + SHA256SUMS；`check-gpui-budgets --strict`、`check-gpui-release-assets`；冒烟 46 工具 ×2；`gpui-perf.ps1` 3 轮；长会话 3 轮；UIA 走查（含最近/收藏种子）；视觉矩阵 | 冒烟 FAIL 0 ×2；perf 过预算；长会话稳态增长 ≤20%；UIA 0 未命名且无重复节点；资产/预算校验通过 | 60 min |
| P3.4 文档与账本收口 | `prd/gpui-migration/81-round66-verification.md`、`.goal-loop-ledger.md` 第 66 轮行；如有能力变化同步台账/parity/README | 门禁全绿；提交并推送 `origin/main` | 20 min |

阶段三门禁：fmt / clippy / 全量测试 ×2 / parity / i18n / ledger / budgets / assets / 冒烟 / 性能 / 长会话 / UIA；
提交 → 合并 `main` → 推送。

## 4. 边界声明（不伪装完成）

- 本轮不解决（架构/工作量大、超出本轮范围，保持如实登记）：全工具语言切换保留状态（需要 34 个工具视图补齐占位符/缓存文案 relocalize）、全局搜索工具区块锚点滚动、Markdown 打印/PDF、编辑器 Markdown 分屏预览与可编辑文件比较、Markdown 脚注/图片灯箱、完整 WYSIWYG、外部 LSP、加密 PDF、
  Base64 音视频内嵌播放、非 Windows 视频转 GIF。
- 外部 gate 仍 BLOCKED：NVDA 真机、Microsoft 拼音真机组合输入走查、Windows Authenticode、macOS 公证、
  非 Windows 真机发布资产（`check-three-shell-external.mjs` 登记 13 项）。
