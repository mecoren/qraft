# 00 · desktop-nsh 端到端实施计划（N0–N6）

> 注：2026-12-18 起的 N9 收口（Tauri 业务能力全对齐与生产级交付）计划、矩阵与验收见
> `04-n9-parity-completion-plan.md`；最新状态与读数回填在 `02-alignment-report.md` §8、
> `03-verification-log.md` §9 与仓库根 `.goal-loop-ledger.md`「desktop-nsh N9」。
> 2026-12-20 的 N11（Tauri 基准功能缺口 12 项补齐与生产交付）见 `06-n11-parity-gap-plan.md`，
> 读数见 `02-alignment-report.md` §10、`03-verification-log.md` §11 与账本「desktop-nsh N11」。
>
> 目标：在 `apps/desktop-nsh` 用最新 **Native Shell (nsh) 0.10.0** 与 **nsh Kit**
> （`nsh-core 0.10.0` + `nsh-base 0.10.0`（`editor` / `highlight` / `math`））交付 Qraft 的第四原生壳，布局与信息架构
> 对齐 Qraft GPUI / Tauri，组件工艺、动效与运行时质量以本机 Argus 为唯一基准，
> 功能覆盖 46 个工具并接入与 GPUI / Tauri 同构的发版流程。
>
> 基线：`main` `cd8f168`（三壳收官）。参考项目：`D:\DevTools\project\refproj\Argus`
> （只读，仅作令牌 / 几何 / 动效 / 性能口径参考，不拷贝 AGPL 源码与资源）。
> 框架样例：`D:\DevTools\project\omnipass\apps\desktop-nsh`（nsh Rust 壳编码范式）。

## 0. 口径与不可变约束

1. **框架**：应用只依赖 `nsh-core`、`nsh-base`（nsh Kit）、`nsh-platform-windows`
   及业务 / 算法 crate；不引入 React、Tauri、GPUI、egui、iced、Slint、Fluent 等
   任何其它 UI 框架或第三方组件库。
2. **布局**：Qraft GPUI / Tauri 是内容布局真相源——1200×800 默认窗口、
   32 px 标题栏、224 / 56 px 侧栏、欢迎页工具网格、工具页 `px-3 pt-2 pb-3` 留白、
   7 套 Qraft 主题、中英双语。
3. **工艺**：Argus 是组件与运行时质量基准——83 / 167 / 250 ms 节拍、
   `ease-out / ease-enter / ease-move` 曲线、即时 hover/press 反馈、焦点环、
   工具卡 200 ms 上浮 / 描边 / 阴影过渡、单进程无 WebView、低 RSS / 低空闲 CPU。
4. **功能**：46 个工具 + 设置 + 扩展页全部有入口且可执行；后端 10 个工具直连
   `qraft-core` 执行器，纯前端工具与 GPUI 共享 `apps/desktop-gpui/src/logic/`
   纯逻辑（`#[path]` 单一源），不得用「即将推出」占位冒充实现。
5. **数据**：复用 `%APPDATA%\cn.wait.qraft\config.json` / `history.jsonl`；
   `prefs.json` 与 `config.json.tool_prefs.shell_ui` 双向同步，最后写入者胜出；
   不破坏已发布字段，未知字段原样保留。
6. **协作**：每个阶段独立分支 `nsh/nX-*` → 门禁通过 → 单行 Conventional Commits
   → `--no-ff` 合回 `main`，保证 `main` 随时可构建运行。

## 1. 阶段与原子节点

| 阶段 | 节点 | 交付内容 | 验收条件（Oracle） | 预估 |
| --- | --- | --- | --- | --- |
| N0 基础 | N0.1 | 本计划、分支、`.goal-loop-ledger.md` 记账 | 文档入库；分支自 `main` 切出 | 0.5 h |
| N0 基础 | N0.2 | `apps/desktop-nsh` 独立 Cargo workspace；`nsh-core/nsh-base/nsh-platform-windows = 0.10.0`；`qraft-core`/`qraft-runtime` 路径依赖 | `cargo metadata` 确认 nsh 0.10.0；`cargo check` 退出 0 | 1.5 h |
| N0 基础 | N0.3 | 目录单一源：`#[path]` 复用 GPUI `catalog/generated.rs` 与 `i18n/generated`；`scripts/gen-nsh-catalog` 口径说明 | 目录 48 条（46 工具 + 2 特殊页），中英齐全 | 0.5 h |
| N0 基础 | N0.4 | 主题（7 套 Qraft 调色板 + 明暗 + 自定义强调色）、令牌、动效常量、自绘 nsh Kit 基座 | 主题 / 令牌 / 动效单测通过；颜色端点精确 | 1.5 h |
| N0 基础 | N0.5 | 入口 `main.rs`、`--smoke` / `--list-tools` / `--version` CLI；基础窗口可启动 | debug build 退出 0；`--list-tools` 输出 46；`--smoke` 退出 0 | 1 h |
| N1 壳层 | N1.1 | 32 px 自绘标题栏：Logo + Qraft + 当前工具名 + popout 占位 + 原生窗控 + 拖拽/双击 | 启动截图核对高度与居中；拖动/最大化正常 | 1.5 h |
| N1 壳层 | N1.2 | 224 / 56 px 侧栏：所有工具、固定编辑器、8 分类、收藏、最近、搜索、底部扩展/设置/关于；折叠态 rail | 搜索过滤、分类展开、收藏切换、最近置顶可用；键盘可达 | 2.5 h |
| N1 壳层 | N1.3 | 欢迎页：Hero、4 KPI、最近/收藏、分类工具卡网格、反馈栏；窗口 <1024 两列 KPI | 空收藏/最近隐藏；窗口尺寸变化列数正确 | 2 h |
| N1 壳层 | N1.4 | 全局浮层：命令面板（Ctrl+K/Ctrl+P）、全局搜索（Ctrl+Shift+F）、设置（7 主题/语言/字体/动效/数据）、关于、历史、扩展 | 浮层焦点/关闭/Esc 可用；设置即时生效并持久化 | 3 h |
| N1 壳层 | N1.5 | 快捷键表、Toast、空态、焦点环、工具卡 200 ms 动效、减少动效开关 | 快捷键冒烟；减少动效下动画静止；Toast 5 s 消失 | 1.5 h |
| N2 引擎 | N2.1 | 工具会话 store：按 toolId 保留输入/输出/配置；执行状态、错误、耗时；复制/清空/撤销 | 切换工具保留会话；执行中重复触发被拒绝 | 1.5 h |
| N2 引擎 | N2.2 | `ToolService`：Tokio runtime + `qraft_core::ToolExecutor`，超时/取消/panic 隔离；历史写 `history.jsonl` | 10 个 backend tool 直连执行通过；历史落盘 | 1 h |
| N2 引擎 | N2.3 | 工具页标准布局：配置栏（caption 行）+ 左右分栏（输入/输出或参数/结果）+ 空态双向居中 | 46 工具共享布局契约；小输入可用 | 1.5 h |
| N2 引擎 | N2.4 | 首批核心工具：Base64、JSON、文本处理、哈希、UUID/ULID/NanoID、Password、Lorem、HMAC、Regex、Timestamp、Color、JWT、TOML、Basic Auth、HTML、GZip | 每工具样例输入输出断言通过 | 3 h |
| N3 覆盖 | N3.1 | 编解码/格式化/生成器补齐：证书解码、公钥解析、XML/YAML/SQL 格式化、XSD、OTP、AES、Cron | 每工具样例输出 / 错误分支断言 | 3 h |
| N3 覆盖 | N3.2 | 转换器补齐：IPv4 子网、IP 解析、JSON↔CSV、JSON 表格、进制转换、颜色转换 | 样例断言 + 空输入提示 | 2 h |
| N3 覆盖 | N3.3 | 文本/编辑器：比较、列表比对、重复行、目录分析（backend）、文本编辑器（本地文件打开/保存）、Markdown 预览/导出、PDF 文本/元数据/提取/合并、Office 读取/导出 | 文件选择器路径授权后可读写；文档工具样例可读 | 4 h |
| N3 覆盖 | N3.4 | 图像 / 媒体：图片元数据、图片转换、PNG 压缩、色盲模拟、二维码编解码、视频转 GIF（支持格式明示） | 图片样例往返成功；错误清晰 | 3 h |
| N3 覆盖 | N3.5 | 46 工具 release 冒烟：`--smoke-tools` 逐工具执行，FAIL 0；两轮复跑 | `TOTAL 46 FAIL 0` ×2 | 1 h |
| N4 平台 | N4.1 | `prefs.json` + `config.json.tool_prefs.shell_ui` 双向同步，兼容已发布数据；7 主题 + 自定义强调色；中英切换 | 往返 / 冲突时间戳用例通过；重开窗口还原 | 2 h |
| N4 平台 | N4.2 | 窗口状态记忆（位置/尺寸/最大化）、单实例、`--fps` 帧统计、更新检查（GitHub latest.json，只读校验） | 重启还原窗口；第二实例退出；无遥测 | 2 h |
| N4 平台 | N4.3 | 字体/字号/字重档位、剪贴板复制、文件打开/保存/拖入路径校验 | 设置变更即时生效；敏感内容不落盘 | 1.5 h |
| N5 发版 | N5.1 | `scripts/bump-version.sh` 纳入 `apps/desktop-nsh/Cargo.toml`；版本 7 处一致校验 | bump 干跑/校验通过；`verify-release-tag` 覆盖 nsh | 1 h |
| N5 发版 | N5.2 | `scripts/package-nsh-portable.mjs`：exe + 便携 zip + `latest-nsh.json` + `SHA256SUMS.txt`；Windows NSIS 安装器契约 | release 产物齐全；哈希重算通过 | 2 h |
| N5 发版 | N5.3 | `.github/workflows/ci-nsh.yml`（fmt/clippy/test/parity + Windows 构建 + 工具冒烟）、`release-nsh.yml`（tag 校验 + 便携包 + 安装器 + SHA256 + 草稿 Release） | YAML 解析通过；本地等价脚本全绿 | 2 h |
| N5 发版 | N5.4 | `prd/nsh-migration/01-release-process.md`：版本、构建、多平台、验收、rc 灰度、正式发布、回滚；`02-alignment-report.md` 常态化对标口径 | 文档与脚本 / workflow 逐项对应 | 1 h |
| N6 验证 | N6.1 | `scripts/check-nsh-parity.mjs`：版本、目录 46/46、禁第三方 UI、双语、布局/动效常量、发版资产、CI 接线、能力边界 | 报告 PASS，退出 0 | 1.5 h |
| N6 验证 | N6.2 | 性能脚本 `scripts/nsh-perf.ps1` + 基线：启动、RSS、空闲 CPU、输入延迟；与 GPUI / Argus 同机对照 | 3 轮记录；门禁阈值通过 | 2 h |
| N6 验证 | N6.3 | 全量门禁：nsh fmt/clippy/test/release、根 workspace cargo、前端 prettier/lint/typecheck/test、文档账本、两轮冒烟；清理临时文件；提交合并 | 所有检查退出 0，报告落盘 | 2 h |

## 2. 预估总工期

约 **44–50 小时**（单人连续开发口径）；本次自动化执行按 N0→N6 顺序推进，
每个阶段完成即提交并合入 `main`。实际耗时与偏差在各阶段完成时回填到
`03-verification-log.md` 与 `.goal-loop-ledger.md`。

## 3. 验证命令（本地等价 CI）

```bash
# desktop-nsh（TSX 混合壳 + ext/qraft-native Rust nshm）
cd apps/desktop-nsh/ext/qraft-native
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked

cd ../..
nsh check
QRAFT_APP_IDENTIFIER=cn.wait.qraft.test nsh test
nsh build --release
nsh package --target windows --out .nsh/out

# 仓库根（后端 workspace）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked

# 前端全量
cd apps/desktop-tauri
pnpm prettier --check "src/**/*.{ts,tsx,css}"
pnpm lint
pnpm typecheck
pnpm test

# 对齐与发版门禁
cd ../..
node scripts/check-nsh-parity.mjs
node scripts/verify-release-tag.mjs v<ver> --skip-git
node apps/desktop-nsh/scripts/package-windows.mjs --skip-build \
  --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh
node scripts/check-nsh-release-assets.mjs --dir dist/nsh
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3
```

## 4. 能力边界登记规则

任何无法在 nsh 壳中与 GPUI / Tauri 100% 等价的能力（例如浏览器级 WYSIWYG、
Monaco LSP、系统安装器签名、非 Windows 平台）必须登记在
`prd/nsh-migration/02-alignment-report.md` 的「已登记边界」表中，注明原因、
替代路径与验收口径；**不得静默缺失，也不得用假 UI 冒充完成**。

## N7 升级 nsh 0.10 与工作区补齐（2026-12-17）

| 节点 | 交付内容 | 验收 |
| --- | --- | --- |
| N7.1 | `nsh-core/nsh-base/nsh-platform-windows/nsh-testing` 从 0.9.0 升至 0.10.0；启用 `nsh-base` 的 `editor`/`highlight`/`math` 特性；新增 `hayro 0.10`、`mermaid-svg 0.8`；移除未使用依赖 `chrono-tz`/`toml` | `cargo check --locked` 0 错；parity 版本门禁 0.10.0 |
| N7.2 | 文本编辑器工作区：多标签、打开编辑器侧栏、nsh-base `Editor` 语法高亮、查找替换、软换行、字号、状态栏、脏关闭三选、`editor-workspace.json` 与 GPUI 同格式持久化 | `editor_ws` 单测 + 真实窗口截图 |
| N7.3 | Markdown 工作区：标签、源码/分屏/预览、大纲联动、5 主题、Mermaid→SVG、TextView KaTeX、HTML/Markdown 导出、`markdown_preview_docs_v1`/`markdown_editor_ui_v1` 持久化 | 4 单测 + 真实窗口截图 |
| N7.4 | PDF 工作区：多标签、hayro 后台栅格化 + 位图缓存、缩放/翻页/适合宽度、文本视图、AcroForm 表单、叠加标注、提取/合并/页面 PNG/文本导出 | 4 单测（含样例 PDF 渲染）+ 真实窗口截图 |
| N7.5 | Office 工作区：多标签、docx 段落编辑写回、xlsx 单元格编辑/xlsx 导出/CSV、pptx 大纲、旧格式提示 | 2 单测 + 真实窗口截图 |
| N7.6 | 原生文件交互：`pick_paths`/`pick_save_path`/文件夹选择、窗口文件拖放、按扩展名路由、HKCU 文件关联注册/撤销、NSIS 40 扩展名关联、popout 独立窗口 | 3 单测 + 真实窗口 popout 双窗口验证 |
| N7.7 | 壳层：更新弹窗（latest.json 白名单）、设置界面缩放档位、文件关联区、样例按钮、保存结果、图片预览、剩余动效时长接入 `reduce_motion()` | 真实窗口截图 + 在线更新检查 |
| N7.8 | 文档/门禁：parity 10/10（新增 0.10 能力接线检查）、README/对齐报告/验证日志/台账更新、i18n 中英 431 条补充 | `check-nsh-parity` 10/10 |

## N8 全面 TSX 化与 nsh 0.10.1（2026-12-18）

> 目标：按最新 nsh 官方定位（应用层默认 TSX，重计算/系统能力用 Rust nshm）把 desktop-nsh
> 从纯 Rust 重写为 TSX 界面 + `ext/qraft-native` Rust nshm 混合结构；升级到 crates.io / CLI
> 最新 `0.10.1`；以 Tauri / 旧 NSH 页面为基准完整复刻功能与 Linear 设计语言。

| 节点 | 交付内容 | 验收 |
| --- | --- | --- |
| N8.1 | 升级 nsh CLI 与 crates 到 `0.10.1`（`cargo install nsh-cli --version 0.10.1 --locked`）；`nsh.json` 增加 `"nsh": ">=0.10.1"`、`features: ["editor","highlight","math"]`、`theme.json`、窗口配置、单实例、`ext/qraft-native` 路径 nshm 依赖 | `nsh --version` = 0.10.1；`nsh check` 0 错；parity 校验 0.10.1 |
| N8.2 | Rust nshm `ext/qraft-native`：复用纯逻辑/GPUI prefs/qraft-core/qraft-runtime，新增 JSON 路由桥（bootstrap/工具执行/文件对话框/工作区持久化/PDF/Office/Markdown/更新检查/文件关联/窗口态）与 219 项 Rust 测试（含 46 工具样例冒烟） | `cargo fmt/clippy/test` 通过 |
| N8.3 | TSX 壳层：`App.tsx` + `src/`（`state/catalog/i18n/theme/shell/sidebar/welcome/overlays/pages/tool-view/tool-session/workspace-chrome` + 4 工作区），完整复刻旧壳 32px 标题栏 / 224-56 侧栏 / 欢迎页 / 工具页 / 命令面板 / 全局搜索 / 设置 / 关于 / 扩展 / 历史 / 更新 / Toast / 快捷键 / 拖放 / popout | `nsh test` 9 个 TSX 用例 + 真实窗口截图 |
| N8.4 | 四大 TSX 工作区：编辑器（`nsh/base` Editor + 侧栏 + 查找替换 + 持久化）、Markdown（Editor + TextView + 大纲 + 主题 + Mermaid + 导出）、PDF（hayro 渲染 data URI + 表单 + 标注 + 页面操作）、Office（docx 段落/xlsx 网格/pptx 大纲 + 导出） | `nsh test` 覆盖 + 真实窗口截图 |
| N8.5 | 主题/动效：`theme.json` + `theme.ts` 输出 Linear light/dark 全 token；`setTheme` 仅字体变更时调用，外观 `setColorScheme` 原生切换；减少动效 → 过渡 0ms；补全 7 个缺失 Lucide 图标 | 主题切换视图样式断言 + 截图 |
| N8.6 | 发版链路：`package-windows.mjs` 改为 `nsh package --target windows` 产物打包（Qraft/Qraft.exe + nsh/）；NSIS 安装器安装目录包并保留 40 扩展名注册；`check-nsh-parity.mjs` 重写为 TSX 混合版 10 项；bump/verify 改读 `nsh.json`；CI/Release workflow 改为 nsh 0.10.1 + ext cargo + `nsh check/test/build/package` | parity 10/10；CI 等价门禁；`nsh package` + 便携包/资产校验 |
| N8.7 | 真实窗口走查与性能：welcome/settings/about/markdown/pdf/office/editor 截图核对；`nsh-perf.ps1` 对 release 打包 exe 采样 3 轮（启动/RSS/空闲 CPU） | 截图核对通过；release 包 `Qraft.exe` 67.83 MiB、便携 zip 27.51 MiB、资产校验 PASS；性能中位启动 472 ms / RSS 80.90 MB / 空闲 CPU 0% `BUDGET_OK` |

## N9 / N10 后续轮次

- N9（Tauri 业务能力全对齐，2026-12-19）：见 `04-n9-parity-completion-plan.md`、`03-verification-log.md` §9。
- N10（Tauri 功能零缺位与生产级交付，2026-12-20）：见 `05-n10-full-delivery-plan.md`、
  `02-alignment-report.md` §9、`03-verification-log.md` §10。节点摘要：
  - N10.1–N10.3：17 个通用面板工具全部改专用 TSX 视图（格式化/校验 5、生成器 6、编解码/媒体 6）。
  - N10.4：Markdown `RichEditor` 所见即所得；文本比较与编辑器 Tab 对比统一 `DiffView`。
  - N10.5：大文件流式行窗口只读查看器 + 本地文件历史快照/对比/恢复/清空。
  - N10.6：目录树、编辑位置历史、命名风格、全量快捷键、标题栏 File/View 菜单、标签拖拽排序。
  - N10.7–N10.8：`nsh/updater` 更新链路、历史页 `List` 虚拟化、文件夹分析流式进度取消、
    图片批量另存目录、5 套色板对齐、原语采纳与布局/动效优化。
  - N10.9：CycloneDX 1.5 SBOM、`latest.json`（`nsh update-manifest`）、资产校验、parity 12/12、
    release 打包/便携包、性能 3 轮、全量门禁与文档回填。
