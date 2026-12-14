# 第二十七轮实施计划（GPUI Windows 安装器、发版链路收口与全量复验）

> 基线：`main` @ `71f1c2a`（GPUI 586 tests / 46 工具 / parity 11/11 / 台账 637·409·221）· 日期：2026-12-14
> 口径（沿用第十九轮并再次确认）：
> - **布局与信息架构**：Qraft Tauri+React 为基准。
> - **组件工艺、交互细节、动效、运行时性能**：Argus（GPUI Kit 0.12.0）为唯一基准。
> - Argus 的任务管理器业务页面、顶部页签导航、48px 标题栏、22px 状态栏不复刻。
> - 本轮不升级 `gpui-kit`：Argus 仍钉 0.12.0，升级会脱离其 vendor 补丁基线。

## 0. 本轮真实差距

| # | 差距 | Tauri 基准 | GPUI 现状 |
| - | ---- | ---------- | --------- |
| G1 | Windows 安装器未进入发布链路 | tag 发布时 `tauri-action` 产出 NSIS 安装包，注册文件关联、开始菜单快捷方式与卸载项 | 只有便携 zip/tar.gz；`package-gpui-installer.ps1` 是手动可选路径，默认 release 不构建，NSI 无图标/快捷方式/文件关联 |
| G2 | 安装器契约没有自动校验 | Tauri 安装行为由 bundler 保证 | NSI 的 40 个扩展名与 `tauri.conf.json` / `boot/file_assoc.rs` 三处手写，可能漂移；release 校验和不含 Setup.exe |
| G3 | 发布文档落后于代码 | — | `PORTABLE-README.md` 仍写「PDF 不渲染页面位图」「Office 不写回」「命令行只打开文本编辑器」「正式发布形态只有便携归档」，与第 26 轮已交付能力不符 |
| G4 | 体积预算不覆盖安装器 | Tauri 安装包随 bundler 产出 | `gpui-budgets.json` 只约束 exe / 便携 zip；安装器体积无门禁 |
| G5 | 关于页文件关联入口语义 | 安装版由 NSIS 写入，便携版手动注册 | 安装器接入后仍保留手动注册/撤销入口；需在文档说明安装版与便携版差异，避免重复操作造成困惑 |

## 1. 范围决策

- **发布形态**：便携归档仍是默认；Windows 追加**未签名** NSIS 安装器（`Qraft-GPUI-<ver>-Windows-<Arch>-Setup.exe`）。
- 安装器只写 `HKCU`，不抢默认打开方式、不写 `HKLM`；文件关联使用与便携版相同的 `Qraft.Toolbox` ProgID。
- **不做**代码签名 / 公证 / 自动更新清单改造：沿用 Tauri `latest.json` + NSIS 验签链路；GPUI 安装器不进入 `latest.json`。
- 不改已发布数据契约（`config.json` / `history.jsonl` / `prefs.json` / `editor-workspace.json`）。
- 不新增 Rust / Node 依赖；安装器只用 NSIS 3 与现有 PowerShell。

## 2. 阶段与节点

### P0 基线与计划（T+0.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P0-1 | 记录基线：fmt / test / parity / 台账 | 586 passed；11/11；637·409·221 | 实测输出 |
| P0-2 | 本文件 + `.goal-loop-ledger.md` 登记 | 计划可复核 | `git status` |
| P0-3 | 提交计划 | `docs(gpui): 第二十七轮安装器与发版链路计划` | `git log -1` |

### P1 NSIS 安装器（T+3h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P1-1 | `scripts/gpui-installer.nsi`：应用图标（`MUI_ICON` / `MUI_UNICON` / `DefaultIcon`）、开始菜单与卸载快捷方式、卸载项 `DisplayIcon` / `InstallLocation` / `NoModify` / `NoRepair` | 安装后可在开始菜单启动、设置中卸载 | NSI 编译输出 + `7z l` 内容清单 |
| P1-2 | 文件关联：`Qraft.Toolbox` ProgID、`Applications\qraft-gpui.exe`、40 个扩展名的 `OpenWithProgids`；卸载只删本应用值，不删他人关联 | 与 `tauri.conf.json` 的 26 组 / 40 项逐项一致 | `check-gpui-installer.mjs` |
| P1-3 | `package-gpui-installer.ps1`：支持 `-Makensis` 显式路径（本机复用 Tauri 自带 NSIS）、校验版本、输出 SHA256；`-DryRun` 不要求 exe | 本机用 `C:/Users/A/AppData/Local/tauri/NSIS/makensis.exe` 成功产出安装器 | 构建输出 |
| P1-4 | 提交 | `feat(gpui): Windows 安装器补齐快捷方式与文件关联` | `git log -1` |

### P2 发布流水线与预算（T+2h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P2-1 | release.yml Windows GPUI job：安装 NSIS、构建 Setup.exe、随 artifact 上传 | Windows x64 / arm64 均产出安装器 | YAML 静态检查 + parity 第 12 项 |
| P2-2 | `publish-extras` 校验和纳入 `*-Setup.exe`；`gpui-budgets.json` 增加 `installerMb`，`check-gpui-budgets.mjs` 支持 `--installer` | 安装器超预算直接失败 | 脚本实测 + 负向自测 |
| P2-3 | 提交 | `ci(gpui): 发布流水线构建 Windows 安装器并纳入校验和` | `git log -1` |

### P3 漂移校验与 parity 第 12 项（T+1.5h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P3-1 | 新增 `scripts/check-gpui-installer.mjs`：`tauri.conf.json` ↔ `boot/file_assoc.rs` ↔ NSI 扩展名集合一致；release.yml 含 `choco install nsis`、`package-gpui-installer.ps1`、`*-Setup.exe` 校验和；PS1 支持显式 makensis | 正常退出 0；删除任一扩展名/流水线步骤退出 1 | 正向 + 负向自测 |
| P3-2 | `check-gpui-parity.mjs` 第 12 项「Windows 安装器契约」；报告脚本与 `42-parity-report.md` 更新为 12/12 | parity 12/12 | 实测输出 |
| P3-3 | 提交 | `test(gpui): 安装器与文件关联漂移校验` | `git log -1` |

### P4 文档口径（T+1h）

| 节点 | 任务 | 交付标准 | 验证 |
| ---- | ---- | -------- | ---- |
| P4-1 | `PORTABLE-README.md`：发布资产表加 Setup.exe；安装/卸载/升级说明；文件关联差异；PDF 页面位图、Office 段落写回、扩展名路由等第 26 轮能力 | 不再出现与代码相反的「不支持」表述 | 逐条对照 `logic/pdf_render.rs` / `logic/office_edit.rs` / `shell.open_path` |
| P4-2 | `42-parity-report.md` 与 `00-master-plan.md` 进度注记 | 与 12/12、安装器资产一致 | 文档核对 |
| P4-3 | 提交 | `docs(gpui): 发布资产与能力边界对齐第 26 轮实现` | `git log -1` |

### P5 全量门禁与交付（T+3h）

| 节点 | 任务 | 交付标准 |
| ---- | ---- | -------- |
| P5-1 | `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --locked` ×2 | 全绿，≥586 |
| P5-2 | `check-gpui-parity` 12/12、`check-gpui-installer`、`check-gpui-tools`、`check-gpui-ledger --strict`、`gen-* --check`、`check-gpui-budgets` | 全部退出码 0 |
| P5-3 | release 构建、安装器构建与内容检查、46 工具冒烟 ×2、性能三轮 | 冒烟 `TOTAL 46 FAIL 0` ×2；首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1% |
| P5-4 | `51-round27-verification.md` + 账本 + 全量提交 | 证据可复核 |

## 3. 验收 Oracle

1. `cargo test --locked`（`apps/desktop-gpui`）连续两轮全绿，测试数 ≥586。
2. `cargo fmt --check` / `cargo clippy --all-targets -- -D warnings` 退出码 0。
3. `node scripts/check-gpui-installer.mjs` 退出码 0，且删除任一扩展名或流水线步骤可复现退出 1。
4. `node scripts/check-gpui-parity.mjs` **12/12**；周报脚本可生成含安装器条目的报告。
5. 本机用 release 二进制 + Tauri 自带 NSIS 产出安装器；`7z l` 含 `qraft-gpui.exe` 与 `uninstall.exe`，体积 ≤ `installerMb`。
6. 46 工具 release 冒烟连续两轮 `TOTAL 46 FAIL 0`；性能三轮均达预算。
7. `PORTABLE-README.md` 与实际能力、发布资产一致，无相反表述。
8. 每阶段独立提交，工作区无未提交产物（截图 / 安装器留在本地）。

## 4. 风险与对策

| 风险 | 对策 |
| ---- | ---- |
| 安装器在 CI 上无 NSIS | Windows job 用 `choco install nsis --no-progress -y`；arm64 runner 走 x64 模拟；失败只影响安装器步骤，不拖垮便携包 |
| 安装器写注册表影响本机 | 本地只编译不执行安装；用 `7z l` 核对内容；注册表逻辑由静态漂移检查覆盖 |
| 文件关联误删他人默认 | 只写 `OpenWithProgids` 与自有 ProgID；卸载只 `DeleteRegValue` 自有值、`DeleteRegKey` 自有键 |
| 安装器体积超预算 | `installerMb` 门禁 + CI 构建后立即检查；超限先分析（LZMA 压缩 / 图标资源）再决定是否调整预算 |
| 文档再次落后 | 文档改动逐条对照代码；parity 第 8 项继续校验工具数，README 新增资产命名检查 |
| NSIS 语法在 CI 版本差异 | 使用 MUI2 稳定子集；本机与 CI 同一 makensis 3.x 主版本；编译失败在 P1 本地先暴露 |
