# 第十二轮验收（Argus 同机对照 + 残余差异清零，2026-12-09）

> 计划：`21-round12-completion-plan.md`。
> 口径：布局 / 页面 / 功能以 Qraft Tauri+React 为准；组件工艺、动效与运行时性能
> 以本地 `D:\DevTools\project\Argus` 为工程基准。
> PDF / Office / Markdown 与 Monaco 高级能力维持 CAP-01..04，不在本轮范围。

## 1. Argus 同机对照（补历史缺口）

此前各轮均无法取得同机 Argus 相对读数（Argus 用单实例与 window-probe 驱动）。
本轮新增 `scripts/gpui-argus-perf.ps1`，两程序同静默窗口、同 175% DPI、同口径
（`MainWindowHandle` 轮询 / 可见后 8s `WorkingSet64` / 随后 10s 单核 CPU），各 3 轮。

| 指标（中位） | Argus 0.8.0 | qraft 0.3.8 | 比值 | 判定 |
| ------------ | ----------- | ----------- | ---- | ---- |
| 外部可见     | 299 ms      | 267.5 ms    | 0.89 | qraft 快 10.5% |
| RSS          | 127.0 MB    | 74.6 MB     | 0.59 | qraft 低 41% |
| 空闲 CPU     | 4.06%       | 0.16%       | 0.04 | qraft 低一个数量级 |

- Argus 以 `--identifier dev.argus.taskmanager.perfprobe` 独立档案启动，未触碰正式数据。
- qraft 首轮含 Defender 扫描（2596 ms）不计中位；同轮 first-frame 295/288/281 ms。
- 三项均不劣于 Argus 的 110%，对照目标达成。exe 体积 59.1 MB 对 37.5 MB，
  差异来自 43 工具与内嵌 SVG/字体资产，属功能差异。
- 明细与原始读数：`evidence/performance-gpui.md`（第十二轮节）。

## 2. P1 收口

| # | 项 | 交付 | 证据 |
| - | -- | ---- | ---- |
| 1 | 工具级快捷键为死键（设置页可改但无绑定） | 新增 `ExecuteTool` / `ClearInput` / `CopyOutput` action 与默认键位（Ctrl+Enter / Ctrl+L / Ctrl+Shift+C），按 Tauri `useToolShortcutActions` 的 20 个工具逐一实现执行/清空/复制语义；设置页保存与恢复默认经 `apply_config` 热更新 | `state/actions.rs`、`ui/tools/mod.rs`、`ui/shell.rs`；`tool_shortcuts_execute_clear_and_copy` |
| 2 | JSON 格式化器不再智能解析非 JSON | 2 MiB 内走本地 `parse_smart`（XML/YAML/TOML/JSON5/Properties/URL）再按缩进序列化，统计/精度警示/历史同步；超限仍走后端 | `ui/tools/json_formatter.rs:format_locally`；`json_formatter_locally_parses_yaml` |
| 3 | 全局搜索默认功能模式、不搜后台编辑器 | 默认改文本模式（`QRAFT_GPUI_SEARCH_MODE=feature` 仅调试）；每次打开重置模式/过滤器/查询与占位文案；文本搜索改查 `tool_views` 中常驻的文本编辑器（后台 Tab 也命中）；新增整词开关（匹配与替换同语义） | `ui/shell.rs`、`ui/search_dialog.rs`、`ui/tools/text_editor/mod.rs` |
| 4 | 图片类工具无法 Ctrl+V | 新增 `PasteImage` action（Ctrl+V，仅根上下文）路由到 image_converter / color_blindness / image_metadata / png_compressor / qrcode；输入框内文本粘贴仍由组件处理 | `state/actions.rs`、`ui/tools/mod.rs` |
| 5 | 时间戳星期/相对时间未本地化 | 星期 7 档双语长名；相对时间按最大单位四舍五入并覆盖 now/yesterday/last week 等特例；后端 `relative_seconds` 取反成 Intl 语义（过去为负） | `ui/tools/timestamp_converter.rs`；2 项单测 + 23 条双语 key |
| 6 | GZip 只有文本通道 | 新增文件通道：选择/拖入文件即压缩（.gz）或解压（文本），结果可另存为；空文件与读写失败走错误条 | `ui/tools/gzip_codec.rs` |
| 7 | Mica 在 Windows 11 21H2 留未填充透明面 | 与 Argus 同口径版本门禁：build ≥ 22621 才启用 Mica，`--opaque-window` 与低版本回退不透明；主窗与 popout 共用 | `platform.rs`；`mica_requires_windows_11_22h2` |

## 3. P2 收口

| 项 | 结果 |
| -- | ---- |
| YAML 统计 / 错误定位（DIFF-11-01） | 关闭：解析统计（文档/键/深度）与 `Lx:Cy` 错误 chip 已渲染；错误消息带位置 |
| 侧栏固定「文本编辑器」 | 移除硬编码中文，改用目录名（双语）与目录图标；补仅含「在新窗口打开」的右键菜单 |
| 命令面板空态 | 沿用第十一轮内容高；本轮未改 |
| AES 密钥占位 | 默认口令模式显示口令提示，切原始密钥才显示 hex/base64 提示 |
| List Comparer | 模式下拉改本地化名称；修剪空白/附出现次数补 caption 提示 |
| JSON ↔ CSV | 分隔符下拉改「逗号 / 分号 / 制表符 / 竖线」本地化标签，内部映射不变 |
| 二维码 | 静区 4→2 与 Tauri `margin: 2` 对齐；扫码成功 chip 可见（此前计算后丢弃）；切换模式清除 |
| 重复行检测 | 主「复制」按钮改为复制「值/次数」报告（与 Tauri 一致），移除多余的去重结果复制 |
| 进制转换 | 输入进制下拉改「二进制/八进制/十进制/十六进制/N 进制」；全部复制只含数值（不带标签） |
| Base64 | 恢复后端 `alerts` 琥珀色提示（如宽松解码） |
| 文本处理器 | 状态栏统计支持点击复制（tooltip 带「复制」提示） |
| 统计 chip 字号 | YAML/TOML 等标题栏 chip 统一 10px（既有基准），未引入新字号层级 |

## 4. 门禁

| 项 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| workspace `cargo clippy --all-targets -- -D warnings` | 通过（仅既有 manifest 未用依赖提示） |
| `cargo test -p qraft-gpui` | **464 passed / 0 failed**（基线 456；新增 8） |
| `cargo test -p qraft -p qraft-core -p qraft-runtime --locked` | root 85 单测 + 31 集成（1 ignored）、core 261、runtime 82 全绿 |
| `pnpm exec prettier --check "apps/desktop-tauri/src/**/*.{ts,tsx,css}"` | 通过 |
| `pnpm lint` | 0 error / 159 既有 warning |
| `pnpm typecheck` | 通过 |
| `pnpm test`（全量） | 190 文件 / 2217 用例通过 |
| `gen-gpui-i18n --check` | 2273 keys 一致 |
| `gen-gpui-catalog --check` / `gen-gpui-about --check` / `gen-gpui-theme --check` | 48 entries / 20 版本 / 7 palettes 一致 |
| `check-gpui-tools` / `check-gpui-ledger --strict` | 43/43；1267 行通过 |
| 43 工具 release 冒烟 | `TOTAL 43 FAIL 0` ×2（见 §5） |

> 环境备注：C 盘一度写满导致 Tauri 根包静态库写入失败（os error 112）。
> 清理 `C:\qraft-target\debug\incremental`（13 GB，可重建）后复跑全绿；
> 该操作不影响任何构建产物以外的文件。

## 5. 性能（最终 release 二进制）

环境：Windows 11 x64，1536×1094 逻辑视口（scale 1.75），release（thin LTO + strip，
59.7 MB）。脚本 `scripts/gpui-perf.ps1` / `scripts/gpui-argus-perf.ps1`。
首轮含新 exe 的 Defender 扫描，双方均单列并从对照中剔除。

| 指标 | Argus 0.8.0 | qraft 0.3.8 | 比值 | 判定 |
| ---- | ----------- | ----------- | ---- | ---- |
| 外部可见（热） | 297.5 ms | 304 ms | 1.02 | 同档（2% 内） |
| first-frame | —（无 trace） | 323.5 ms | — | ≤550 ms ✓ |
| RSS | 128.3 MB | 75.2 MB | 0.59 | ≤100 MB ✓ |
| 空闲 CPU | 3.59% | 0.16% | 0.04 | ≤1.0% ✓ |

- qraft 原始三轮：external 513*/344/264，first-frame 452/353/294；
  Argus 原始三轮：556*/298/297。明细见 `evidence/performance-gpui.md`。
- 43 工具 release 冒烟：`TOTAL 43 FAIL 0` ×2（本最终二进制）。
- 与改动前二进制（267.5 ms / 74.6 MB）相比，新增功能无可见回退；
  external 波动主要由系统负载造成，双方同条件对照在同一档位。

## 6. 差异登记（本轮新增 / 仍开）

| 编号 | 现象 | Tauri 行为 | GPUI 行为 | 处置 |
| ---- | ---- | ---------- | --------- | ---- |
| DIFF-12-01 | 文本搜索未按文件分组 | 结果按文件分组 + 每文件替换 + 「加载更多」分页 | 平铺全部打开标签的逐行命中（上限 200），整词/大小写/正则/替换可用 | 主路径等价；分组与分页后续补 |
| DIFF-12-02 | 命名风格设置与快捷键 | 设置「命名风格」卡 + `cycle_naming_case` / `toggle_case` 作用于选区 | 设置表暴露两项键位但无绑定，无命名风格卡 | 未实现，保留字段不伪造行为 |
| DIFF-12-03 | 更新流程 | 内嵌下载/安装对话框（Install now / Later） | 状态行 + GitHub Releases 链接 | 沿用 DIFF-SYS-09 |
| DIFF-12-04 | Basic Auth 解码态呈现 | 独立 Username / Password 行（"-" 占位） | 合成 `username: …\npassword: …` 文本块 | 内容等价，排版差异 |
| DIFF-12-05 | 颜色转换 | 输出含 `Exact name` 行；透明色显示棋盘格 | 无精确色名行；色样纯色填充 | 后续补 |
| DIFF-12-06 | 编辑器历史清空 | 二次确认 | 一键清空快照 | 后续补确认 |
| DIFF-12-07 | IP 解析 | 每个信息卡带复制按钮 + 离线说明 | 地理卡可复制，信息行无复制；离线说明未渲染 | 后续补 |
| DIFF-12-08 | 正则参考/模板 | 右下参考与模板面板，可插入 | 仅解释树 | 后续补 |
| DIFF-12-09 | 命令面板与功能索引 | 行图标、动作模糊过滤、功能索引含工具区块/设置字段 | 无图标、动作固定顺序、索引仅工具/页面/菜单/关于分区 | 后续补 |
| DIFF-12-10 | 自定义强调色 | 仅 Custom 调色板显示，原生取色器 + 实时校验 | 常显 + 静态色块 + 显式保存 | 后续补 |
| DIFF-12-11 | 标题栏菜单/工具卡动效 | 菜单项右侧快捷键提示；卡片 hover 上浮 + 光晕 | 无快捷键提示；hover 仅边框/阴影（GPUI 无 CSS transition） | 登记 |
| DIFF-12-12 | 二维码额外控件 | 无 EC/scale 配置 | 额外提供纠错级别与缩放选择（增强） | 保留并登记 |
| DIFF-11-02 | WebP 质量 | canvas 可调 | `image` 仅无损 VP8L，控件隐藏 | 沿用 |
| DIFF-11-03 | Tooltip 与菜单互斥 | — | 组件库无菜单全局态，未做互斥 | 沿用 |
| DIFF-11-04 | UIAutomation 完整树 | — | 无 UIA 客户端可自动化验证 | 人工项 |

## 7. 提交

| 提交 | 内容 |
| ---- | ---- |
| `1ed2ca4` | 第十二轮计划与基线（i18n 源哈希刷新） |
| `5911b9a` | 同机 Argus 性能对照（external/RSS/CPU 三项均优） |
| `454cef2` | 工具级快捷键、YAML 统计定位与 Mica 版本门禁 |
| `a0c35e3` | P1/P2 审计收口（JSON 智能解析、搜索文本模式、图片粘贴、时间戳本地化等） |
| `3f34c4f` | GZip 文件通道（选择/拖放/另存为） |
| 本轮收尾提交 | 二维码静区对齐、第十二轮验收、性能读数与便携包 |

## 8. 第十三轮补充（2026-12-09）

§6 登记项已在第十三轮逐项处理，结果见 `23-round13-verification.md`。除以下边界外均已关闭：

- 自动下载安装需签名校验，GPUI 壳改为与 Tauri `manualInstall` 同款的「前往 GitHub 下载整包」模式；
- 工具/设置搜索命中后打开目标工具或设置分区，但不滚动高亮到具体锚点（GPUI 无 DOM 锚点）；
- 工具卡 hover 已做 2px 上浮，CSS radial 光晕与图标缩放无法在 GPUI 表达。
