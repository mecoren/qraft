# Rune 第三十三轮计划：Windows 安装器与发版形态对齐

> 2026-12-14 · 基线 `main` @ `b95f2f6`（`desktop-rune` 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局与工具目录以 Qraft Tauri 为真相源；
> 组件工艺与运行时性能以 Argus 为质量基准。

## 0. 差距判定

第三十二轮已关闭编辑器折叠、三壳能力矩阵、托管编译与首帧性能。对照 Tauri 发版形态，
Rune 仍只有便携 zip，缺少与 Tauri（NSIS currentUser）和 GPUI（第二十七轮）同级的
**Windows 安装器**：无开始菜单/卸载入口、无安装器级文件关联、无安装器体积预算与漂移校验。
本轮只做这一件事，不扩散到 LSP / Office 版式等功能项。

## 1. 阶段拆解与验收

| 阶段 | 交付物                                                                                                                                         | 验收条件                                                                                                                                        | 预估 |
| ---- | ---------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- | ---- |
| S0   | 快照校验与基线读数                                                                                                                             | `fetch-rune-snapshot.sh --check` commit/lock 指纹一致；`check.sh` 0；`check-rune-parity --release` 20/20                                        | 25m  |
| S1   | `apps/desktop-rune/scripts/installer.nsi` + `package-installer.ps1`                                                                            | 本机（Tauri 自带 makensis）产出 `Qraft-<ver>-Windows-Amd64-Rune-Setup.exe`；`7z l` 含 `qraft-rune.exe` 与 `uninstall.exe`；`-DryRun` 不依赖 exe | 50m  |
| S2   | `apps/desktop-rune/scripts/check-rune-installer.mjs`；`check-rune-parity` 增第 21 项                                                           | 正向退出 0；删除扩展名 / 改写 HKLM / 去掉流水线接线分别退出 1；parity `release 21/21`                                                           | 40m  |
| S3   | `release.mjs` 安装器步骤与 manifest、`rune-compile.yml` tag 作业、`docs/release-checklist.md`、`04-release-process.md`、README/PORTABLE-README | `release.mjs --check` 0；工作流锚点齐全；文档写清安装器资产名、体积预算与回滚口径                                                               | 40m  |
| S4   | `22-round33-verification.md`、账本追加、阶段提交                                                                                               | `check.sh` ×2、parity ×2、安装器重建复验、46 工具冒烟 ×2；每阶段提交进 `main`                                                                   | 35m  |

## 2. 设计约束

- 只写 HKCU：ProgID / Applications / OpenWithProgids / 卸载项；不写默认关联、不写 HKLM。
- ProgID 与便携版一致（`Qraft.Rune`），扩展名集合等于 `tauri.conf.json` 的 40 项、
  等于 `file_assoc.rs` 的 `EXTENSIONS`；三处漂移由 S2 脚本硬失败。
- 安装目录 `$LOCALAPPDATA\Qraft Rune`，输出命名与三壳资产规范同构：
  `Qraft-<ver>-Windows-Amd64-Rune-Setup.exe`，同目录写 `.sha256`。
- 体积预算：安装器 ≤ 24 MB（对齐 `gpui-budgets.json` 的同档预算），超预算 CI 失败。
- 安装器未签名；签名/公证仍在 `docs/three-shell-external-validation.md` 登记。

## 3. 非目标

- macOS / Linux 发布、Authenticode 签名、NVDA 真机验收（外部条件，见外部验证文档）。
- 编辑器 LSP / Minimap、Office 版式还原、Markdown WYSIWYG（既有决策不变）。

## 4. 验证命令

```bash
cd apps/desktop-rune
bash scripts/fetch-rune-snapshot.sh --check
bash scripts/check.sh
node scripts/check-rune-installer.mjs
powershell -File scripts/package-installer.ps1 -DryRun
powershell -File scripts/package-installer.ps1 -Makensis "$LOCALAPPDATA/tauri/NSIS/makensis.exe"
cd ../.. && node scripts/check-rune-parity.mjs --release
```
