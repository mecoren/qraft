# 第十三轮验收（§6 登记差异清零，2026-12-09）

> 输入：`22-round12-verification.md` §6 的差异登记。
> 口径不变：布局/功能以 Qraft Tauri+React 为准；组件工艺与性能以 Argus 为工程基准。
> PDF / Office / Markdown 与 Monaco 高级能力维持 CAP-01..04。

## 1. 关闭项

| # | 登记项 | 交付 | 证据 |
| - | ------ | ---- | ---- |
| 1 | 文本搜索未按文件分组/分页 | 文本结果按文件分组（标题 + 命中数 + 「前 N / 共 M 行」），替换栏展开时每组带「替换该文件」按钮；底部「加载更多」每批 50 条；搜索范围覆盖全部打开标签（含后台 keepalive） | `ui/shell.rs` `text_groups` / `replace_global_in_file`；`ui/search_dialog.rs` 分组头/命中行/加载更多 |
| 2 | 命名风格设置与快捷键 | 移植 7 种命名约定转换（`logic/naming.rs`，4 项单测）；设置「命名风格」卡：启用开关 + 循环顺序上移/下移；`Ctrl+Shift+U` / `Ctrl+Shift+L` 对选区生效（无选区自动扩展到光标单词） | `logic/naming.rs`、`ui/settings.rs` `naming_section`、`ui/tools/text_editor/mod.rs` `naming_cycle/toggle` |
| 3 | 更新安装对话框 | 发现新版本时在关于页渲染更新卡片：新版本/当前版本/更新说明（可滚动）/稍后再说/Open Releases/前往 GitHub 下载整包；`latest.json` 解析 `notes` 与平台 `url` | `ui/about.rs` `update_card`、`ui/shell.rs` `UpdateAvailability` |
| 4 | Basic Auth 解码排版 | 解码态改为两行 Username/Password（空值 "-"，等宽字体），错误条替代结果区；编码态保持输出编辑器 | `ui/tools/basic_auth.rs` |
| 5 | 颜色精确色名/棋盘格 | 输出增加 `精确色名: <CSS name>`（与 core `exact_name` 同口径）；半透明色样下方增加 8×8 棋盘格 | `ui/tools/color_converter.rs`；`exact_name` |
| 6 | 编辑器历史二次确认 | 历史抽屉「清空」首次点击变为「确认清空?」，再次点击才清空；关闭/重开抽屉复位 | `ui/tools/text_editor/mod.rs`、`pickers.rs` |
| 7 | IP 字段复制/离线说明 | 结果网格每行带复制按钮（空值 "-" 不显示）；结果底部渲染离线说明 | `ui/tools/ip_parser.rs` |
| 8 | 正则参考/模板面板 | 右栏第三列改为「解释树 + 参考/模板双页签」；快速参考 85 token / 模板 24 条，支持搜索、分类折叠、点击插入 token / 应用模板（pattern+flags+样本文本） | `ui/tools/regex_tester.rs`；数据由 `scripts/gen-gpui-regex-data.mjs` 生成 |
| 9 | 命令面板图标/索引深度 | 工具行增加图标；动作按查询过滤、顺序对齐 Tauri（popout/home/settings/history/clear）；footer 计数改为目录全量；功能搜索新增生成索引：147 工具区块 + 40 设置字段 + 5 页面（关键词匹配） | `ui/overlays.rs`、`ui/shell.rs`；`scripts/gen-gpui-search.mjs` |
| 10 | 自定义强调色交互 | 仅 Custom 调色板显示；原生 ColorPicker + HEX 输入，输入合法即实时应用（无需保存）；非法输入内联红字 | `ui/settings.rs`、`ui/shell.rs` `on_accent_input` |
| 11 | 标题栏快捷键提示 | 文件/视图菜单项追加当前配置的快捷键后缀；菜单项与 Tauri 对齐（移除 Save As/History/Find/Word Wrap 多余项） | `ui/titlebar.rs` |
| 12 | 工具卡 hover 动效 | 用 `paint_transform` 实现 hover 上浮 2px（终态），保留边框/底色/阴影变化 | `ui/tool_card.rs` |
| 13 | 差异导航 | F7 / Shift+F7 绑定到文本比较的上一处/下一处差异 | `state/actions.rs`、`ui/tools/text_compare.rs` |

## 2. 生成物

| 脚本 | 输出 | 校验 |
| ---- | ---- | ---- |
| `gen-gpui-regex-data.mjs` | `logic/regex_data_generated.rs`（9 分类 / 85 tokens / 24 templates） | `--check` 通过 |
| `gen-gpui-search.mjs` | `catalog/search_generated.rs`（147 anchors / 40 fields / 5 pages） | `--check` 通过 |

两个脚本写入后自动用仓库 rustfmt 规则格式化，保证 `cargo fmt --check` 稳定。

## 3. 仍存边界（书面登记）

| 项 | 说明 | 原因 |
| -- | ---- | ---- |
| 自动下载安装 | 关于页为手动下载模式（前往 GitHub 下载整包） | GPUI 壳无签名校验链路；与 Tauri `manualInstall` 分支一致，不做无签名自动安装 |
| 搜索锚点高亮 | 工具区块/设置字段命中后打开目标工具或设置分区，不滚动高亮到字段 | GPUI 无 DOM 锚点，设置页为自绘单列滚动 |
| 工具卡光晕/图标缩放 | 已实现 hover 上浮/边框/阴影，无 radial 光晕与图标缩放 | GPUI 无 CSS gradient transition |
| DIFF-11-02 | WebP 质量不可调 | `image` 0.12 仅无损 VP8L |
| DIFF-11-03 | Tooltip 与菜单互斥 | gpui-component 无菜单全局态 |
| DIFF-11-04 | UIAutomation 完整树 | 无头环境无 UIA 客户端 |
| CAP-01..04 | PDF / Office / Markdown / Monaco 高级能力 | 既定范围 |

## 4. 门禁

| 项 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| `cargo test -p qraft-gpui` | **468 passed / 0 failed**（新增 naming 4 项；第十二轮 464） |
| workspace `cargo clippy --all-targets -- -D warnings` | 通过（仅既有 manifest 未用依赖提示） |
| `cargo test -p qraft -p qraft-core -p qraft-runtime --locked` | root 85 单测 + 31 集成（1 ignored）、core 261、runtime 82 全绿 |
| `pnpm exec prettier --check "apps/desktop-tauri/src/**/*.{ts,tsx,css}"` | 通过 |
| `pnpm lint` | 0 error / 159 既有 warning |
| `pnpm typecheck` / `pnpm test` | 通过；190 文件 / **2217 用例** |
| 生成物 `--check`（i18n/catalog/about/theme/regex/search） | 全部一致 |
| `check-gpui-tools` / `check-gpui-ledger --strict` | 43/43；1267 行通过 |
| 43 工具 release 冒烟 | `TOTAL 43 FAIL 0` ×2（最终二进制） |
| 性能（首帧/RSS/CPU） | first-frame 中位 283 ms；RSS 75.3 MB；空闲 CPU 0.00%；external 263 ms 对 Argus 317 ms |

## 5. 性能对照（最终 release）

| 指标 | Argus 0.8.0 | qraft 0.3.8 | 判定 |
| ---- | ----------- | ----------- | ---- |
| 外部可见（中位） | 317 ms | 263 ms | qraft 快 17% |
| first-frame | — | 283 ms | ≤550 ms ✓ |
| RSS | 128.3 MB | 75.3 MB | 59% ✓ |
| 空闲 CPU | 3.59% | 0.00% | ≤1.0% ✓ |

原始三轮见 `evidence/performance-gpui.md`（第十三轮节）。新增静态索引未造成可测回退。

## 6. 提交

| 提交 | 内容 |
| ---- | ---- |
| `1d66c04` | 小项批次（Basic Auth/颜色/历史/IP/标题栏/强调色/卡片 hover） |
| `6cbee33` | 文本搜索分组、逐文件替换与加载更多 |
| `364fadb` | 命名风格设置卡、循环/大小写快捷键与差异导航 |
| `91905bb` | 正则快速参考与常用模板面板 |
| `93a2dfe` | 命令面板图标/动作过滤与更新说明卡片 |
| `c13a92f` | 功能搜索索引（工具区块/设置字段/页面） |
| 本轮收尾提交 | 生成器 rustfmt 稳定性、验收、性能与便携包 |
