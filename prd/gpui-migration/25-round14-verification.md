# 第十四轮验收（设置/浮层 1:1 对齐 + 配置默认值契约，2026-12-09）

> 输入：`24-round14-completion-plan.md` 的 D1–D7 审计项。
> 口径不变：布局/交互以 Qraft Tauri+React 为唯一基准；组件工艺与性能以 Argus 为工程基准。
> 证据：`evidence/r14c-*`、`r14d-*`、`r14e-*`（截图仅本地留存）。

## 1. 关闭项

| # | 审计项 | 交付 | 证据 |
| - | ------ | ---- | ---- |
| D1 | 配置默认值 | `GeneralConfig`（zh-CN / 14px / 100 / 确认清空开）、`ThemeConfig`（dark / #3B82F6）、`EditorDisplayConfig`（五个展示开关全开 / 13 / 2 / 空格）、`NamingConventionConfig`（4 启用 / 7 排序）与前端字面量逐项对齐；`UserConfig.version` 缺省 1；容器级 `serde(default)` 让旧 `config.json` 缺键回填同一观感 | `store::config` 17 项单测（含 `test_missing_fields_fall_back_to_tauri_defaults`）；截图 `r14c-tools`（开关全开）、`r14c-general`（确认清空已勾选） |
| D2 | 主题卡 | 色块改为 `primary + background`；System 用日夜背景、Custom 用当前 accent + 暗底；选中态 border-primary + 2px ring；卡片补 `popover` 底，ring 不再透进卡面 | `r14c-theme` 与 `baseline/tauri-settings-theme.png` 色块逐格一致 |
| D3 | 工具设置 | 标签栏改 `TabsList` 形态（muted 容器 + 选中白底阴影）；编辑器展示/命名风格拆成两张 Card（标题 + 描述）；字号/缩进宽度/缩进字符改为「说明在左、控件右对齐」行；缩进字符由 Switch 改「空格/Tab」Select | `r14c-tools`；新增 `editor_insert_spaces_select` 与订阅；470 单测 |
| D4 | 快捷键设置 | Card + `grid-cols-2` 双列；`搜索` 字段补「暂未生效」徽标；底部「保存快捷键 / 恢复默认」在 Card 外；编辑改为草稿语义（保存才写 config 并重建键位，关闭面板丢弃） | `r14b-settings-shortcuts`；新增 `shortcut_edits_require_explicit_save` |
| D5 | 通用设置 | 保存/重置移到 Card 外；`清空前确认` 改用 Checkbox（gpui-component `Checkbox`） | `r14c-general` |
| D6 | 命令面板 | 搜索框补放大镜图标；footer 改键帽（↑ ↓ 导航 / Enter 确认 / Esc 关闭）+ 计数；行高与字号对齐 QuickPick（48px、14/12px） | `r14d-palette` 与 `baseline/tauri-command-palette.png` |
| D7 | 全局搜索 | 头部收成单行（muted 分段模式 + 输入框 + 匹配开关 + 关闭）；功能结果补 `工具/工具区块/设置/设置项/页面` 分组标题与行尾徽标，分组顺序与 Tauri `SEARCH_ENTRY_KINDS` 一致 | `r14d-search-feature` 与 `baseline/tauri-search-feature.png` |
| P4 | 工艺与定位 | 工具卡 hover：上浮 2px + 边框 primary/30 + 阴影加深 + 左上 card-glow 淡入（linear 近似 radial）+ 图标盒 1.05；搜索命中设置分区时 1.2s 高亮消退 | `r14e-hover*`（自动截图受 DPI 定位限制，终态以代码与单测为准）；新增 `search_hit_on_settings_highlights_section_then_fades` |

## 2. 测试隔离修正

本轮新增的快捷键草稿用例调用了 `save_shortcuts`，而测试进程中的 `ToolService` 可能指向真实 `%APPDATA%` 配置，导致本机 `toggle_sidebar` 被写成 `Ctrl+Alt+B`、两条侧栏用例失败。处理：

- 用例改为只验证「草稿 → 生效配置」的纯逻辑，不再触发持久化；
- 被污染的本机 `config.json` 已恢复 `toggle_sidebar = Ctrl+B`；
- 既有 `open_shell` 的 config 路径未注入临时目录，已登记为后续测试隔离项（不影响发布产物）。

## 3. 仍存边界（书面登记）

| 项 | 说明 | 原因 |
| -- | ---- | ---- |
| 搜索字段级滚动定位 | 命中设置项时打开对应分区并高亮整卡，不滚动到具体字段 | GPUI 无 DOM 锚点；设置内容为自绘单列滚动，字段级偏移不稳定 |
| 工具卡光晕过渡 | 光晕为 `linear-gradient` 近似 Tauri 的 `radial-gradient`，且无 transition（悬停瞬间终态） | GPUI 无径向渐变与 CSS transition |
| 自动下载安装 | 关于页仍为手动下载 | 沿用 DIFF-SYS-09：GPUI 壳无签名校验链路 |
| WebP 质量 | 仍为无损输出 | 沿用 DIFF-11-02：`image 0.25` 仅 VP8L 编码 |
| DIFF-11-03 / DIFF-11-04 | Tooltip 与菜单互斥、UIAutomation 完整树 | 沿用第十三轮边界 |
| CAP-01..04 | PDF / Office / Markdown / Monaco 高级能力 | 既定范围 |

## 4. 门禁

| 项 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| workspace `cargo clippy --all-targets -- -D warnings` | 通过（仅既有 manifest 未用依赖提示） |
| `cargo test -p qraft-gpui` | **470 passed / 0 failed**（第十三轮 468，新增 2 项） |
| `cargo test -p qraft -p qraft-core -p qraft-runtime --locked` | 458 passed / 0 failed |
| `pnpm exec prettier --check "apps/desktop-tauri/src/**/*.{ts,tsx,css}"` | 通过 |
| `pnpm lint` | 0 error / 159 既有 warning |
| `pnpm typecheck` / `pnpm test` | 通过；190 文件 / **2217 用例** |
| 生成物 `--check`（theme/i18n/catalog/about/search/regex） | 全部一致（i18n 2274 keys） |
| `check-gpui-tools` / `check-gpui-ledger --strict` | 43/43；1267 行通过 |
| 43 工具 release 冒烟 | `TOTAL 43 FAIL 0` ×2 |
| 便携包 | `dist/gpui-portable-v0.3.8.zip` 19.6 MB |

## 5. 性能（release，三轮）

| 轮次 | external | first-frame | RSS | 空闲 CPU |
| ---- | -------- | ----------- | --- | -------- |
| 1 | 487 ms | 404 ms | 75.7 MB | 0.00% |
| 2 | 282 ms | 290 ms | 76.0 MB | 0.00% |
| 3 | 297 ms | 359 ms | 75.9 MB | 0.16% |

- first-frame 中位 **359 ms**（≤550 ms 目标），RSS 75.9 MB，空闲 CPU ≤0.16%，与第十三轮（283 ms / 75.3 MB / 0%）同一量级，波动来自冷启动预热。
- 同机 Argus 二进制本轮启动即退出（exit 0，环境无交互会话），沿用第十三轮同机读数（Argus 317 ms / 128.3 MB / 3.59%，qraft 全面更优）；不再重复采样以免伪造数据。

## 6. 提交

| 提交 | 内容 |
| ---- | ---- |
| `0853cdd` | 第十四轮计划与审计基线 |
| `7fc66e4` | 配置默认值与 Tauri 对齐 |
| `5bea5b2` | 设置页逐项对齐（主题卡/工具设置卡/快捷键双列/Checkbox/保存位置） |
| `cefed83` | 命令面板与全局搜索对齐（图标/分段模式/分组标题/键帽 footer） |
| `35a1d43` | 工具卡 hover 工艺与搜索命中分区高亮 |
| 本轮收尾提交 | 验收记录、台账与便携包 |
