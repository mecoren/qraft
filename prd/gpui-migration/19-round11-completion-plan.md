# 第十一轮「P2 清零 + P3 收口」实施计划

> 口径（沿用第十轮）：布局 / 页面 / 功能以 Qraft Tauri+React 为准；组件工艺、
> 动效与运行时性能以本地 Argus 为工程基准。PDF / Office / Markdown 与 Monaco
> 高级编辑能力维持 CAP-01..04，不在本轮范围。
>
> 输入：`17-round10-parity-rebaseline.md` §3 的 P2 登记（壳层 8 项、工具 30 项）
> 与 §3 P3 后续项；`18-round10-verification.md` 的门禁基线。

## 0. 目标与完成条件（Oracle）

**目标**：把第十轮登记的 P2 全部关闭（能修则修、不能修给出书面理由并降级为
CAP 条目），并落地 Argus 基准的 P3 工程项，交付一个可直接运行、43 工具冒烟
全过的 GPUI 原生壳。

**完成条件（可客观检查）**：

1. `cd apps/desktop-tauri/src-tauri && cargo fmt --all -- --check` 退出码 0。
2. `cd apps/desktop-tauri/src-tauri && cargo clippy -p qraft-gpui --all-targets -- -D warnings` 退出码 0；
   workspace `cargo clippy --all-targets -- -D warnings` 退出码 0。
3. `cd apps/desktop-tauri/src-tauri && cargo test -p qraft-gpui` 全绿；`cargo test`（根包 + core + runtime）全绿。
4. `pnpm prettier --check`、`pnpm lint`、`pnpm typecheck`、`pnpm test`（全量）全绿。
5. `node scripts/gen-gpui-i18n.mjs --check`、`check-gpui-tools` 43/43、
   `check-gpui-ledger --strict` 通过。
6. `scripts/gpui-smoke.ps1` release 冒烟 `TOTAL 43 FAIL 0` 连续两轮。
7. `scripts/gpui-perf.ps1` 首帧中位数 ≤ 550 ms、RSS ≤ 100 MB、空闲 CPU ≤ 1.0%。
8. 文档：本计划 + `20-round11-verification.md`（含 P2 逐项结果与证据）；
   `01-ui-parity-inventory.md` 状态同步。

## 1. 阶段拆解与时间节点

时间以本轮开工为 T+0，节点是**检查点**（未达到不进入下一阶段）；每个阶段
结束提交一次 Conventional Commit 并直接落在 main。

| 阶段 | 时间节点 | 交付物 | 验收标准 |
| ---- | -------- | ------ | -------- |
| P0 审计与基线 | T+0 – T+0.5h | 三组只读审计结论；本计划；基线门禁跑通 | 43 工具目录、P2 逐项证据齐全；`cargo check -p qraft-gpui` 通过 |
| P1 壳层与页面 | T+0.5 – T+2.5h | 标题栏 Logo、侧栏搜索、欢迎页、历史页、设置/关于、浮层、剪贴板条、命令面板 | 8 项 P2 全关；壳层单测更新并通过 |
| P2 工具批次 A | T+2.5 – T+5.5h | base64/public_key/jwt/regex/xsd/json_formatter/json_minifier/sql/xml/yaml/lorem | 10 项 P2 全关；相关单测 + 43 工具冒烟子集通过 |
| P3 工具批次 B | T+5.5 – T+8.5h | password/uuid/ulid/otp/color_blindness/image_converter/png/image_metadata/video_to_gif/color_converter/list_comparer/folder_analyzer/text_editor/cron/number_base | 14 项 P2 全关；同上 |
| P4 P3 工程项 | T+8.5 – T+10.5h | 表格文本缓存、菜单键盘焦点核验、Tooltip 互斥、a11y 文本上报、动效常量 | `cargo test -p qraft-gpui` 全绿；无 clippy 警告；性能读数不退化 |
| P5 门禁与交付 | T+10.5 – T+13h | 全量门禁、冒烟 ×2、性能、验收文档、便携包 | §0 的 8 条 Oracle 全部满足 |

## 2. P1 壳层与页面（8 项）

1. **应用 Logo 资产**：新增 `apps/desktop-gpui/src/assets.rs` 自定义
   `AssetSource`（内嵌 `assets/logo.svg`，其余委托 gpui-kit `AllAssets`），
   入口 `with_assets(QraftAssets)`；标题栏左段与欢迎页 Hero 改用 `brand/logo.svg`，
   移除通用 `code-xml`。
2. **侧栏搜索**：`Input` 增加前置 `search` 图标（14px，`prefix`），高度对齐
   Tauri `h-8`，行高/内边距复核。
3. **欢迎页**：Hero 去图标底瓦片、`py-6`；KPI 卡补 `shadow-card`、数值用
   `--kpi-accent`、标签大写 tracking；区块标题 `mt-7 / first:mt-0 / mb-3`；
   分类组标题 13px + 计数 tabular；反馈栏 `shadow-card`。
4. **历史页**：显示 raw toolId（mono）+ 独立 muted 时间 span；摘要 mono；
   header padding 对齐 Tauri。
5. **设置页**：header 48px、左栏 208px、内容 p-24、行高与字号、圆角 12。
6. **关于页**：header 48px、nav 176px、内容 p-24 + `max-w-3xl`、Logo 80px。
7. **浮层**：scrim `black/80`、面板圆角 12；剪贴板条最多 3 个 chip + dismiss
   `aria-label`；命令面板空态高度按内容。
8. **回归**：标题栏/欢迎/历史/设置/关于/浮层测试断言更新，禁止只改实现不改测试。

## 3. P2 工具批次 A（10 项）

| # | 工具 | 交付 |
| - | ---- | ---- |
| 1 | base64_codec | 文件解码二进制预览恢复；Data URL 默认开；状态补 input→output / ms；文件信息补 MIME |
| 2 | public_key_decoder | 复制改用解析报告文本；空态 KeyRound；缝边框 |
| 3 | jwt_parser | 状态/时间回结果区；`editor_pane`；去多余解析按钮；补 signature_hint |
| 4 | regex_tester | 三栏 40/36/24；解释树归位；缝边框 |
| 5 | xsd_tester | verdict 去 160px 上限；`editor_pane`；placeholder 语义 |
| 6 | json_formatter | 打开文件动作；文档 tab 28px 下划线；缝边框 |
| 7 | json_minifier | 转换按钮组 / 高级区默认展开；paste/open/clear；统计回标题栏 |
| 8 | sql_formatter | minify 隐藏缩进行；去重复「压缩」；补 hints / 状态栏 |
| 9 | xml_formatter / yaml_formatter | 错误叠在结果上方保留旧结果；图标/统计/错误定位 chip；去多余格式化按钮 |
| 10 | lorem_ipsum | 三条 hint；数量 `Input`（number）+ 钳制；图标 RefreshCw |

## 4. P2 工具批次 B（14 项）

| # | 工具 | 交付 |
| - | ---- | ---- |
| 1 | password_generator | 长度/数量数字输入；输入订阅；强度条实时 |
| 2 | uuid / ulid | hint/图标；复制条件显示；ULID 标题/占位 |
| 3 | otp_generator | 验证码输入回右栏；位数数字输入；TabBar segmented |
| 4 | color_blindness_simulator | 去重复边框；2×2 空态；拖拽高亮；去多余粘贴按钮 |
| 5 | image_converter | WebP 质量生效；JPEG 背景固化；预览 300px 上限；批量扩展名 run 时固化 |
| 6 | png_compressor | 分段控件；单图并排对比；文件动作回工具栏；切模式保留结果 |
| 7 | image_metadata | 分栏 45/55；标签列 160；空态图标/拖拽高亮 |
| 8 | video_to_gif | 结果多帧；抽帧进度；单位；格式门禁；end 默认 3 |
| 9 | color_converter | 明暗梯度 + 逐值复制；输出编辑器；8 格式含 OKLCH；色样 64 |
| 10 | list_comparer | 去重复 headerHint；去多余 Compare；结果空态保留编辑器；34/33/33 |
| 11 | folder_analyzer | 预扫描开关移除；模式 TabBar 页级；只读提示独立 |
| 12 | text_editor | 侧栏 2px gap；状态栏 22px；语言图标 |
| 13 | cron_parser | 默认表达式/数量；上下卡片；补齐时区；描述 |
| 14 | number_base_converter | 26px 标题行 → h2；错误内联保留四行；溢出提示位置 |

## 5. P4 P3 工程项

- **表格文本缓存**：JSON 数组表 / 大文件列表引入 `ShapePool` 式单行整形缓存
  （文本 + 字号 + 颜色 + 宽度键，跨滚动帧复用），对齐 Argus `cell_text.rs` 的
  形状缓存语义；活动/暖缓存双池 + 度量变化清空。
- **菜单键盘焦点**：核验 gpui-component `PopupMenu` 的 Up/Down/Enter/Escape
  在 qraft 菜单（标题栏文件/视图、侧栏右键、下拉选择）中生效；缺失处补
  `track_focus` / key context。
- **Tooltip 互斥**：菜单打开期间不弹悬浮提示；共享 tooltip 构造器接入全局
  `MenuPresence`。
- **a11y 文本上报**：自绘单行文本（表格单元、KPI、状态栏等）经
  `Window::report_a11y_text` 上报；占位文本 `with_a11y_text_hidden`。
- **动效**：统一 `motion.rs` 的时长/曲线常量，浮层 96%→100% 与 Argus 对齐。

## 6. P5 门禁与交付

1. 本地跑 `cargo fmt --check`、`clippy`（gpui + workspace）、`cargo test`、
   `pnpm prettier --check`、`pnpm lint`、`pnpm typecheck`、`pnpm test`。
2. i18n 生成检查与 zh/en 同步；`check-gpui-tools`、`check-gpui-ledger --strict`。
3. release 构建 + `gpui-smoke.ps1` 两轮。
4. `gpui-perf.ps1` 三轮读数写入 `evidence/performance-gpui.md`。
5. 写 `20-round11-verification.md`，更新 `01-ui-parity-inventory.md` 状态。
6. 打便携包（`package-gpui-portable.mjs`），保留本地截图证据（不入库）。

## 7. 风险与边界

- **P2 项若与 Tauri 基准冲突**：以 TSX 实际样式为准，登记差异原因。
- **无法在无头 CI 验证的视觉项**：用 `try_find` 几何断言 + release 截图人工核对。
- **Argus 专属实现**（CellValues 全表缓存、UIAutomation 完整树）按 qraft 数据规模
  取等价子集；不引入 Argus 的宿主/采集代码。
- **CAP-01..04 不变**：PDF / Office / Markdown / Monaco 高级能力仍由 Tauri 壳提供。
