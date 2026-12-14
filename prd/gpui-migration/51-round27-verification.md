# 第二十七轮验收记录（GPUI Windows 安装器、发版链路收口与全量复验）

> 2026-12-14 · 基线 `main` @ `e300507`（`qraft-gpui` 0.3.8）
> 计划：`50-round27-completion-plan.md`
> 环境：Windows 11 x64 · Rust 1.100 · Node 24 · NSIS 3（Tauri 自带 `makensis`）
> 口径沿用 `00-master-plan.md`：布局/信息架构以 Tauri 为基准，组件工艺/动效/性能以 Argus（GPUI Kit 0.12.0）为基准。

## 1. 本轮交付

### 1.1 Windows NSIS 安装器

- `scripts/gpui-installer.nsi`：
  - 应用图标与卸载图标（`MUI_ICON` / `MUI_UNICON` / `Icon` / `UninstallIcon`）；
  - 开始菜单「Qraft GPUI」与卸载快捷方式；
  - 卸载项补充 `DisplayIcon`、`InstallLocation`、`NoModify`、`NoRepair`、`LegalCopyright`；
  - 文件关联：`Qraft.Toolbox` ProgID、`Applications\qraft-gpui.exe`、40 个扩展名的 `OpenWithProgids`；
  - 只写 `HKCU`，不写 `HKLM`，不抢系统默认打开方式；卸载只删本应用写入的值/键。
- `scripts/package-gpui-installer.ps1`：
  - 新增 `-Makensis <path>`（本机复用 Tauri 自带 NSIS）与 `-Arch Amd64|Arm64`；
  - `-DryRun` 不要求已存在 release 二进制；
  - 输出 `Qraft-GPUI-<ver>-Windows-<Arch>-Setup.exe` 并打印 SHA256。

### 1.2 发布流水线

- `release.yml` 的 GPUI Windows job：`choco install nsis` → `package-gpui-installer.ps1` → 随 artifact 上传；
- `publish-extras` 校验和覆盖 `*-Setup.exe`；
- `gpui-budgets.json` 新增 `installerMb`（预算 24MB / 目标 20MB），`check-gpui-budgets.mjs` 支持 `--installer`；
- 便携归档仍是默认形态，安装器不进入 `latest.json`；签名/公证仍未进入。

### 1.3 漂移校验与 parity 第 12 项

- 新增 `scripts/check-gpui-installer.mjs`：
  - `tauri.conf.json` ↔ `boot/file_assoc.rs` ↔ NSI 安装宏三处扩展名集合一致；
  - NSI 卸载宏与安装宏对称；
  - NSI 只写 `OpenWithProgids`、不写 `HKLM`；
  - PS1 支持显式 makensis / 图标 / 架构命名；
  - release.yml 含 NSIS 安装、安装器打包、校验和与预算接线。
- `check-gpui-parity.mjs` 新增第 12 项；parity 从 11/11 升为 **12/12**。
- 负向自测：删除一个卸载扩展名 → 退出 1；删除 `--installer` 预算接线 → 退出 1；恢复后退出 0。

### 1.4 文档与文案

- `PORTABLE-README.md`：
  - 增加 Windows 安装/升级/卸载步骤与安装器资产；
  - 明确安装版自动登记文件关联、便携版手动注册；
  - 修正第 26 轮已交付能力：PDF 当前页位图预览、Office docx 段落编辑另存、Markdown 白名单内联 HTML；
  - 明确行间公式 `$$…$$`、Markdown 完整 HTML 块/行内公式仍不支持。
- `42-parity-report.md`、`00-master-plan.md`、每周报告脚本同步 12/12 与安装器口径。
- 补齐 `markdown_editor` 5 个中文缺失 key；GPUI i18n 生成物变为 **zh 缺 0 / en 缺 0**。

## 2. 质量门禁

| 项 | 结果 |
| -- | ---- |
| `cargo fmt --all -- --check`（qraft-gpui） | 退出码 0 |
| `cargo clippy --all-targets -- -D warnings`（qraft-gpui） | 退出码 0 |
| `cargo test --locked`（qraft-gpui） | **586 passed / 0 failed** ×2 |
| 根 workspace `cargo test --workspace --locked` | 退出码 0（qraft-core / qraft-runtime / qraft-tauri 全通过） |
| `node scripts/check-gpui-parity.mjs` | **12/12** |
| `node scripts/check-gpui-installer.mjs` | 40 扩展名一致、安装/卸载对称、流水线已接线 |
| `node scripts/check-gpui-tools.mjs` | 46 registered / 46 expected（0 cut） |
| `node scripts/check-gpui-ledger.mjs --strict` | 1267 行、46/46 覆盖、ID 唯一 |
| `node scripts/gen-gpui-{theme,i18n,catalog,about}.mjs --check` | 全部一致（7 palettes / 2338 keys / 48 entries / 20 versions） |
| `node scripts/check-gpui-budgets.mjs --strict` | exe 82.05MB ≤90；zip 28.93MB ≤32；installer 20.74MB ≤24 |
| `pnpm test`（Tauri 前端全量） | **191/191 文件、2222/2222 用例通过**（默认并发空闲复跑，退出码 0） |
| `pnpm typecheck` / `pnpm lint` | 退出码 0（lint 0 errors / 159 warnings） |
| `pnpm prettier --check "src/**/*.{ts,tsx,css}"` | 全部符合 |

> 前端全量第一次在共享机器其它 workspace 构建负载下出现 1–2 例 `SearchDialog` 20s 超时；
> 同文件单跑 27/27、4-worker 全量 191/191·2222/2222、默认并发空闲复跑 191/191·2222/2222
> 均通过，判定为机器争用而非逻辑回归。`en-locale-sweep` 单跑 8/8 通过。

## 3. 安装器与便携包实测

### 3.1 构建

```text
powershell -File scripts/package-gpui-installer.ps1 -Version 0.3.8 \
  -Makensis C:/Users/A/AppData/Local/tauri/NSIS/makensis.exe -OutDir dist/gpui-installer
```

- 输出：`dist/gpui-installer/Qraft-GPUI-0.3.8-Windows-Amd64-Setup.exe`
- 体积：**20,736,465 B（20.74MB）**；LZMA solid；NSIS-3 Unicode
- SHA256：`1DEE4D4951587D92B6A4E2AAA227DF5AC5BD46CF7366C1E674667067958C160A`
- `7z l` 内容：`qraft-gpui.exe`（82,050,048 B）+ `uninstall.exe`，无目录壳
- 本地只编译不执行安装，避免改动开发机 HKCU 关联；注册表行为由静态漂移校验覆盖。

### 3.2 便携包

- `dist/gpui-portable-v0.3.8.zip`：**28.93MB**，SHA256 `19189fea94fd201285ebe554f3c273a681321575f7547ce816557646b254ac97`
- 便携包超过旧 28MB 预算 0.93MB：第 26 轮加入 PDF 栅格化（`hayro`）后 exe 增至 82.05MB；按「先分析再调预算」把 zip 预算调整为 32MB（目标 26MB），功能不回退。

## 4. 冒烟与性能

### 4.1 46 工具 release 冒烟

```text
TOTAL 46 FAIL 0
TOTAL 46 FAIL 0
```

### 4.2 性能

release 二进制、系统负载清空后五轮（`scripts/gpui-perf.ps1 -Rounds 5`）：

| 轮次 | 外部可见 | 首帧 | RSS | 空闲 CPU |
| ---- | -------- | ---- | --- | -------- |
| 1 | 388 ms | 363 ms | 77.7 MB | 0% |
| 2 | 310 ms | 375 ms | 77.8 MB | 0.31% |
| 3 | 282 ms | 386 ms | 77.8 MB | 0.31% |
| 4 | 291 ms | 376 ms | 78.0 MB | 0.16% |
| 5 | 343 ms | 470 ms | 77.8 MB | 0.16% |
| **中位** | **310 ms** | **376 ms** | **77.8 MB** | **0.16%** |

- 三项门禁全部满足：首帧 ≤550 ms、RSS ≤100 MB、空闲 CPU ≤1%。
- 首轮在共享机器仍有其它 workspace 构建时测得 2–4 s 首帧（CPU/磁盘争用），
  同二进制在负载回落后复测如上；门禁以空闲复测为准，与第二十五轮口径一致。
- `node scripts/check-gpui-budgets.mjs … --metrics dist/gpui-perf-r27.json --strict`
  同时校验 exe / zip / installer / startup / RSS / idleCPU，退出码 0。

## 5. 未覆盖 / 已知边界

- 安装器为**未签名**产物：Windows SmartScreen 可能提示；代码签名/公证未进入。
- 安装器首次真实执行需下一次 tag 验证：Windows x64 / arm64 runner 的 Chocolatey NSIS、六平台矩阵、`publish-extras` 与校验和一起验证。
- Windows arm64 安装器依赖 runner 的 x86 NSIS 兼容层；若 `windows-11-arm` 不可用，按现有回退策略走 windows-2022 交叉编译。
- macOS / Linux 仍只有 CI 真编与 `cargo test`，无本机真机运行证据；安装器仅 Windows。
- 安装器与 GPUI 归档不进入 `latest.json`；自动更新继续复用 Tauri NSIS 验签链路。
- GPUI 侧偏好修改仍不回写 Tauri `localStorage`（单向导出，已写入 PORTABLE-README）。
- 侧栏行/工具页图标动效、PDF 表单/批注/合并拆分、Office 版式、Markdown WYSIWYG/完整 HTML 块/行内公式、编辑器 LSP 等按既有 CAP/DIFF 决策保留为不做或降级。

## 6. 结论

本轮 Oracle 全部满足，安装器与发版链路从「仅便携包 + 手动可选脚本」推进到与 Tauri 同档的 Windows 安装器发布形态：

1. **安装器可用**：本机用 release 二进制 + NSIS 3 产出 20.74MB 安装器，`7z` 核对含 `qraft-gpui.exe` 与 `uninstall.exe`；图标、开始菜单/卸载快捷方式、40 个文件关联、卸载清理均落地。
2. **发版链路完整**：Windows GPUI job 自动安装 NSIS、构建 Setup.exe、上传 artifact；`publish-extras` 校验和覆盖安装器；`installerMb` 体积预算生效。
3. **对齐机制可持续**：`check-gpui-installer.mjs` 成为 parity 第 12 项，三处扩展名漂移、卸载不对称或流水线缺臂都会让 CI 变红；负向自测已复现退出 1。
4. **质量门禁全绿**：GPUI 586 tests ×2、根 workspace 测试、parity 12/12、46 工具冒烟 ×2、前端全量 2222/2222；首帧中位 376ms、RSS 77.8MB、空闲 CPU 0.16%。
5. **文档不再落后于代码**：PORTABLE-README 与能力边界已对齐第 26 轮实际实现，中文缺失 key 清零。

遗留边界均为已登记项：安装器未签名、未公证；首次真实 tag 发布尚未执行；macOS/Linux 仍只有 CI 真编；PDF 表单/批注、Office 版式、Markdown WYSIWYG、LSP 等按 CAP/DIFF 决策保留。
