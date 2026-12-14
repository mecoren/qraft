# Rune 第三十五轮验收：大文件只读视图、更新链与 Argus 交互收口

> 2026-12-15 · 基线 `main` @ `5e5d106`（`desktop-rune` 0.3.8）· 计划
> `25-round35-plan.md` · 真相源：Qraft Tauri 编辑器与
> `qraft-runtime::media::large_file` / `qraft-runtime::media::text_encoding`。

## 1. 结论

本轮补上编辑器最后一项文件规模语义，并把关于页更新链的清单解析、
验签前置与安装参数对齐 Tauri：

- **>20MB 文件**不再整读进内存，进入只读大文件视图：后台行索引、
  锚点式行窗口（2000 行 / 4MB）、虚拟滚动（>16M px 按 32 行分组）、
  流式搜索与命中跳转、转到行、复制当前行、关闭取消；不参与保存、
  草稿、外部修改轮询与位置历史。
- **更新链**只认 Windows x64 清单条目（优先 `windows-x86_64-nsis`），
  签名缺失在下载前拒绝，说明剥离 Tauri action 样板，版本比较走 semver，
  NSIS 安装以 `/P /UPDATE` + 隐藏控制台启动；失败/缺签名提供
  「打开 Releases」回退。
- **Argus 交互可达性**：图标动作与模态按钮支持焦点 + Enter，图标按钮
  统一 12px 工具提示与按压反馈，焦点环改为 2px/50%/3px 外扩，
  侧栏折叠改为 ease-out-quint，工具卡与历史行补按压底色，
  更新模态打开时聚焦关闭按钮。

## 2. 大文件只读视图（S1/S2）

| 能力           | 实现                                                                 | 验证                                                                 |
| -------------- | -------------------------------------------------------------------- | -------------------------------------------------------------------- |
| 打开路由       | `editor::open_file` 按 `MAX_EDIT_BYTES = 20MiB`（严格 `>`）分流        | `open_file_routes_large_files_to_read_only_view`（sparse 20MiB+1）    |
| 行索引         | `large_file::spawn_scan` → `scan_large_file`；无窗口句柄时同步扫描    | 300 行夹具 100% 后行数 300；25MB 真实日志 395,634 行                 |
| 行窗口         | `LineCache::ensure` 按校准点加载 2000 行；只保留一个窗口              | `line_cache_loads_a_window_and_maps_lines`（0–10、20–30、2500–2510） |
| 虚拟滚动       | `virtual_rows` + `on_visible_rows` 补载；`row_group`/`jump_offset`    | `row_grouping_caps_scroll_units_at_32`；goto 120 后 `large-line-119` 挂载 |
| 只读守卫       | 保存/全部保存/另存为/按编码保存/重新打开/草稿/外部轮询全部跳过         | `large_tab_rejects_save_and_skips_external_poll`；磁盘内容不变         |
| 关闭取消       | `close_tab` 调 `cancel_jobs`，不进「重开已关闭」栈                     | `closing_large_tab_cancels_jobs_and_skips_recently_closed`            |
| 搜索           | `search_large_file` 后台扫描、命中上限 1000、代次防旧结果、可取消      | `large_file_view_renders_rows_and_search_hits`：`worker-3` 命中 38 条 |
| 视图           | 26px 标题栏（只读徽标/复制/搜索）、32px 搜索条、160px 命中列表、       | `--scene editor-large` 截图核对；25MB 文件实机截图                   |
|                | 20px 行、56px 行号列、24px 状态栏（编码/EOL/行数/大小/转到行）        |                                                                      |
| 启动期打开     | 文件关联/拖放在窗口未建时只建 Tab，`poll` 首帧后补启动扫描             | `resume_pending` 接线；不影响启动路径                                |

实机验证：生成 26,214,985 B / 395,634 行日志，命令行打开后进入
「Read-only」视图，首帧显示「Indexing lines 0%」，扫描完成后状态栏显示
`UTF-8 LF 395634 lines 25.00 MB`，虚拟行可滚动；`--snap` 截图两份
（索引中 / 完成后）。

## 3. 更新链（S3）

| 项             | 改动                                                                 | 测试                                                                 |
| -------------- | -------------------------------------------------------------------- | -------------------------------------------------------------------- |
| 平台选择       | `PLATFORM_KEYS` 优先 nsis 再 `windows-x86_64`，缺失即报错             | `platform_selection_prefers_nsis_and_never_falls_back_to_other_os`    |
| 签名前置       | 无签名在 `download` 前直接 Failed，不再先下载整包再删                 | UI 缺签名分支截图（Read-only 场景）                                  |
| 说明清洗       | `sanitize_notes` 剥离「See the assets…」样板                          | `notes_strip_tauri_action_boilerplate`                               |
| 版本比较       | `is_newer` / 验签版本走 `semver`，解析失败回退数字前缀                | `version_comparison_follows_semver_prerelease_order`                  |
| URL 守卫       | 官方 Releases 前缀 + `.exe`，下载前校验                               | `update_url_must_stay_on_the_official_release_host`                  |
| 安装参数       | Windows NSIS `/P /UPDATE` + `CREATE_NO_WINDOW`，与 Tauri updater 同口径 | `install_args_match_tauri_nsis_update_mode`                          |
| 失败回退       | 更新失败/缺签名：重试（有签名时）+「打开 Releases」+取消              | 更新模态截图 `--scene update`                                        |
| 依赖           | `desktop-rune` 直接依赖 `semver 1`（lock 已更新）                     | `cargo test update` 9 passed / 1 ignored（仅 live 网络用例）          |

## 4. Argus 交互可达性

| 项           | 改动                                                                 |
| ------------ | -------------------------------------------------------------------- |
| 图标按钮     | `icon_action` / `icon_action_tx` 增加 `press_on_return` 与 `.help`    |
| 模态按钮     | 编辑器关闭、Markdown 关闭、树内新建/删除、更新模态动作按钮可聚焦、   |
|              | 带 role/label、Enter/Space 激活                                       |
| 状态栏徽标   | 编码/行尾/缩进/语言徽标可聚焦并带工具提示（菜单触发仍由 Popover 接管） |
| 焦点环       | 2px、50% 主题色、3px 外扩（`cx.focus_ring`）                          |
| 按压反馈     | 工具卡、历史行、图标按钮补按压底色                                    |
| 侧栏缓动     | 167ms 由线性改为 ease-out-quint                                       |
| 更新模态焦点 | 打开时 `focus_when_shown("update-close")`                            |

## 5. 门禁

| 门禁                              | 结果                                                                 |
| --------------------------------- | -------------------------------------------------------------------- |
| 快照指纹                          | commit `82bf8554…`、lock `68077cb1…` 一致                            |
| `bash scripts/check.sh` ×2        | `fmt` 0 / `clippy -D warnings` 0 / **431 passed / 2 ignored** ×2      |
| `check-rune-parity --release` ×2  | tools 46/46 · versions 0.3.8 · shortcuts 42/42 · todo 0 · **23/23**   |
| `release.mjs --check`             | 退出 0                                                               |
| 无头场景                          | `editor-large`、`update` 通过；goto 120 后第 119 行挂载               |
| 25MB 实机                         | 只读视图 + 395,634 行 + 25.00 MB；索引中/完成后两份截图               |
| release 构建 / 打包               | 见 §6                                                               |

## 6. 发版复验

| 项               | 结果                                                                                                       |
| ---------------- | ---------------------------------------------------------------------------------------------------------- |
| release 构建     | `cargo build --release --locked` 18m56s；exe **79,600,640 B**（05:19）                                      |
| release 场景冒烟 | `--scene editor-large` 首帧 **28.39ms** / 2012 instances / 0 over budget；`--scene editor` **18.81ms**      |
| 便携包           | **30.2MB**，SHA-256 `20f3b6de…`；`verify-portable` 4/4 + FileVersion 0.3.8 + SBOM 734 组件                  |
| 安装器           | **22.0MB**，SHA-256 `062D4D3D…`（预算 24MB）；`check-rune-installer` OK（40 扩展名 / ProgID / exe）         |
| 安装 / 卸载冒烟  | `/S /D=C:\Develop\tmp\rune-r35-install` 退出 0；ProgID 与 `.pdf` OpenWithProgids 建立；安装目录启动        |
|                  | 只读大文件视图（`--scene editor-large`，0 over budget）；卸载后目录 / ProgID / 开始菜单目录移除，           |
|                  | 既有 `KWPS.PDF.9`、`WorkBuddy.pdf` 关联与 `Qraft.lnk` 保留                                                 |

## 7. 仍保留的边界

- 大文件视图按纯文本渲染，无语法着色；搜索命中上限 1000；只读视图不提供
  编码切换与外部修改自动重载（与 Tauri 大文件分支同口径）。
- 状态栏徽标的 Enter 打开菜单依赖 Popover 触发器，本轮只加焦点与语义，
  未新增键盘断言。
- 工具提示宽度仍用 rune-kit 默认 300px（Argus 清单为 420px）；
  Welcome 工具卡 hover 仍写 `hovered_card` 触发整页重建。
- Office 版式、编辑器 LSP、Minimap/吸顶/缩进参考线/括号着色、macOS/Linux
  发布、Authenticode 签名、NVDA 真机验收维持既有决策。
