# Rune 第四十四轮验收：最新 dev 快照、Tauri 工具能力对齐与响应式/拖放/键盘体验收口

> 2026-12-19 · `desktop-rune` 0.3.8 · 基线 `main` @ `df29684`（执行期间并行会话把移动端 1.1.0 合并进主分支，
> 本分支每步同步 `main`；代码提交 `2660269`，验收文档随最终 docs 提交入库）
> 快照：`anomalyco/rune` `dev` @ `774adeacf458b523b9d0695702c178c8fe8b0125`（2026-12-19 05:40 +1100；
> 会话初 `3132d20` → 先升 `5b19093e`（+23 提交）→ 收尾续升 38 提交到 `774adeac`；
> 最终 release 构建固定该 commit。交付前再次核对上游已推进到 `7d64c061`（+13 提交，Metal/DX12/Vulkan/wasm 池化与 X11 修复），
> 未纳入本轮构建以保持源码与 release 制品可复现一致，登记为下一轮升级项）
> 快照 `Cargo.lock` SHA-256：`961b066deeb73cb999a69833c4bbecbbdf93cf929bd321950cdd88841dab8012`（与上一轮一致，外部依赖图未变）

## 1. 结论

| 项 | 结果 |
| --- | --- |
| 技术栈版本 | 快照升级到上游 `dev` 当前最新 `774adeac`（会话初 `3132d20` → `5b19093e` → `774adeac`，共 61 提交；含 `rune-kit` markdown 修复与流式代码块、控件特性门控、`ColorSpan` 快速路径、跨窗 ink cache 共享、tracked read frame 池化、Windows UIA/NVDA 修复及 DX12/Vulkan/Metal encoders 池化、文本换行性能等）；`rune-kit` 启用 `menu` / `shell-layout` / `extra-widgets`；参考 CodeNomad / Darkline / opencode 的 rune 用法与动效/键盘/可访问性规则 |
| 构建与测试 | `cargo fmt --check` 通过；`cargo clippy --all-targets -- -D warnings` 通过；`cargo test --locked` **505 passed / 0 failed / 2 ignored**（+14 用例：491→505），连续两轮 `check.sh` 绿 |
| 无头与视觉 | 52 个 `SCENES` 场景 `1200×800` 全部退出 0 且 PNG 非空（52/52）；11 个关键场景 `900×640` / `800×600` 全部通过（11+11）；`markdown-tabs` 在三档尺寸 `--tree` 验证工具条恒为 66px 两行、源码视口不溢出（353px ≤ 380px 可用） |
| 功能对齐 | TOML 格式化 3 项配置；JSON↔CSV `|` 分隔符/类型推断/深展平；JSON 数组表格矩阵/首行表头/标量列/深展平；Cron 秒开关/上次执行/100 条；IPv4 子网划分；正则 U/R 标志与 Java/C#/Go 代码生成；文本比较忽略行尾；列表比较默认忽略大小写与可选计数；YAML 压缩档语义修正；颜色格式 auto/hex/rgb/hsl/hsv/cmyk/name；文件夹分析隐藏项过滤；编辑器树/标签右键复制路径/在资源管理器显示；命令面板弹窗当前工具 |
| 布局/体验 | Markdown 900/800 宽工具条孤行消除（窄宽文件动作收成图标）；大纲/分屏窄宽最小宽度收敛；整窗文件拖入反馈（目标工具提示 + `inert` 不拦 drop）；全部 `role("button")` 补齐 `.press_on_return()` 键盘激活 |
| 静态门禁 | `check-rune-parity --release` 23/23；`check-gpui-parity` 18/18；`three-shell-parity-report --check` 通过；`gen-gpui-i18n --check` 2342 keys 一致；`check-three-shell-external` 状态/声明一致（外部项仍 BLOCKED）；`git diff --check` 0 |
| 生产交付 | `release exe **70,707,200 B（67.43 MiB）** sha256 `273d1f1b…`；便携 zip **28,702,665 B（27.37 MiB ≤28MiB）** sha256 `4d7d17fb…`；NSIS Setup **21,447,860 B（20.45 MiB ≤24MB）** sha256 `ef01a395…`；SBOM 525 组件；`verify-portable --require-clean` 5/5；安装器契约 OK；静默安装→启动标题 `Qraft`→卸载全清；真窗单实例 110ms 退出、关闭退出码 0；性能 3 轮中位 external 92ms / firstFrame 45.6ms / RSS 69.87MB / idle CPU 0%（负载 88%→62% 实录）` |

## 2. 变更

### 2.1 快照与特性

- `apps/desktop-rune/Cargo.toml`：快照注释更新；`rune-kit` 增加 `menu`（标题栏/编辑器/侧栏/树/Markdown 标签右键菜单）、
  `shell-layout`（SplitPane）、`extra-widgets`（快捷键录制器等）特性；未启用 `studio` 大包。
- `apps/desktop-rune/scripts/fetch-rune-snapshot.sh`：固定 commit `774adeacf458b523b9d0695702c178c8fe8b0125`。
- `.refs/rune` 工作区清理后 `reset --hard 774adeac`（之前存在遗留脏状态），`fetch-rune-snapshot --check` 通过。
- 参考项目结论：CodeNomad 用 `rune::is_headless()` + `CpuFirst` + 按需特性裁剪；Darkline 的动效/减少动效/
  键盘可达性规则（退出约 0.15–0.25s、图标按钮同 `label`/tooltip、菜单危险项置底）与本壳既有实现一致并用于本轮审计；
  opencode 为同生态组件/主题来源。

### 2.2 Tauri 基准能力补齐（工具与壳层）

| 工具/能力 | 变更 |
| --- | --- |
| TOML 格式化 | 配置栏新增 缩进 2/4、等号对齐、键重排，透传 qraft-core `toml_formatter` 参数 |
| JSON ↔ CSV | 分隔符新增 `|`；按方向显示 首行表头 / 类型推断 / 深展平；运行层不再硬编码 infer/deep |
| JSON 数组到表格 | 新增 深展平/首行表头 配置；支持对象数组、二维矩阵（含首行表头）、标量数组（value 列）、混合项与 dot-path 展平；列名按语言生成本地化 |
| Cron 解析 | 新增 包含秒字段 开关（显式 5/6 段校验），输出 接下来/上次执行 两段，预览上限 50→100 |
| IPv4 子网 | 新增 划分子网 新前缀（0 关闭）；输出子网数/每子网可用主机/前 64 个子网网络与主机范围（超出标 `+N more`） |
| 正则工作台 | 新增 反转贪婪 (U) / CRLF (R) 标志；代码生成增至 Rust/JavaScript/Python/Java/C#/Go（复用共享 `regex_lab::codegen_inner`） |
| 文本比较 | 新增 忽略行尾差异，比较前把 CRLF/CR 归一为 LF |
| 列表比较 | 默认忽略大小写（对齐 Tauri `caseSensitive=false`）；新增 显示计数 开关（默认关闭，输出纯结果行） |
| YAML 格式化 | 第三档改为真正“压缩”语义/文案（不再把 Tab 映射到 Minify） |
| 颜色转换 | 输入格式补 自动识别 / HSV / CMYK / 命名颜色（后端 qraft-core 原本已支持） |
| 文件夹分析 | 新增 包含隐藏项 开关；扫描/搜索默认跳过点前缀与 Windows 隐藏属性条目（目录整棵剪枝） |
| 编辑器/壳层 | 文件夹树与文本标签右键菜单新增「复制路径」「在资源管理器中显示」（`Tx::reveal_path`）；命令面板/搜索新增「在新窗口打开当前工具」动作 |

### 2.3 布局、拖放与可访问性

- **Markdown 响应式**：`documents::render/tool_panel` 透传内容列宽；工具条固定两行——格式动作行 + 视图/主题/大纲/文件动作行，
  内容列 <620px 时文件动作收成图标按钮（保留 tooltip/label）；路径/标题按宽截断。900×640、800×600 `--tree` 实测
  `markdown-toolbar` 恒为 66px（两行），`markdown-source-editor` 353px 不再超出 382px 面板；大纲栏在窄宽收窄到 148/156px，
  内层分栏最小宽度降到 180px。
- **整窗文件拖放**：`on_drop_hover_within` 记录拖入状态与目标工具（当前文件类工具优先，否则按扩展名路由，否则文本编辑器），
  渲染居中提示卡（`drop-overlay` / `drop-overlay-card`，`inert()` 不拦截 drop，淡入/清除）；`on_drop_files` 同步清理状态。
- **键盘与焦点**：全部 `role("button")`（编辑器标签/树行/关闭按钮/PDF 页与标注删除/Office 工作表与幻灯片/工具页选择文件/JSON 文档关闭/
  标题栏菜单/欢迎页按钮/剪贴板忽略等）补齐 `.press_on_return()`；文档工具条四个按钮 helper 统一补齐。

### 2.4 测试（491 → 505）

- `tools::tests`：TOML 选项、JSON↔CSV 分隔符/推断/展平、Cron 秒与上次执行边界、IPv4 子网划分、正则 U/R 与三新语言、
  文本比较忽略行尾、列表比较默认与计数、颜色 HSV/CMYK/命名、YAML 压缩、文件夹隐藏项、JSON 数组表格多形态。
- `app_tests`：整窗拖放覆盖层渲染与清除、目标工具路由（当前工具优先/扩展名/文本编辑器兜底）。
- `ui::documents::responsive_tests`：窄宽工具条 compact 阈值边界。

## 3. 复现

```bash
cd apps/desktop-rune
bash scripts/check.sh                              # fmt --check + clippy -D warnings + test（505 passed / 2 ignored）
bash scripts/fetch-rune-snapshot.sh --check        # commit 774adeac + lock 指纹
cargo test --locked every_tool_opens_and_renders   # 46 工具冒烟 ×2
cargo build --locked && cargo build --release --locked --no-default-features
cd ../.. && node scripts/check-rune-parity.mjs --release
node scripts/check-gpui-parity.mjs
node scripts/three-shell-parity-report.mjs --check
node scripts/gen-gpui-i18n.mjs --check
```

## 4. 交付与性能验证

### 4.1 构建、打包与安装校验

- release 构建：`cargo build --release --locked --no-default-features` 退出 0，耗时 **38m 24s**（fat LTO）；`qraft-rune.exe` **70,707,200 B（67.43 MiB）**，
  sha256 `273d1f1ba29500f0bb744ae3aafeca110502adcc48695d9982022bfdc89e31b2`。
- 便携包：`node scripts/package.mjs` → `dist/Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip` **28,702,665 B（27.37 MiB ≤ 28 MiB）**，
  sha256 `4d7d17fbcfa7934209a7a35a88bd4ec14d475d547a91c3de85dcf6fe7a7cf9f6`；`verify-portable --require-clean` **5/5 OK**
  （SHA256、4/4 条目、FileVersion 0.3.8、VERSION.txt 版本/git/rune 快照/rustc、SBOM 525 组件 serial 一致）。
- NSIS 安装器：`package-installer.ps1 -Version 0.3.8 -Arch Amd64 -Makensis <NSIS 3.10>` 退出 0 →
  `dist/Qraft-0.3.8-Windows-Amd64-Rune-Setup.exe` **21,447,860 B（20.45 MiB ≤ 24MB 门禁）**，
  sha256 `ef01a3956c25e1f02bc26d8fa982c915e9a5a5eaa7b50b74ad9525d4dc725515`；`check-rune-installer.mjs` OK（扩展名 40 / ProgID `Qraft.Rune` / exe `qraft-rune.exe`）。
- 静默安装 smoke：`Setup.exe /S /D=<临时目录>` exit 0 → 目录含 `qraft-rune.exe`/`uninstall.exe`；安装版启动窗口标题 `Qraft` →
  `uninstall.exe /S` exit 0 → 安装目录已删除且 `HKCU\Software\cn.wait.qraft.rune` 不存在。
- SBOM：`dist/qraft-rune-sbom.cdx.json` 170,991 B，CycloneDX 1.5，**525 组件**，serial `urn:uuid:895647dc-17c3-5fc0-ad10-b1deadb6f072`。

### 4.2 性能采样（`scripts/three-shell-perf.ps1 -Shell rune -Rounds 3 -IdleSeconds 10`）

机器：AMD Ryzen 5 3600 6-Core / 31.9GB / Windows；采样时间 2026-12-19 03:38；`dist/rune-perf-round44-final.json`。

| 轮次 | externalMs | firstFrameMs | rssTreeMb | idleCpuPct | 进程数 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 3048（新二进制 Defender 首扫） | 62.2 | 69.23 | 0 | 1 |
| 2 | 76 | 45.6 | 70.60 | 0 | 1 |
| 3 | 92 | 38.5 | 69.87 | 12.81 | 1 |
| 中位 | **92** | **45.6** | **69.87** | **0** | 1 |

三项门禁（firstFrame ≤550ms / RSS ≤100MB / idle CPU ≤1%）满足；进程数恒 1。第 3 轮空闲 CPU 12.81% 为采样窗口内同机并行负载
（`LoadPercentage` 前 88% / 后 62%，并行会话 Gradle/压缩任务）尖峰，中位 0%，不伪称空载定稿；第 1 轮 external 3048ms 为新构建
Defender 首扫，后两轮 76/92ms。

### 4.3 真实窗口与单实例

- release 隔离数据目录启动：窗口标题 `Qraft`、非零窗口、模块列表无 `amdxc64.dll`/`d3d12.dll`（`CpuFirst::Only` 保持）；
  `CloseMainWindow` 后进程退出码 0。
- 单实例：主实例运行中启动第二进程，约 **110ms** 内 exit 0，主实例保持运行；卸载后无残留目录/注册表。
- 前端：本轮未修改 `apps/desktop-tauri` 前端；并行负载期间曾出现 3 个 `SearchDialog.test.tsx` 20s 超时（单文件复跑 27/27 通过），
  负载回落后在 `main` 复跑全量 `pnpm test`：**191/191 文件、2222/2222 用例通过**（exit 0，125.3s）。


## 5. 边界与未关闭审计项（如实登记）

已关闭（本轮）：TOML、JSON↔CSV、JSON 数组表格形态、Cron、IPv4 子网划分、正则 U/R 与六语言代码生成、文本比较忽略行尾、
列表比较默认/计数、YAML 压缩档、颜色格式、文件夹隐藏项、编辑器树/标签路径操作、命令面板弹出动作、Markdown 响应式布局、整窗拖放、按钮键盘激活。

仍保留的差距/边界（后续轮次继续，不在本轮伪造）：

- 编辑器本地文件历史弹窗/恢复/对比（`qraft-runtime` 已有 `FileHistoryStore`，本壳尚未接 UI）；标签多选对比与补丁导出。
- 文本比较多文档标签与交换两侧按钮（本轮已补忽略行尾）。
- 重复检测器结果表/统计/TSV 导出；文件夹分析结构化报告区（扩展名统计/文本指标/搜索按文件分组）。
- 全局搜索字段索引/锚点高亮/逐文件替换/分页；命令面板已补弹出当前工具。
- 图片类工具 Ctrl+V 剪贴板图片粘贴；单实例第二次启动转发文件参数。
- 设置面板不再提供 Tauri 的 7 主题网格/自定义取色/字号字重/历史条数与 JSON 缩进偏好（Linear 重构后有意收为
  跟随系统/亮色/暗色 + 固定 indigo，README 已校正，不再宣称 7 主题）；如需恢复须按 Linear 设计语言重新设计后再做。
- 上游 `dev` 为持续移动目标：本轮 release 固定 `774adeac`；交付前核对上游已到 `7d64c061`（+13 perf/GPU/wasm 提交），
  未再重建以避免制品与验收读数失配。
- 既有书面边界不变：Office 版式还原、Markdown WYSIWYG/完整 HTML、编辑器 LSP/Minimap/吸顶、PDF CMap/CJK、
  仅 Windows x64、签名/公证/NVDA/IME 真机外部阻塞。
