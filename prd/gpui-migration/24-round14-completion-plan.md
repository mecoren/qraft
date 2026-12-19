# 第十四轮完成计划（设置/浮层 1:1 对齐 + 配置默认值契约）

> 输入：`23-round13-verification.md` 后的新一轮视觉审计（2026-12-09，r14-* 截图）。
> 口径不变：布局/交互以 Qraft Tauri+React 为唯一基准；组件工艺与性能以 Argus 为工程基准。
> 交付形态：`main` 分支上的可运行代码，每个阶段一笔提交。

## 0. 本轮真实差距（截图实证）

| # | 位置 | Tauri（基准） | GPUI（现状） | 影响 |
| - | ---- | ------------- | ------------ | ---- |
| D1 | 配置默认值 | `DEFAULT_USER_CONFIG`：`confirm_on_clear=true`；`DEFAULT_EDITOR_DISPLAY` 五个展示开关全 `true`、字号 13、缩进 2、空格 | `EditorDisplayConfig/GeneralConfig` 走 `derive(Default)`，布尔全 `false`；`normalize_user_config` 未补 `confirm_on_clear` | 新用户/无 config 时设置页全部开关关闭；GPUI 保存会把 `false` 写进共享 `config.json`，反向影响 Tauri 壳 |
| D2 | 主题卡 | 色块 = `accent + background`；Custom = 自定义 accent + 深底；选中 `border-primary + ring-2 ring-primary/20` | 色块 = `card + background`（暗色主题两块全黑）；Custom 同错；选中仅 2px 边框 | 设置页最显眼的一组卡片与基准不符 |
| D3 | 工具设置 | 标签栏为 shadcn `TabsList`（muted 容器 + 选中白底阴影）；编辑器设置包在 Card（标题 `文本编辑器` + 描述 `编辑器界面与缩进行为`）；字号/缩进为「标签+说明在左、控件右对齐」行；缩进字符是「空格/Tab」Select | 两个独立描边按钮；无 Card 标题/描述；控件为标签在上、控件在下；缩进字符是 Switch | 同页信息层级与控件语义不一致 |
| D4 | 快捷键设置 | Card 标题 + 描述；`grid-cols-2` 双列；`搜索` 字段带「暂未生效」徽标；底部「保存快捷键 / 恢复默认」在 Card 外 | 单列无卡片；无徽标；无保存/恢复按钮 | 功能可用但布局与操作入口缺失 |
| D5 | 通用设置 | 保存/重置按钮在 Card 外 | 在 Card 内 | 与设置页统一形态不符 |
| D6 | 命令面板 | 搜索框左侧放大镜图标；footer「↑↓ 导航 Enter 确认 Esc 关闭」 | 无图标；footer 文案为「↑/↓ 选择 · Enter 打开 · Esc 关闭」 | 与 Tauri Quick Pick 形态不一致 |
| D7 | 全局搜索 | 顶部单行：模式分段（muted 容器）+ 搜索框 + 关闭；功能模式结果带 `工具` 分组头 | 模式与输入框分两行；独立描边按钮；功能模式无分组头 | 头部结构与结果分组不一致 |

## 1. 阶段与交付标准

| 阶段 | 任务 | 交付标准 | 时间节点 |
| ---- | ---- | -------- | -------- |
| P0 | 计划 + 基线截图 + 账本 | 本文档入库；`r14-*` 截图留存本地 | T+0.5h |
| P1 | 配置默认值契约 | `GeneralConfig/ThemeConfig/EditorDisplayConfig/NamingConventionConfig` 默认值与 Tauri 字面量一致；缺失字段反序列化回填同值；`cargo test -p qraft-runtime` 绿 | T+1.5h |
| P2 | 设置页 1:1 | D2–D5 全关；截图逐项与 `baseline/tauri-settings-*.png` 对齐；`cargo test -p qraft-gpui` 绿 | T+4h |
| P3 | 浮层 1:1 | D6–D7 全关；命令面板/搜索与 `baseline/tauri-command-palette.png`、`tauri-search-*.png` 对齐 | T+6h |
| P4 | 工艺 + 搜索定位 | 工具卡 hover 光晕/图标缩放（Argus 工艺）；搜索命中设置页时目标字段高亮（能滚动则滚动，API 不支持则在验收登记） | T+8h |
| P5 | 门禁与交付 | fmt/clippy/test/vitest/codegen/43 工具/ledger 全绿；release 冒烟 FAIL 0 ×2；性能不劣于第十三轮；验收文档 + 便携包 | T+11h |

## 2. 验证方式

- 每个阶段：`cargo fmt --all -- --check` + `cargo clippy -p qraft-gpui --all-targets -- -D warnings` + `cargo test -p qraft-gpui`。
- P1 额外：`cargo test -p qraft-runtime`；默认值单测断言与 `apps/desktop-tauri/src/types/config.ts` 字面量逐项相等。
- P2/P3 额外：用 `QRAFT_GPUI_OVERLAY=settings|palette|search`、`QRAFT_GPUI_SETTINGS_MENU=*` 启动真实进程截图，与基线逐项目视核对。
- P5：`node scripts/check-gpui-tools.mjs`、`node scripts/check-gpui-ledger.mjs --strict`、生成物 `--check`、`pnpm test`、43 工具冒烟 ×2、`gpui-perf.ps1` + 同机 Argus 对照。

## 3. 边界

- 不引入 GPUI 无法表达的能力（PDF/Office/Markdown/Monaco 高级能力维持 CAP-01..04）。
- 不在本轮扩写已登记且需要外部条件的项（无签名自动安装、UIAutomation 全树）。
- 截图证据仍只留本地，`evidence/` 只提交文字记录。
