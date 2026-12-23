# 19 · desktop-nsh 第 66 轮验证记录：nsh nightly a6ab419 + 功能对齐 → UI 优化 → 性能优化（2026-12-24）

> 基线：`main` @ `d2e2b796`（`origin/main` 同步 0/0）；目标栈：**nsh nightly `a6ab419a`**（GitHub Release
> `nightly` 2026-12-23T17:20Z，较最新稳定 `v0.11.0` / `02c8f4f` 领先 122 提交；CLI 输出
> `nsh 0.11.0 (a6ab419 nightly 2026-12-23)`；nsh Kit = `nsh/base` 组件层，生成 Rust workspace
> `[patch.crates-io]` 把 `nsh-core` / `nsh-base` / `nsh-testing` / `nsh-updater` 等全部指向 `git rev=a6ab419`）。
> 计划：`prd/nsh-migration/18-round66-full-pipeline-plan.md`；账本：`.goal-loop-ledger.md`。

## 1. 交付内容（按阶段 / 节点）

| 阶段 / 节点 | 交付 | 证据 | 提交 |
| --- | --- | --- | --- |
| Phase 0 工具链 | 安装互联网最新 nsh nightly `a6ab419`（`nsh-windows-x86_64.zip` sha256 `7df3f8c0…d001`，覆盖 `%LOCALAPPDATA%\nsh\{bin,runtime}` 与 `~/.cargo/bin/nsh.exe`；`git config --global url."ssh://git@ssh.github.com:443/".insteadOf "https://github.com/"` 供 cargo 拉 nsh git rev）；CI/Release/视觉矩阵 workflow 改为下载校验 nightly zip + `GITHUB_PATH`，release audit 安装 Linux nightly；`check-nsh-parity` 强制 CLI 为 nightly；计划文档 + README 落盘 | `nsh --version` = `nsh 0.11.0 (a6ab419 nightly 2026-12-23)`；`nsh check` 0 类型错误；ext **283**；`nsh test` 基线 **340/341**（`global search groups hits…` 隔离复跑通过，登记为既有全量负载时序窗口）；parity **16/16** + theme + ledger | `08c7bb5c` → merge `ac97abcc` |
| N1.1 JSON 双引擎 | ext 新增 `logic/json_query.rs`（`jsonpath-rust 1.0` + `jmespath 0.5`）+ `json.query` 路由 + 5 项 Rust 单测；`json-formatter.tsx` 查询视图引擎分段（`json-engine-jsonpath` / `json-engine-jmespath`）、过滤/函数/错误文案、序号守卫与 160ms 防抖；i18n 复用生成表 | ext tests 全绿；`nsh check` 0；TSX 断言 JSONPath 投影 / JMESPath 过滤与 `length()` / 非法表达式错误 | `06d9cb3e` → merge `7e9129f6` |
| N1.2 正则速查 + 可编辑用例 | 移植 `regex-quick-ref.ts`（9 类 69 token、描述走生成表 `qr_*`/`ref_*`）；快速参考面板（搜索/分类折叠/点击追加/空态/关闭）；用例可编辑（描述输入、文本 multiline、`shouldMatch` 切换、删除、清空确认、空态、逐用例结果）；**修复既有缺陷**：`RegexTestCase` 后端 `rename_all = "camelCase"`，NSH 原用 `should_match` 导致 `regex.tests` 始终报 missing field `shouldMatch`、测试面板静默失效 | ext 无新依赖；TSX 断言速查搜索插入、编辑用例后 1✓/1✗ → 切换期望后 2✓/0✗、清空确认与空态 | 同上 |
| N1.3 媒体对比 | `logic/extra.rs` `image_data_uri` / `color_blindness_uri`；`handlers` `png_extra`（`originalDataUri`）与 `color_blindness_extra`（原图 + protanopia/deuteranopia/tritanopia 变体，复用所选模式避免重复渲染）；TSX 色盲 2×2 网格（逐图保存 + 空态居中）、PNG 原图/结果并排 + 节省 % + 保存原图、批量行节省 %、状态栏节省 %；`tFmt` 支持任意 `{{name}}` 占位符 | ext 新增 2 项 Rust 测试；TSX 断言 `blind-tile-*` ×4、`blind-save-*`、`png-original`/`png-result`/`png-saving`/`png-save-original` | 同上 |
| N1.4 哈希流式进度/取消 | ext `HashTask` 任务表 + `hash.start/poll/cancel` 路由（`ToolService::execute_stream` 64KB 分块、进度字节/百分比、取消令牌、历史落盘测试隔离）；`HashView` 文件通道改走流式：进度条/百分比/已处理字节/取消按钮，选文件即启动 | Rust 单测 `hash_stream_reports_progress_and_cancel`（256KB sha256 终态 64 hex + total=262144、立即取消仍达终态）；TSX 断言文件 sha256 精确值、取消按钮不残留 | 同上 |
| N1.5 修复类/工作区 | Base64 binary 解码从 `extra.base64+mime` 组装 data URI（修复图片预览空）+ 字节统计取 `extra.bytes`；PDF 页内标注按归一化坐标绝对定位渲染（`pdf-overlay-<page>-<idx>`，类型配色对比度自适应）；Markdown 大纲列表折叠接线（`outlineListOpen` 持久化字段 + 折叠按钮/空态） | TSX 断言 `pdf-overlay-1-0`、`md-outline-collapsed` 切换；Base64 既有用例保持通过 | 同上 |
| Phase 2 UI 优化 | 主滚动区统一 `smoothWheel`（侧栏 / PDF / Office / Markdown / 大文件 / 命令面板 / 搜索 / 更新说明）；命令面板与搜索条目、标题栏菜单与菜单项、设置下拉触发器接入 `motionMs` 过渡；侧栏工具与标签右键菜单接入 nightly `ContextMenu` `header` 槽、设置字体下拉接入 `Select` `header` 槽；工具头标题截断；哈希工具条窄窗 `flex-wrap` + 状态省略；色盲空态双向居中；PDF 标注按类型配色 | `nsh check` 0 类型错误；隔离 `nsh test` 全量 **352 passed / 0 failed**（1m03s）；定向受影响 8 用例通过 | `92c5655b` → merge `83edfebf` |
| Phase 3 性能与交付 | 消除 `editor-large.tsx` effect 内写 signal（索引入口与可见窗口 `kickLoad` 延迟到 effect 外，14+1 条告警清零）；新增 `charCount`（Unicode 码点缓存）替换 9 处渲染期 `Array.from(text).length`；`utf8Bytes` / `byteLength`（Markdown/Editor）按输入缓存；JSON 输出 `JSON.parse` 与精度扫描按输入缓存；编辑器搜索按（查询/选项/文档引用）缓存 + 逐文档行拆分 WeakMap + matcher 缓存；哈希取消显式结束会话运行态；搜索/历史全量负载时序用例加 15–20s 等待窗口；release 重建/打包/门禁（见 §2–§3） | 见 §2 / §3 | `perf(nsh): 缓存渲染派生并完成 nightly release 交付` → merge main |

## 2. 验证结果

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| 类型检查 | `cd apps/desktop-nsh && nsh check` | `✓ No type errors`（nsh nightly a6ab419，TypeScript 7） |
| 无头测试（隔离） | 隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 临时 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE`：`nsh test` | **352 passed / 0 failed**（Rust 291 + TSX 61，1m09s；Phase 1 / Phase 2 / Phase 3 各复跑全绿；Phase 3 测试无 `warn a signal was written in an effect`） |
| Ext Rust | `cd ext/qraft-native && cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test --locked` | fmt/clippy 通过；**291 passed / 0 failed**（新增 8 项：json_query 5 / extra 1 / handlers 1 / bridge hash 1） |
| 静态对齐 | `node scripts/check-nsh-parity.mjs` / `check-nsh-theme.mjs` / `check-nsh-ledger.mjs` | **16/16**（含 CLI nightly 断言）；7 套预设 × 35 token WCAG 通过；台账 46/46 · 101 行 · 94/7/0 = 6.9% |
| Release 包 | `nsh package --target windows --out .nsh/out` → `NSH_UPDATER_SECRET_KEY=… node apps/desktop-nsh/scripts/package-windows.mjs --skip-build` | 首建 release runner **16m39s**（nightly crates 新编译），`Qraft.exe` **55,800,320 B（53.22MiB）**，TSX bundle **729.3 KB js / 821.5 KB bytecode**；TSX-only 重打包 runner 缓存 **4.3s**；便携 zip **21,738,818 B（20.73MiB，sha256 efb21d2e…2aa7）**；更新归档 **23,222,411 B（22.15MiB）**；Setup **16,513,181 B（15.75MiB，sha256 226b1529…48bdc）**；SBOM **479 组件**；`latest.json` + `latest.json.sig` 签名成功 |
| 发版资产校验 | `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | **PASS**（9 资产哈希/清单/SBOM/签名清单/Setup 全部一致） |
| 性能门禁 | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round66-nsh.json -Enforce` | 5 轮 startup **447.1 / 361.6 / 408.8 / 392.4 / 408.2 ms** → 中位 **408.2 ms**（≤550）；RSS 80.49 / 80.21 / 80.35 / 80.22 / 79.96 → 中位 **80.22 MB**（≤100）；空闲 CPU **0%**（≤1%）→ **BUDGET_OK**（首跑在 33–43% 外部构建负载下 883.7ms 未达，负载回落复测通过并留档 `dist/perf-round66-nsh.json`） |
| 长会话门禁 | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r66.json -Enforce` | rounds=3 / samples=41，start 48.23MB / peak 80.55MB / steadyStart 80.48MB / end 80.46MB，稳态增长 **-0.02MB（-0.02%）**、尾部极差 0.09MB → **PASS** |
| 视觉矩阵 | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` 与 `-Shell nsh -Baseline dist/visual/baseline` | **16/16** 截图非空（8 场景 × 100%/80%，30–73KB），基线已提升，RMSE 复比 **16/16 PASS（0%，阈值 2.5%）**；本地目检 welcome-100 / settings-80 / palette-80 布局/截断/层级正常 |
| UIA 走查 | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r66.json` | nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True（非 NVDA；外部 NVDA/真机 IME 维持 BLOCKED） |
| 外部 gate | `node scripts/check-three-shell-external.mjs` | 状态声明一致（PASS 0 / FAIL+BLOCKED 13 / 共 13） |

## 3. 发行包构建与性能读数

- **Release 构建**（`cd apps/desktop-nsh && nsh package --target windows --out .nsh/out`，2026-12-24，nsh nightly `a6ab419`）：
  release runner **16m39s**（nightly git rev crates 首次全量编译 + fat LTO）；TSX bundle **729.3 KB js / 821.5 KB bytecode**（476ms）；
  `Qraft/Qraft.exe` **55,800,320 B（53.22 MiB）**（sha256 `836d10e0…1029`）；更新归档 `Qraft-0.3.8-windows-x86_64.zip`
  **23,222,411 B（22.15 MiB）**；TSX-only 变更重打包（runner 缓存）**4.3s**。nsh 同步产出 `Qraft-setup.exe`（55.8MB exe 的安装器）。
- **便携打包与签名**（`NSH_UPDATER_SECRET_KEY=C:/Users/wait/.config/qraft/qraft-updater.secret node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh`）：
  便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip` **21,738,818 B（20.73 MiB）**（sha256 `efb21d2e…2aa7`）；
  `latest.json` + **`latest.json.sig`** + `latest-nsh.json` + CycloneDX 1.5 SBOM（**479 组件**）+ `SHA256SUMS.txt`（9 资产）。
- **NSIS 安装器**（`package-nsh-installer.ps1 -Makensis C:/Users/wait/AppData/Local/tauri/NSIS/makensis.exe`，40 扩展名 OpenWith 关联，未签名）：
  `Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe` **16,513,181 B（15.75 MiB）**（sha256 `226b1529…48bdc`），已登记 `SHA256SUMS.txt`。
- **资产品校验**：`node scripts/check-nsh-release-assets.mjs --dir dist/nsh` → **PASS**（9 资产哈希/清单/SBOM/签名清单/Setup 一致）。
- **性能**（`scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Out dist/perf-round66-nsh.json -Enforce`）：startup
  447.1 / 361.6 / 408.8 / 392.4 / 408.2 ms → 中位 **408.2 ms**（门槛 550）；RSS 80.49 / 80.21 / 80.35 / 80.22 / 79.96 MB
  → 中位 **80.22 MB**（门槛 100）；空闲 CPU **0%**（门槛 1%）→ **BUDGET_OK**（对比第 65 轮 453.5ms / 79.72MB / 0%，
  启动中位下降 45.3ms；RSS 略升 0.5MB）。首跑在外部 workspace 构建负载（33–43%）下中位 883.7ms 未达门槛，
  负载回落复测通过。
- **长会话**（`scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Out dist/nsh-long-session-r66.json -Enforce`）：
  rounds=3 / samples=41，start 48.23MB / peak 80.55MB / steadyStart 80.48MB / end 80.46MB，稳态增长 **-0.02MB（-0.02%）**、
  尾部极差 0.09MB → PASS。
- **视觉矩阵**（`scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` 与 `-Baseline dist/visual/baseline`）：
  8 场景（welcome/editor/markdown/pdf/office/settings/palette/about）× 2 宽度 = **16/16 截图非空**
  （30,218–72,492 B），基线已提升 `dist/visual/baseline`，RMSE 复比 **16/16 PASS（0%，阈值 2.5%）**；本地目检
  welcome-100 / settings-80 / palette-80 排版、层级、截断与焦点样式无异常。
- **UIA 走查**（`scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r66.json`）：nodes=81 / interactive=51 /
  unnamedInteractive=0 / passed=True（非 NVDA；外部 NVDA/真机输入法仍 BLOCKED）。
- **性能优化落地**：`editor-large.tsx` 索引入口与可见窗口 `kickLoad` 延迟到 effect 外（全量测试 `warn a signal was
  written in an effect` 由 15 条降为 0）；`charCount` 缓存替换 9 处渲染期 `Array.from(text).length`；
  `utf8Bytes` / Markdown·Editor `byteLength` 按输入缓存；JSON 输出解析与精度扫描按输入缓存；
  编辑器搜索按（查询/选项/文档引用）缓存 + 逐文档行拆分 WeakMap + 正则 matcher 缓存；哈希取消显式复位会话运行态
  并后台清理任务表。

## 4. 关键说明与边界

- **工具链 nightly**：本机 GitHub 直连下载超时，nightly zip 经 `gh-proxy.com` 镜像下载并核对官方 `sha256`
  （`7df3f8c0…d001`）；cargo 拉取 nsh git rev 通过全局 git `insteadOf` 走 `ssh://git@ssh.github.com:443`。
  CI/Release/视觉矩阵 workflow 改为在 runner 上直接下载 GitHub `nightly` 发布 zip 并校验，release audit job
  补 Linux nightly 安装，`check-nsh-parity` 拒绝非 nightly CLI。
- **既有缺陷修复**：`regex.tests` 用例运行此前因 NSH 前端用 `should_match`（后端 serde camelCase 期望
  `shouldMatch`）始终失败且被静默吞掉；本轮可编辑用例上线时暴露并修复（camelCase 字段 + 用例可编辑 +
  结果/空态/清空确认）。
- **仍登记边界**（未冒称完成）：Markdown 粘贴图片落盘/打印/HTML 导出保真；PDF 加密读取与页级缩略图；
  Base64 音视频/PDF 内嵌播放（MIME 卡片 + 另存）；Office Word 编号类型/超链接/分页/页眉页脚与旧二进制格式版式还原；
  编辑器标签对比双向编辑/与磁盘对比/批量关闭；全局搜索专用视图区块锚点（审计确认 Tauri 147 锚点 / NSH 0）；
  NVDA/真机 IME、Authenticode 签名、真实 Release 端到端、非 Windows 资产维持 BLOCKED。
- 本次未改 Tauri 冻结参考壳；Tauri 基准审计只读（Explore 审计覆盖壳层 / 工具 / 4 工作区），全部实现落在
  `apps/desktop-nsh`（TSX + `ext/qraft-native`）。
