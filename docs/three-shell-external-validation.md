# 三壳外部验证阻塞清单（2026-12-15）

> 本文件只登记**本地代码无法闭环**的验证项：签名/公证、macOS/Linux 发布、屏幕阅读器。
> 每项给出当前状态、所需外部条件、可执行命令与验收口径，便于有证书/真机的环境直接接手。
> 机器可读状态由 `node scripts/check-three-shell-external.mjs` 校验；`--require-pass` 用于发版前强门禁。

## 0. 机器可读状态

> 状态只允许 `PASS` / `FAIL` / `BLOCKED`。`PASS` 必须给出存在的证据文件；`FAIL` / `BLOCKED`
> 必须写明原因。任何一项非 `PASS` 时，README / 对比报告不得出现“已全面对齐”“三平台已验证”等结论。

| id               | 范围                           | 状态    | 证据                                                      | 原因 / 外部条件                                                        |
| ---------------- | ------------------------------ | ------- | --------------------------------------------------------- | ---------------------------------------------------------------------- |
| win-authenticode | Tauri/GPUI/Rune Windows 安装器 | BLOCKED | —                                                         | 无代码签名证书与 `signtool.exe`；三壳 exe/安装器均未 Authenticode 签名 |
| win-updater      | 四壳更新验签                   | BLOCKED | `docs/release-checklist.md`                               | 本机无 `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)` 与 CI 侧 NSH `NSH_UPDATER_SECRET_KEY`；NSH 本地已用离线密钥签名 `latest.json.sig`（`updater.publicKey` 已配置），真实 Release 下载→验签→安装→重启闭环未执行 |
| mac-notarize     | Tauri dmg / GPUI 归档          | BLOCKED | —                                                         | 无 Apple Developer ID、`APPLE_ID`/`APPLE_TEAM_ID`/专用密码             |
| gpui-mac-linux   | GPUI 真机                      | BLOCKED | `prd/gpui-migration/evidence/cross-platform-checklist.md` | 本机只有 Windows；Linux/macOS 仅 CI 编译与诊断冒烟                     |
| rune-mac-linux   | Rune 平台矩阵                  | BLOCKED | `apps/desktop-rune/scripts/package.mjs`                   | 只发 Windows x64；缺 macOS/Linux runner 与跨平台 rune 快照             |
| nvda-tauri       | Tauri 屏幕阅读器               | BLOCKED | `prd/gpui-migration/evidence/a11y-ime-checklist.md`       | 无 NVDA 2024.4+ / 讲述人真机走查                                       |
| nvda-gpui        | GPUI 屏幕阅读器                | BLOCKED | `prd/gpui-migration/evidence/a11y-ime-checklist.md`       | 清单状态仍为“未执行”；AccessKit 全树未验收                             |
| ime-gpui         | GPUI 中文 IME                  | BLOCKED | `prd/gpui-migration/evidence/a11y-ime-checklist.md`       | 无 Microsoft 拼音真机组合输入走查                                      |
| nvda-rune        | Rune 屏幕阅读器                | BLOCKED | —                                                         | 无 NVDA + Accessibility Insights 走查；140 处 role/label 仅静态审计    |
| ime-rune         | Rune 中文 IME                  | BLOCKED | —                                                         | 无中文输入法真机验证                                                   |
| nvda-nsh         | NSH 屏幕阅读器                 | BLOCKED | `prd/nsh-migration/11-a11y-checklist.md`                  | 无 NVDA 2024.4+ 真机走查；第 61 轮已补全 role/accessibilityState/焦点环静态接线与清单 |
| ime-nsh          | NSH 中文 IME                   | BLOCKED | `prd/nsh-migration/11-a11y-checklist.md`                  | 无 Microsoft 拼音真机组合输入走查（仅 Windows x64）                    |
| nsh-release-closure | NSH 安装器/更新闭环         | BLOCKED | —                                                         | 本机无 NSIS/Inno 安装器产物与静默安装冒烟（CI release workflow 构建 NSIS）；`nsh.json` 已配置 `updater.publicKey` 且本地签名清单/资产校验通过，但 CI 仓库 Secret 注入后真实 Release 下载→验签→安装→重启未端到端执行 |

## 1. Windows 签名与更新验签

| 项              | 当前状态                                                                                 | 外部条件                               | 验收                                                                 |
| --------------- | ---------------------------------------------------------------------------------------- | -------------------------------------- | -------------------------------------------------------------------- |
| Tauri NSIS 签名 | 流水线只要求 `TAURI_SIGNING_PRIVATE_KEY`（updater 签名）；exe/安装器 Authenticode 未签名 | 代码签名证书（EV/OV）+ `signtool.exe`  | `signtool verify /pa /v <exe>` 通过；SmartScreen 无未知发布者        |
| Tauri 更新包    | `latest.json` + minisign 验签已接；发布需 secret                                         | `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)` | 应用内更新：下载 → 验签 → 静默安装 → 重启成功                        |
| GPUI 便携包     | 未签名；更新复用 Tauri `latest.json` + NSIS 验签                                         | 同上                                   | GPUI 更新流程走到 NSIS 安装成功；失败时拒绝执行                      |
| Rune 便携包     | exe 内嵌 VERSIONINFO；包内 SBOM/SHA256；未签名                                           | 同上                                   | 解压 exe 可启动；`signtool` 通过；`latest.json` 验签失败即删除安装包 |
| NSH 更新包      | `nsh.json` 已配置 `updater.publicKey`；打包脚本强制 `NSH_UPDATER_SECRET_KEY` → `nsh update-manifest --key` 生成 `latest.json.sig` 并纳入 SHA256SUMS，本地签名清单与 `check-nsh-release-assets` 通过；CI 侧生产 secret 与真实 Release 端到端未闭环 | 发布环境 `NSH_UPDATER_SECRET_KEY` secret + 真实 Release | 真实 Release：下载 → Ed25519 验签 → 安装 → 重启成功；错误密钥拒绝 |

## 2. macOS 签名/公证与 Rune 发布

| 项                    | 当前状态                                                   | 外部条件                                                                            | 验收                                                                            |
| --------------------- | ---------------------------------------------------------- | ----------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| Tauri dmg 公证        | `tauri.conf.json` 配置 `signingIdentity: "-"`；CI 未跑公证 | Apple Developer ID 证书、`APPLE_ID`、`APPLE_TEAM_ID`、`APPLE_APP_SPECIFIC_PASSWORD` | `codesign --verify --deep --strict` 通过；`spctl --assess` accepted；dmg 可安装 |
| GPUI macOS 归档       | 六平台矩阵产出 tar.gz；未签名/公证                         | 同上                                                                                | 解压后 `xattr -dr com.apple.quarantine` 可启动；Gatekeeper 说明                 |
| Rune macOS/Linux 发布 | 当前只发 Windows x64；`package.mjs` 非 Windows 直接拒绝    | macOS/Linux runner + 跨平台 rune 快照（`.refs/rune` 或团队快照）                    | `cargo build --release` 三平台通过；归档命名/校验和/SBOM 与 Windows 同口径      |

## 3. 屏幕阅读器与无障碍验收

| 壳    | 当前能力                                                       | 外部条件                      | 验收                                                                                      |
| ----- | -------------------------------------------------------------- | ----------------------------- | ----------------------------------------------------------------------------------------- |
| Tauri | DOM/ARIA；WebView 原生可读                                     | NVDA 2024.4+ / Windows 讲述人 | 侧栏、工具页、设置/关于、命令面板可读；焦点顺序合理                                       |
| GPUI  | gpui-kit AccessKit；第 62 轮 release 重建后 `scripts/gpui-a11y.ps1` 真实 UIA 树走查 **65 节点 / 64 交互 / 0 未命名**（非 NVDA，`dist/gpui-a11y-r62.json`） | NVDA + Accessibility Insights | 逐项走查 `prd/gpui-migration/evidence/a11y-ime-checklist.md`；关闭 DIFF-BEH-01/DIFF-11-04 |
| Rune  | `rune` 默认 accessibility feature；应用 140 处 role/label；第 62 轮 `scripts/rune-a11y.ps1` 真实 UIA 树走查 **75 节点 / 35 交互 / 0 未命名**（非 NVDA，`dist/rune-a11y-r62.json`） | NVDA + Accessibility Insights | 工具栏/侧栏/设置/PDF 工具条可读；角色/名称/状态正确；键盘可达                             |
| NSH   | 侧栏 navigation / 行 button+selected/expanded、标签 tablist/tab、弹层 dialog、菜单 menubar、Word header、诊断 status、焦点环与 WCAG 对比度自动断言；第 62 轮 `scripts/nsh-a11y.ps1` 真实 UIA 树走查 **82 节点 / 52 交互 / 0 未命名**（非 NVDA，`dist/nsh-a11y-r62.json`）（`prd/nsh-migration/11-a11y-checklist.md`） | NVDA + 讲述人真机             | 侧栏/设置/编辑器/PDF 工具条可读；键盘可达与读序正确                                        |

### NVDA 快速走查脚本（三壳通用）

1. 启动应用，`Insert+Q` 确认焦点在窗口；`Tab` 遍历标题栏/侧栏/主区。
2. 侧栏：读到的名称应为「所有工具 / 文本编辑器 / 设置 / 关于」，折叠态图标有 `aria-label`。
3. 工具页：配置区每个控件可读名称与当前值；执行/复制/清空按钮可读。
4. PDF 工具条：打开/上一页/下一页/提取本页/合并 PDF/导出全文/导出本页图片逐个可读。
5. 设置/关于：分区导航、开关、下拉、快捷键录制器可操作。
6. 记录问题到对应 `evidence/a11y-ime-checklist.md`，附 NVDA 版本与构建号。

## 4. GPUI 台账收口状态

- 截至 2026-12-17 第三轮，GPUI 台账 1267 行，状态分布 **已实现 712 / 降级 399 / 砍掉 156**（工具行 619：359/253/7）；
  PDF/Office/Markdown 的边界（Office 版式、Markdown WYSIWYG、编辑器 LSP/Minimap 等）按 CAP-02/03/04 登记。
- 验收命令：`node scripts/check-gpui-ledger.mjs --strict` + `node scripts/check-gpui-parity.mjs`。

## 5. Rune 托管编译诊断

`rune` 未发布到 crates.io，应用通过 path 依赖固定快照。`.github/workflows/rune-hosted-compile.yml`
每周一在托管 runner 上用 `apps/desktop-rune/scripts/fetch-rune-snapshot.sh` 浅克隆
`82bf8554…` 后编译：Windows 跑完整 `check.sh`，Linux/macOS 跑 `cargo check`。
作业标记 `continue-on-error`，只用于发现托管环境差异；正式发版门禁仍是自托管 `rune-dev` runner。
首次真实运行后按日志补齐 Linux/macOS 系统依赖，再评估是否升级为阻塞门禁。

## 6. 计划表外部项责任分工（2026-12-16）

以下项**不能由本仓库代码闭环**，保持 `BLOCKED`，直到外部条件具备并产出证据文件：

| 计划项 | 对应外部 id | 责任角色 | 外部条件 | 可执行验收 |
| --- | --- | --- | --- | --- |
| P0-3 外部验证 gate | 全部 13 项 | Release + QA | Windows 代码签名证书/`signtool`、`TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)`、Apple Developer ID/公证凭据、NVDA + Microsoft 拼音真机、macOS/Linux 测试机 | `node scripts/check-three-shell-external.mjs --require-pass` 退出 0；逐项证据文件存在 |
| P1-2 可访问性真机 | nvda-tauri / nvda-gpui / ime-gpui / nvda-rune / ime-rune | QA + Desktop | 真机 + NVDA 2024.4+ + Microsoft 拼音；按 §3 走查脚本执行 | 侧栏/配置区/PDF 工具条/设置/关于/命令面板读序与 IME 组合输入通过，清单记录版本与构建号 |
| P1-4 编辑器上游缺口 | —（上游 API） | GPUI/Rune 维护者 + 上游 | `gpui-component` 补充滚动/绘制钩子；`rune-kit CodeEditor` 补充绘制钩子；或本地 fork 并锁版 | 若推进：Minimap/吸顶开关真实生效 + 600k 行不回归；若不做：README/About 书面非目标，不再声称追平 |
| P2-1 平台/签名/更新 | win-authenticode / win-updater / mac-notarize / gpui-mac-linux / rune-mac-linux | Release + 平台负责人 | 证书/凭据、Rune 跨平台 runner 与可复现 rune 快照、GPUI mac/Linux 真机 | `signtool verify /pa /v`、`codesign`/`spctl`、GPUI mac/Linux 冒烟、Rune 平台产物与 SBOM/SHA256 |

当前 `node scripts/check-three-shell-external.mjs` 仍输出 **PASS 0 / BLOCKED 13**；这是诚实状态，不是回归。
