# Rune 第三十三轮验收记录：Windows 安装器与发版形态对齐

> 2026-12-14 · 基线 `main` @ `70e5b4d`（`desktop-rune` 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局与工具目录以 Qraft Tauri 为真相源；
> 组件工艺与运行时性能以 Argus（GPUI Kit）为质量基准。

## 1. 环境与快照

会话开始时 `apps/desktop-rune` 依赖的仓库外快照 `C:\Develop\project\00_AI\.refs\rune`
不在磁盘（仅剩旧构建缓存）。按仓库脚本重新拉取：

```text
✓ rune 快照：/c/Develop/project/00_AI/.refs/rune
  commit: 82bf8554d3e0f76b8d518ab29421be7866ec6e43
  lock sha256: 68077cb112b8f5ba747f7c31713e3cb35745e0de51405ff155ee19130772fa05
```

与第三十一/三十二轮记录的 commit / lock 指纹逐位一致，依赖树未漂移。
直连 `github.com` 超时（`Failed to connect ... after 21880 ms`），改用
`RUNE_SNAPSHOT_REPO=https://gh-proxy.com/https://github.com/anomalyco/rune.git` 完成浅克隆；
脚本默认值未改，正式 CI 仍走 GitHub。

## 2. Windows 安装器

新增：

- `apps/desktop-rune/scripts/installer.nsi`：NSIS 3 / MUI2，`RequestExecutionLevel user`，
  安装目录 `$LOCALAPPDATA\Qraft Rune`，只写 HKCU（ProgID `Qraft.Rune`、
  `Applications\qraft-rune.exe`、40 个扩展名 `OpenWithProgids`、卸载项、开始菜单快捷方式）。
  **文件必须保持 ASCII-only**：makensis 对无 BOM 脚本按 ANSI 读取，中文注释会报
  `Error in script ... line 3`。
- `apps/desktop-rune/scripts/package-installer.ps1`：`-Version/-Arch/-Exe/-OutDir/-Makensis/-DryRun`；
  makensis 查找顺序 `-Makensis` → PATH → Tauri 自带
  `%LOCALAPPDATA%\tauri\NSIS\makensis.exe`；读取 exe `FileVersion` 拒绝陈旧二进制；
  产出同名小写 `.sha256`。

本机构建（Tauri 自带 makensis；最终制品用 HEAD 重建的 binary，两次构建一致）：

| 项          | 结果                                                                                                         |
| ----------- | ------------------------------------------------------------------------------------------------------------ |
| 产物        | `dist/Qraft-0.3.8-Windows-Amd64-Rune-Setup.exe`（22,962,803 B / 21.9 MB）                                    |
| SHA-256     | `5328e0653f9fa2e17f4db9f959f8e2043fb43ab66b03937b2e7ed1705db27dae`（两次构建一致，压缩确定性）               |
| 7z 条目     | `qraft-rune.exe`（79,070,208 B）+ `uninstall.exe`                                                            |
| 解包校验    | 安装后 exe SHA-256 `d0642517…c7b` 与 `target/release/qraft-rune.exe` 一致                                    |
| 启动冒烟    | 从安装目录启动成功；`QRAFT_RUNE_TIMING=1`：app created 1.7 ms，view theme/titlebar/sidebar/page 0.12–0.81 ms |
| VERSIONINFO | `FileVersion 0.3.8` · `ProductName Qraft Rune` · `CompanyName Qraft`                                         |

### 2.1 陈旧二进制修正

会话开始时 `target/release/qraft-rune.exe` 的时间戳为 05:53，早于当天 13:24 / 13:51 / 15:02
的三次 Rust 提交（第三十一轮第三批、编辑器折叠与后续修复）——若直接打包会把旧行为装进新版本。
本轮以 `cargo build --release --locked` 重建（**24m 38s**，75.4 MiB / 79,070,208 B），
再用新 binary 重打安装器与便携包；上表与下方冒烟均为重建后的读数。

安装 / 卸载实机冒烟（静默安装到临时目录，完成后已还原环境）：

| 阶段     | 验证                                                                                                                                                                                                  |
| -------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 安装     | `Setup.exe /S /D=C:\Develop\tmp\rune-install-test` 退出 0；目录含 `qraft-rune.exe` + `uninstall.exe`                                                                                                  |
| 注册表   | `HKCU\Software\Classes\Qraft.Rune\shell\open\command` = `"…\qraft-rune.exe" "%1"`；`.pdf`、`.svelte` 的 `OpenWithProgids` 出现 `Qraft.Rune`；卸载项 `DisplayName/DisplayVersion/UninstallString` 正确 |
| 快捷方式 | `Start Menu\Programs\Qraft Rune\` 含应用与卸载两个 `.lnk`                                                                                                                                             |
| 卸载     | `uninstall.exe /S` 退出 0；安装目录、`Qraft.Rune`、`Applications\qraft-rune.exe`、卸载项、快捷方式目录全部消失                                                                                        |
| 不抢占   | 卸载后 `.pdf\OpenWithProgids` 仍保留 `KWPS.PDF.9`、`WorkBuddy.pdf`，仅移除 `Qraft.Rune`                                                                                                               |
| 无残留   | `HKCU\Software\cn.wait.qraft.rune` 不存在；任务管理器无 `qraft-rune.exe`                                                                                                                              |

## 3. 漂移校验与对齐接线

`apps/desktop-rune/scripts/check-rune-installer.mjs` 以
`tauri.conf.json#bundle.fileAssociations` 为真相源，硬校验：

- `file_assoc.rs` 的 `EXTENSIONS` 与真相源 40 项集合相等；
- NSI 安装 / 卸载宏集合各自等于真相源；`ProgID`、`APP_EXE` 与 Rust 常量一致；
- NSI 不写 HKLM、不直接写 `Software\Classes\.ext` 默认关联、必须含 `OpenWithProgids`、
  必须 `RequestExecutionLevel user`；
- PS1 含 `-Makensis`/`-DryRun`/`FileVersion`/`-Rune-Setup.exe`/`.sha256`/`Get-FileHash`；
- `release.mjs` 与 `rune-compile.yml` 的安装器构建、体积预算与上传接线。

负向用例（隔离副本，逐项恢复后复测）：

| 篡改                               | 结果                                                                |
| ---------------------------------- | ------------------------------------------------------------------- |
| `file_assoc.rs` 删除 `svelte`      | 退出 1：`file_assoc.rs 与 tauri.conf.json 漂移：缺失 svelte 多余 -` |
| NSI 追加 `WriteRegStr HKLM …`      | 退出 1：`installer.nsi 不得写 HKLM`                                 |
| 工作流删除 `package-installer.ps1` | 退出 1：`rune-compile.yml 缺少安装器接线：package-installer.ps1`    |

`check-rune-parity.mjs --release` 新增第 21 项（复用上述脚本）：

```text
rune parity: tools 46/46 · versions 0.3.8 · shortcuts 42/42 · todo 0 · release 21/21 — 通过
```

`parity-report.md` 已用 `--write` 刷新（含第三十二轮新增的 `Ctrl+Shift+[` / `Ctrl+Shift+]`）。

## 4. 发版链路

- `release.mjs`：`package installer` 步骤（`--skip-installer` 可跳过）→ 实测体积
  `installerMb` ≤ 24 MB，超预算失败 → manifest 纳入 `Setup.exe` 与 `.sha256`；
  `--check` 静态自检覆盖 NSI/PS1/checker/文档锚点/工作流锚点。
- `upload-release.mjs`：上传 zip / Setup.exe / 两份 `.sha256` / SBOM。
- `.github/workflows/rune-compile.yml`：Windows tag 作业在便携包之后构建安装器，
  校验 `.sha256` 存在、体积 ≤ 24,000,000 B，并跑一次漂移校验再上传。
- 文档：`04-release-process.md` 新增 §3.2（makensis 顺序、注册表边界、预算、卸载语义、
  签名阻塞）；`docs/release-checklist.md` §8 增加安装器产物/接线/安装卸载冒烟三项；
  `README.md` 与 `PORTABLE-README.md` 说明双发布形态。

## 5. 门禁与读数

| 门禁                                  | 结果                                                                                                 |
| ------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| `bash scripts/check.sh`（两遍）       | `fmt` 0 / `clippy -D warnings` 0 / **408 passed / 0 failed / 2 ignored** ×2                          |
| 46 工具 headless 冒烟（两遍）         | `every_tool_opens_and_renders` 1 passed ×2（FAIL 0）                                                 |
| `check-rune-parity --release`（两遍） | release **21/21**，tools 46/46、shortcuts 42/42、todo 0                                              |
| `release.mjs --check`                 | 退出 0（静态接线通过）                                                                               |
| release 构建                          | `cargo build --release --locked` 退出 0（24m 38s，75.4 MiB）                                         |
| 便携包                                | 30.0 MB，SHA-256 `99438efc…e3558`；`verify-portable --require-clean` 通过（4/4 条目、SBOM 734 组件） |
| 安装器重建                            | 两次 SHA-256 一致（确定性压缩）                                                                      |
| `gen-gpui-i18n --check`               | 2338 keys（zh 缺 0 / en 缺 0），生成物一致                                                           |

附带修复：`gen-gpui-i18n --check` 在干净 HEAD worktree 同样报「生成物过期」，
差异仅 `source-sha256` 头行（生成表内容逐字节一致）；本轮重新生成并提交
`e9ea905`，消除了一条长期存在的假红。

## 6. 仍保留的边界

- 安装器未签名：Authenticode / SmartScreen 验收仍按
  `docs/three-shell-external-validation.md` §1 在有证书的环境执行。
- macOS / Linux 发布、NVDA / 讲述人验收、Office 版式还原、编辑器 LSP / Minimap
  维持既有决策（外部条件或独立立项）。
- `json_repair` 分发臂为目录外死代码，按仓库规则只告警不删除。
