# desktop-rune 发版流程（对齐 Tauri 发版规范）

> 2026-12-13 · 适配 desktop-rune 0.3.8（第二十八轮：发版链路闭环）
> 口径：流程阶段与 `.github/workflows/release.yml`、`docs/release-checklist.md` 一一映射；
> 受 Rune 预发布框架的仓库外快照约束，CI 编译/打包在预置或可拉取快照的自托管 runner
> （标签 `rune-dev`）执行；托管 runner 默认只做静态对齐，另由诊断工作流验证托管编译。

## 0. 与 Tauri 发版流程的映射

| 阶段       | Tauri 实现                                                     | Rune 实现                                                                                                                                                         | 差异 / 边界                                      |
| ---------- | -------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------ |
| 版本号管理 | `scripts/bump-version.sh` 单一来源 `apps/desktop-tauri/package.json` | 同一脚本同步 `apps/desktop-rune/Cargo.toml`                                                                                                                       | 无差异                                           |
| 提交与标签 | 单行 Conventional Commits；tag `vX.Y.Z`                        | 同一规则；灰度用 `vX.Y.Z-rc.N`                                                                                                                                    | 无差异                                           |
| 预发布审计 | release.yml `audit`：cargo audit + pnpm audit                  | `scripts/release.mjs` 内跑 rune `Cargo.lock` 的 cargo audit；CI `rune-static` 跑对齐校验                                                                          | rune 依赖树独立，审计按 rune 的 lock             |
| 构建校验   | CI 矩阵 build + tauri-action                                   | `release.mjs`（本地）或 `rune-compile.yml` tag 作业（自托管 Windows runner）：`fetch-rune-snapshot.sh` → check.sh + 46 冒烟 ×2 + `cargo build --release --locked --no-default-features` | 发布构建排除 `tooling`（headless 开关约 3.5 MB）；托管 runner 默认无快照，诊断工作流用同一脚本拉取 |
| 打包       | tauri-action：NSIS/dmg/deb/AppImage                            | `scripts/package.mjs` 便携 zip + `package-installer.ps1` NSIS 安装器（均为版本化资产 + SHA256 + SBOM），`verify-portable.mjs` 独立复验                            | 仅 Windows x64；其它平台未做发布验证             |
| 资产命名   | `scripts/release-asset-map.sh` 规范名                          | `Qraft-<ver>-Windows-Amd64-Rune-Portable.zip` / `Qraft-<ver>-Windows-Amd64-Rune-Setup.exe`（同构命名）                                                            | 无差异                                           |
| 更新清单   | `latest.json` + updater 签名                                   | 不适用：便携包不参与自更新；关于页只读检查 `latest.json`                                                                                                          | 无自动更新通道                                   |
| 测试验收   | `docs/release-checklist.md` §1–§5                              | 同一清单 §8「Rune 便携版」                                                                                                                                        | 无差异                                           |
| 灰度       | tag → Release（可 Pre-release）→ 稳定                          | `vX.Y.Z-rc.N` → Pre-release → soak → 稳定                                                                                                                         | 无差异                                           |
| 正式发布   | tag 触发 CI；资产规范化后发布                                  | tag 触发 `rune-compile`：release 构建 → 打包（zip + Setup.exe）→ 复验 → `upload-release.mjs` 上传 zip/Setup/`.sha256`/SBOM                                        | 仅 Windows x64；需 `rune-dev` runner             |
| 回滚       | 标记 Pre-release、重建旧 latest.json                           | 撤回/标记 Pre-release、恢复上一版 zip/Setup 与校验和；`verify-portable.mjs --history` 核验历史资产                                                                | 便携版无需重建 manifest                          |

## 1. 版本号规则

1. 版本号只在 `apps/desktop-tauri/package.json` 维护；运行 `bash scripts/bump-version.sh X.Y.Z`。
2. 脚本会同步根 `Cargo.toml` `[workspace.package]`、`apps/desktop-tauri/src-tauri/Cargo.toml` 与
   `tauri.conf.json`、`apps/desktop-gpui/Cargo.toml`、`apps/desktop-rune/Cargo.toml`。
3. 按脚本提示刷新各 workspace 的 lock（rune 侧）：

   ```bash
   cd apps/desktop-rune && cargo update -p desktop-rune -p qraft-core
   ```

4. **不要手改**上述版本字段；改完跑 `node scripts/check-rune-parity.mjs`，版本必须五处一致。
5. toolId 是收藏/最近使用的持久化引用，发版不得改名；只新增 id。

## 2. 发版前置校验（全部退出码 0）

一键编排（推荐；任一步失败即中止）：

```bash
cd apps/desktop-rune
node scripts/release.mjs --check   # 静态接线自检：脚本/文档/CI/对齐校验，不编译
node scripts/release.mjs           # 完整预检：check.sh → 冒烟 ×2 → 对齐 → audit → build --locked
                                   #            → package → verify-portable → 上传清单
```

手工分步等价命令：

```bash
cd apps/desktop-rune
bash scripts/check.sh                                   # fmt + clippy -D warnings + cargo test
cargo test every_tool_opens_and_renders -- --nocapture  # 46/46 渲染，连跑两遍
node ../../scripts/check-rune-parity.mjs --release      # 工具/版本/快捷键/占位/发版接线
cargo audit --file Cargo.lock --ignore RUSTSEC-2026-0194 --ignore RUSTSEC-2026-0195
# 两条豁免与根 release.yml 同口径（quick-xml 0.38 的 CVSS 7.5 告警；
# 升级到 0.41 需等 rune 快照升级，届时删除豁免）。
cargo build --release --locked --no-default-features    # 发布构建（lock 一致；不编入 headless tooling）
```

`--no-default-features` 只排除本包的 `tooling` 特性（rune `--snap`/`--scene`/`--tree`/`--script`，
约 3.5 MB exe）；`cargo test`/`check.sh` 与 debug 构建仍带该特性。发布包不再支持 headless 开关，
启动/冒烟验证改用 GUI 启动或测试构建。

`release.mjs` 要求工作区干净（本地演练可加 `--allow-dirty`），避免「未提交源码 + 已打包产物」
错配。对齐报告同时刷新并入库：

```bash
node scripts/check-rune-parity.mjs --release --write   # 更新 prd/rune-migration/parity-report.md
```

## 3. 打包与独立复验

```bash
cd apps/desktop-rune
node scripts/package.mjs          # 生成 zip + .sha256 + SBOM
node scripts/verify-portable.mjs  # 独立复验（可选 --require-clean）
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-installer.ps1  # NSIS 安装器
# dist/Qraft-<ver>-Windows-Amd64-Rune-Portable.zip
# dist/Qraft-<ver>-Windows-Amd64-Rune-Portable.zip.sha256
# dist/Qraft-<ver>-Windows-Amd64-Rune-Setup.exe
# dist/Qraft-<ver>-Windows-Amd64-Rune-Setup.exe.sha256
# dist/qraft-rune-sbom.cdx.json（CycloneDX 1.5）
# dist/rune-release-manifest-v<ver>.json（release.mjs 生成的资产清单）
```

zip 内容：`qraft-rune.exe`、`README.md`（`prd/rune-migration/PORTABLE-README.md`）、`VERSION.txt`、
`qraft-rune-sbom.cdx.json`。脚本内置 4 轮重试，规避 Defender 扫描锁文件导致的空 zip；
打包前用 exe 的 `VERSIONINFO` 校验版本（`build.rs` 注入），拒绝「旧 exe + 新版本号」的错配产物。
`rune-sbom.mjs` 直接读 `apps/desktop-rune/Cargo.lock` 生成应用 + 全部依赖组件，
覆盖 rune 快照路径依赖；Tauri 壳的 SBOM 仍由 CI 的 cargo-cyclonedx 生成。

`verify-portable.mjs` 不复用打包脚本的内存状态，而是重新读取 zip / `.sha256` / `VERSION.txt` /
exe `VERSIONINFO` / SBOM：条目恰好 4 个且无目录壳、SHA-256 复算一致、FileVersion 与
`package.json` 一致、SBOM 组件数等于 `Cargo.lock` 包数且 serial 可由「版本 + lock」复算。
`--history` 核验 `dist/` 下全部历史 zip + `.sha256` 对，作为回滚资产的可下载性前置检查。

### 3.1 可复现元数据

`VERSION.txt` 与 SBOM `metadata.properties` 写入同一组字段，供产物审计：

- `git <short> (<dirty|clean>)` / `qraft:git-commit` + `qraft:git-dirty`：构建源码版本；
- `rune-snapshot-sha256` / `qraft:rune-snapshot-sha256`：`Cargo.toml` 指向的 rune 快照
  `Cargo.lock` 的 SHA-256（快照目录不一定是 git 仓库，lock 指纹是唯一稳定的依赖树标识）；
- `rustc <version>` / `qraft:rustc`：编译器版本；SBOM serial 仍只由「版本 + Cargo.lock」派生，
  不掺时间戳，可据此比对新旧 SBOM。

### 3.2 Windows 安装器

与 Tauri 的 NSIS currentUser 安装形态同级；便携 zip 仍然保留。安装器只写 HKCU：开始菜单
快捷方式、卸载项、`ProgID`（`Qraft.Rune`）/`Applications\qraft-rune.exe`/各扩展名
`OpenWithProgids`；不写默认关联、不写 HKLM。扩展名集合（40 项）与
`tauri.conf.json#bundle.fileAssociations`、`apps/desktop-rune/src/file_assoc.rs` 三处一致，
由 `scripts/check-rune-installer.mjs` 硬校验（`check-rune-parity --release` 亦复用）。

- makensis 来源顺序：`-Makensis` 显式路径 → PATH → Tauri 自带
  `%LOCALAPPDATA%\tauri\NSIS\makensis.exe`；`-DryRun` 不要求 exe，可校验参数接线。
- PS1 会读取 exe `VERSIONINFO` 与 `package.json` 比对，拒绝「旧 exe + 新版本号」；
  产出同名 `.sha256`（小写 hex + 文件名，`sha256sum -c` 兼容）。
- 体积预算 `installerMb` = 24MB（与 GPUI 同档）。`release.mjs` 在打包后实测，
  超预算即失败；`rune-compile.yml` 的 tag 作业同样硬门禁。
- 便携 zip 目标 ≤31MiB（2026-12-21 复核由 28MiB 书面调整至 30MiB；2026-12-22 第 57 轮因上游快照
  eae114dd07 与功能新增实测 30.19MiB，书面再调整至 31MiB，余量约 0.81MiB；标准 Deflate 调优收益
  <0.1%，不裁剪功能换体积；见 `53-round55-package-budget.md` 与 `56-round57-verification.md`）。
- 卸载器删除 exe/uninstaller、开始菜单目录、全部 HKCU 关联与卸载项；
  用户数据目录 `%APPDATA%\cn.wait.qraft.rune` 不删除，升级/回滚数据可延续。
- 安装器未签名；Authenticode 签名与 SmartScreen 验收见
  `docs/three-shell-external-validation.md` §1。

## 4. 测试验收

按 `docs/release-checklist.md` §8 执行：解压 zip → 启动 → 10 个 P0 工具 → 编辑器/文档三件套 →
数据目录隔离 → 关闭无残留进程 → 性能与空闲 CPU 读数回填
`prd/rune-migration/01-acceptance.md`。

## 5. 灰度发布

1. 以 `vX.Y.Z-rc.N` 打 tag，创建 **Pre-release**，附 rune zip + sha256 + SBOM（Tauri 资产由 release.yml
   自动产出）。release.yml 对含 `-` 的 tag 自动置 `prerelease: true`，normalize 步骤沿用该值，
   因此灰度版不会顶掉 `/releases/latest` 指向的稳定 `latest.json`。rune 资产由 `rune-compile.yml`
   的 tag 作业在同一 Release 上自动打包上传（`upload-release.mjs` 轮询 Release 后幂等上传）。
2. soak 至少 48 小时或一轮外部反馈；期间只修 P0/P1，修复后递增 `rc.N`。
3. 晋级条件：46 冒烟 ×2 通过、无数据损坏/崩溃、性能不低于上一稳定版基线。
4. 晋级方式：同一 commit 重新打包（校验和随构建时间变化，需重传），Release 取消 Pre-release；
   或直接发布 `vX.Y.Z` 稳定 tag。
5. 灰度期内旧稳定版资产保持可下载，便于对照与回退。

## 6. 正式发布

1. 确认版本号、双更新日志（`CHANGELOG.md` + `apps/desktop-tauri/src/lib/changelog.ts`）与 Release Notes 同源。
2. 确认 Release 附 rune 便携 zip、`.sha256`、Tauri 全平台资产、`latest.json`、SBOM；
   `dist/rune-release-manifest-v<ver>.json` 记录每个资产的字节数与 SHA-256，下载后逐项对照。
3. 下载自检：新机器下载 → 校验和 → 启动 → 10 个 P0 工具。
4. 发布后 24 小时内监控 issue/崩溃反馈；确认无 P0 后归档本轮对齐报告与验收记录。

## 7. 回滚预案

| 触发                           | 动作                                                                                                      |
| ------------------------------ | --------------------------------------------------------------------------------------------------------- |
| 启动崩溃 / 数据损坏 / 安全漏洞 | 立即把 Release 标记 Pre-release 或撤回 rune 资产；恢复上一稳定版 zip 与 `.sha256`；发布 hotfix 补丁版本   |
| 单工具功能回归                 | 保留 Release，Release Notes 标注已知问题；下一 patch 修复                                                 |
| 数据兼容问题                   | rune 数据目录独立（`%APPDATA%\cn.wait.qraft.rune`），删除 `prefs.json` 可回默认；引导用户回退上一版便携包 |
| 误发版本                       | 删除新 tag 对应资产，恢复旧版下载链接；不删除用户本地数据                                                 |

保留最近两个稳定版便携包与校验和；回滚不需要重建 `latest.json`（便携包不参与自更新）。

## 8. 对齐度校验机制

- CI：每次 push/PR 运行 `rune-static`（`gen-gpui-catalog --check` + `check-rune-parity`）。
- 发版：`check-rune-parity --release --write` 生成 `prd/rune-migration/parity-report.md`，与验收记录同批提交。
- 覆盖：工具 46 项覆盖 / 版本五处一致 / README 快捷键逐键可追溯 / TODO·FIXME 零残留 / 发版接线存在
  （`release.mjs`、`verify-portable.mjs`、`upload-release.mjs`、tag CI 打包上传、可复现元数据）。
- 文档一致性：`PORTABLE-README.md` 的「已知边界」不得回退到已实现能力（PDF 表单/标注、Office 导出、
  Markdown 内联 HTML、popout 实时同步）；`release.mjs --check` 对发版文档与 CI 接线做锚点断言。
- 报告是机器生成的当前快照；人工审计结论仍写在 `01-acceptance.md`，两者不一致时以校验器为准并修代码或脚本。
- 三壳报告：`node scripts/three-shell-parity-report.mjs` 聚合 GPUI 双壳对齐、GPUI 台账、Rune 对齐与
  tag 前置校验，输出 46 工具 × Tauri/GPUI/Rune 存在性矩阵与发版接线状态。CI `rune-static` 每次运行；
  `.github/workflows/three-shell-parity.yml` 每周一 01:00 UTC 生成并上传 artifact，
  报告不入库（长期结论并入验收记录）。

## 9. 书面边界

- GitHub 托管 runner 默认不编译本壳：`apps/desktop-rune/Cargo.toml` 依赖仓库兄弟目录的 rune 快照
  （约 185 MB），干净 checkout 无法解析 path 依赖。`scripts/fetch-rune-snapshot.sh` 按固定 commit
  浅克隆到该目录；`.github/workflows/rune-hosted-compile.yml` 每周一在托管 Windows 跑 `check.sh`、
  在 Linux/macOS 跑 `cargo check`，标注为诊断（`continue-on-error`）。完整编译/打包/上传仍只在
  `rune-dev` 自托管 runner 执行；托管 `rune-static` 继续做静态对齐校验。托管编译连续稳定后再评估
  是否升级为正式门禁。
- 只发布 Windows x64：Mica、Windows Media Foundation、HKCU 文件关联均为 Windows 优先实现；
  macOS / Linux 未做发布验证，不产出未经验证的资产。tag 作业在非 Windows runner 上显式告警并跳过打包。
- 便携包不接自更新：关于页的更新检查读取官方 `latest.json` 并下载、验签、启动官方安装包，
  不替换 `qraft-rune.exe`；rune 资产不进入 `latest.json`。
- Authenticode / 公证未接入：与 Tauri 壳同为未签名构建（Tauri 的 Authenticode 亦待证书），
  完整性由 SHA-256 + SBOM + minisign（仅官方安装包）覆盖。
