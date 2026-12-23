# 17 · desktop-nsh 第 65 轮验证记录：nsh 0.11.0 + 功能对齐 → UI 优化 → 性能优化（2026-12-24）

> 基线：`main` @ `ac57d422`（远端分支均 0 ahead 已合入）；目标栈：**nsh 0.11.0**（GitHub Release `v0.11.0`
> 2026-12-23T11:51Z，tag `02c8f4fba`，较 nightly `58f2f64` 更新；crates.io `nsh-cli`/`nsh-core`/`nsh-base`/
> `nsh-updater`/`nsh-testing` 均为 `0.11.0`；nsh Kit 即随 nsh 分发的 `nsh-base` 组件层）。
> 计划：`prd/nsh-migration/16-round65-full-pipeline-plan.md`；账本：`.goal-loop-ledger.md`。

## 1. 交付内容（按节点）

| 阶段 / 节点 | 交付 | 证据 | 提交 |
| --- | --- | --- | --- |
| Phase 0 | `nsh-cli 0.11.0` 安装（`cargo install nsh-cli --version 0.11.0 --locked --force` → `nsh 0.11.0 (02c8f4f)`）；`nsh.json >=0.11.0`、ext `nsh-core 0.11.0`（lock 连升 `nsh-macros 0.11.0` / `taffy 0.17.0`）；`files.rs` 迁移 `file_dialog()`（open_file/open_files/open_folder/save_file）；14 个 TSX 文件 Input 统一 `autoCorrect={false}`；CI/Release/视觉矩阵 workflow、parity、打包/SBOM/README 口径同步 0.11.0；生成全流程计划与三路 Tauri 基准差距审计 | `nsh 0.11.0 (02c8f4f)`；`nsh check` 0；ext fmt/clippy/test **278**；隔离 `nsh test` **326** ×2；parity 16/16 | `75b26c1c` → merge `a91bf2c5` |
| N1.1 壳层 P1 | 折叠 rail 分类点击展开侧栏并展开分类；Esc 关闭浮层 / 退出历史与扩展页且不再清空工具输入；字重档位通过根视图 `font-[300..700]` 类继承生效 + 字号/字重按钮 `accessibilityState.selected`；全局搜索索引扩至 27 个设置字段 + 46 工具×3 区块（配置/输入/输出），默认文本模式与重开重置选项，`SearchAnchor`/`PreferenceRow` 锚点 `reveal()` 滚动高亮，工具设置子页签切换（`selectSettingsToolTab`） | `nsh check` 0；隔离 `nsh test` **329**（新增 rail/Esc、字重、搜索字段/子页签/区块锚点 3 用例） | `0aef97d5` → merge `6b0ee915` |
| N1.2 工作区 P1 与行为缺陷 | Office 网格上限 2000×100 + 按滚动窗口虚拟化（跨窗合并单元格保留）；工作簿只允许另存为新文件（禁止覆盖原工作簿 + 截断提示）；编辑器持久化 `mtimeMs`/`languageAuto`（Rust `WorkspaceTab` + load/save），超限草稿整份剥离且恢复时按磁盘静默重读；Close All 非固定标签整批确认关闭（保留固定标签、隐藏保存按钮）；外部修改 Dismiss 记录基线不再 4s 重现；保存并关闭先更新元数据再入 `recentlyClosed`；Markdown 切换/关闭/新建标签清理 rename/conflict 条 | `nsh check` 0；ext fmt/clippy 通过 + 新增 Rust `editor_workspace_roundtrips_mtime_and_strips_oversized_draft`；隔离 `nsh test` **335**（新增 5 用例） | `9f9392c3` → merge `549f31d2` |
| N1.3 工具对齐 | OTP TOTP 跨周期自动重算；证书新增 X.509 扩展解析（basicConstraints/keyUsage/extKeyUsage/SAN/SKI/AKI/策略/CRL URI）+ ASN.1 树 dump（≤240 行）；公钥新增 RSA 模数/指数/位长、EC 曲线/点坐标、Ed25519 原始字节与 PKCS#8 解包；Base64 输出字节统计、`[offset=N]` 行列定位与跳转、音频/视频/PDF MIME 卡片与另存入口；文本处理真实句/段/UTF-8 字节统计；Cron `count` 输入 + 2 预设（共 8 条）；JWT `iat/exp/nbf` 时间条；JSON↔CSV 下载默认名/过滤器、JSON 表格 CSV/TSV 双导出 + 200 行渲染上限提示 | `nsh check` 0；ext fmt/clippy 通过 + 新增 Rust `certificate_dump_lists_extensions_and_asn1` / `public_key_dump_reports_rsa_parameters`（logic::extra 6/6）；隔离 `nsh test` **337** | `1c13b92e` → merge `fdc7eb83` |
| N1.4 工作区 P2 | 编辑器 Save All 含未命名标签（逐个另存）、固定标签关闭确认、语言列表 42 项、逐标签自动换行持久化、编码选择对干净文件按该编码重读磁盘、标签对比导出补丁；Markdown 激活/4s 轮询外部修改检测 + 大纲当前标题高亮（可聚焦/选中态）；PDF 页码范围 PNG/JPEG 导出（单页保存 / 多页选目录）+ 1×/2×/3× 倍率、合并已开标签支持未保存/未命名标签（Rust `pdf_merge_tabs` + bridge 路由）、标注文本内联编辑与按类型配色圆点 | `nsh check` 0；ext fmt/clippy 通过；隔离 `nsh test` **339** | `c1449247` → merge `83aa49be` |
| N1.5 壳层 P2 | 剪贴板检测同文本重新聚焦重置关闭态 + Base64 启发式对齐 Tauri `atob().length>=8`；收藏禁止默认编辑器（侧栏星标与右键项隐藏）、旧 `markdown_preview` toolId 收藏/最近迁移与特殊页过滤、旧快捷键 `Shift+Alt+C`→`Ctrl+Shift+U`；popout 拒绝 special；命令面板动作点击/回车前关闭浮层 + 双语关键词匹配；更新弹窗安装中禁用关闭与 Esc；工具快捷键动作注册表（`registerToolActions`）接入 JSON 格式化/文本比较/正则/文本处理，缺失/工作区动作给“不支持”toast | `nsh check` 0；隔离 `nsh test` **341**（新增 2 用例） | `90b31655` → merge `5e2c2fd8` |
| Phase 2 UI 优化 | 0.11 `Tooltip` 元素（新增 `Tip` 主题气泡）接入侧栏折叠/rail 分类、工具头收藏/popout；rail 按钮 `accessibilityState.selected`；侧栏工具/导航/分类行截断；欢迎页工具行键盘可聚焦/`role=button`/焦点环/`motionMs(TOOL_CARD_HOVER_MS)`；ToolHeader 对默认编辑器隐藏收藏、special 隐藏 popout；Markdown 大纲可聚焦 + 焦点环；状态栏防挤压；Toast `role=status` + live region；标题栏标题截断；Base64/哈希/证书/进制 caption 列统一 96px（`w-20`→`w-24`） | `nsh check` 0；隔离 `nsh test` **341**；tooltip 形态告警 0 | `4ea7244b` → merge `d6ef70c0` |
| Phase 3 性能优化 | Markdown 大纲/统计按源码缓存（`cachedOutlineItems`/`cachedDocumentStats`）；欢迎页行宽 `computed` 缓存 + `smoothWheel` 滚轮；Office 网格按可视窗口生成（含合并单元格）；sample/status 版本文案更新 0.11；release 重建 + 便携打包 + 签名清单 + 性能/长会话/视觉门禁（见 §2） | 见 §2 | `4beb9543` → merge `1c5cb8d9`；交付物件提交见 §4 |

## 2. 验证结果

| 门禁 | 命令 | 结果 |
| --- | --- | --- |
| 类型检查 | `cd apps/desktop-nsh && nsh check` | `✓ No type errors`（0 类型错误，nsh 0.11 TypeScript 7.0.2） |
| 无头测试（隔离 ×2） | 隔离 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test` + 临时 `QRAFT_NSH_PREFS/CONFIG/WORKSPACE`：`nsh test` | **341 passed / 0 failed ×2**（Rust 283 + TSX 58；1m29s / 1m27s） |
| Ext Rust | `cd ext/qraft-native && cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test --locked` | fmt/clippy 通过；**283 passed / 0 failed**（含新增 3 项 Rust 测试） |
| 静态对齐 | `node scripts/check-nsh-parity.mjs` / `check-nsh-theme.mjs` / `check-nsh-ledger.mjs` | **16/16**；7 套预设 × 35 token WCAG 通过；台账 46/46 · 101 行 · 94/7/0 = 6.9% |
| Release 包 | `nsh package --target windows --out .nsh/out` → `NSH_UPDATER_SECRET_KEY=… node apps/desktop-nsh/scripts/package-windows.mjs --skip-build` | 见 §3 |
| 发版资产校验 | `node scripts/check-nsh-release-assets.mjs --dir dist/nsh` | 见 §3 |
| 性能门禁 | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-perf.ps1 -Rounds 3 -Enforce` | 见 §3 |
| 长会话门禁 | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Enforce` | 见 §3 |
| 视觉矩阵 | `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline` | 见 §3 |
| 外部 gate | `node scripts/check-three-shell-external.mjs` | 状态声明一致（13 项 BLOCKED：NVDA/真机 IME、Authenticode、真实 Release 端到端、多平台资产等） |

## 3. 发行包构建与性能读数

- **Release 构建**（`nsh package --target windows --out .nsh/out`，2026-12-24）：release runner **13m04s**；
  TSX bundle **707.9 KB js / 797.2 KB bytecode**（440ms）；`Qraft/Qraft.exe` **55,171,584 B（52.62 MiB）**
  （sha256 `5f5f0ff1…59de`）；更新归档 `Qraft-0.3.8-windows-x86_64.zip` **22,965,856 B（21.90 MiB）**
  （sha256 `1a308c6b…6300`）；nsh 0.11 额外产出 `Qraft-setup.exe` 17,878,429 B。
- **便携打包与签名**（`NSH_UPDATER_SECRET_KEY=<用户目录>/.config/qraft/qraft-updater.secret node apps/desktop-nsh/scripts/package-windows.mjs --skip-build`）：
  便携 zip `Qraft-NSH-0.3.8-Windows-x64.zip` **21,497,923 B（20.50 MiB）**（sha256 `452c6f4f…7215`）；
  `latest.json` + **`latest.json.sig`（89 B）** + `latest-nsh.json` + CycloneDX 1.5 SBOM（465 组件）+ `SHA256SUMS.txt`（9 资产）；
  `package-windows.mjs` 在配置 `updater.publicKey` 时强制签名并校验签名产物。
- **NSIS 安装器**（`package-nsh-installer.ps1 -Makensis <LOCALAPPDATA>/tauri/NSIS/makensis.exe`，40 扩展名 OpenWith 关联，未签名）：
  `Qraft-NSH-0.3.8-Windows-Amd64-Setup.exe` **16,344,205 B（15.59 MiB）**（sha256 `1f3c65a7…2368`），已登记 `SHA256SUMS.txt`。
- **资产品校验**：`node scripts/check-nsh-release-assets.mjs --dir dist/nsh` → **PASS**（9 资产哈希/清单/SBOM/签名清单一致）。
- **性能**（`scripts/nsh-perf.ps1 -Rounds 5 -IdleSeconds 3 -Enforce`）：首跑 3 轮阶段含冷启动/并发负载
  3240.1/801.8/594.4ms 中位 801.8ms 未达；暖机后 5 轮 **453.5 / 393.3 / 407.2 / 657.5 / 623.6 ms**
  → 中位 **453.5 ms**（门槛 550）；RSS 79.72 / 79.84 / 79.66 / 79.75 / 79.43 MB → 中位 **79.72 MB**（门槛 100）；
  空闲 CPU **0%** → **BUDGET_OK**（`dist/perf-round65-nsh.json`）。
- **长会话**（`scripts/nsh-long-session.ps1 -Rounds 3 -SampleSeconds 20 -Enforce`）：rounds=3 / samples=41，
  start 46.1MB / peak 78.97MB / steadyStart 78.9MB / end 78.89MB，稳态增长 **-0.01MB（-0.01%）**、尾部极差 0.08MB → PASS。
- **视觉矩阵**（`scripts/run-visual-matrix.ps1 -Shell nsh -PromoteBaseline`）：8 场景 × 2 宽度 = **16/16 截图非空**
  （welcome/editor/markdown/pdf/office/settings/palette/about × 100%/80%，37–70KB），基线已提升 `dist/visual/baseline`，
  RMSE 复比 **16/16 PASS（0%，阈值 2.5%）**。
- **UIA 走查**（`scripts/nsh-a11y.ps1 -JsonOut dist/nsh-a11y-r65.json`）：nodes=81 / interactive=51 / unnamedInteractive=0 / passed=True
  （非 NVDA；外部 NVDA/真机输入法仍 BLOCKED）。

## 4. 关键说明与边界

- **更新签名密钥轮换**：第 65 轮本机缺失第 61 轮离线私钥，已使用 `nsh keygen qraft-updater` 生成新密钥对
  （`qraft-updater.pub` = `QLM+/tXamfafiLJGa2TQIzxilkOoWzuiScjf8fz+8gI=`），仅把公钥写入 `nsh.json`；
  私钥保存在仓库外 `%USERPROFILE%\.config\qraft\qraft-updater.secret`（未入库）。GitHub Secret
  `NSH_UPDATER_SECRET_KEY` 需同步为同一私钥后才能签名发布未来 Release；旧版已安装客户端的旧公钥无法验证
  新私钥签名，属一次性密钥轮换代价，需随版本说明告知（NSH 尚未进行真实 Release 端到端发布，外部 gate 保持 BLOCKED）。
- **仍登记边界**（未冒称完成）：Markdown 粘贴/拖放图片落盘资源与打印、Markdown HTML 导出主题/KaTeX/Mermaid
  保真与大纲折叠、Markdown WYSIWYG 主题；PDF 加密读取、页级缩略图；Office Word 编号类型/超链接/分页/页眉页脚
  与旧二进制格式版式还原；JSON JMESPath 引擎与完整 JSONPath 过滤/函数；媒体工具原图+3 缺陷/压缩前后对比网格；
  正则速查参考面板与可编辑测试用例；哈希文件流式进度/取消；编辑器标签批量关闭/对比双向编辑/与磁盘对比；
  非 Windows 视频转 GIF；Base64 音视频/PDF 内嵌播放（现提供 MIME 卡片 + 另存）；全局搜索工具区块锚点目前覆盖
  通用面板与设置字段（专用视图仅打开工具）；e2e 键盘焦点链/外部屏幕阅读器等外部验证 BLOCKED。
- 本次未改 Tauri 冻结参考壳；Tauri 基准审计只读，全部实现落在 `apps/desktop-nsh`（TSX + `ext/qraft-native`）。
