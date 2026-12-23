# 01 · desktop-nsh 发版流程

> 适用：`apps/desktop-nsh`（`Qraft`，Native Shell 0.10.1，TSX 界面 + Rust nshm `ext/qraft-native`，Windows x64）。
> 对齐基准：`prd/14-build-and-distribution.md`（Tauri）、
> `prd/gpui-migration/05-release-process.md`（GPUI）、
> `prd/rune-migration/04-release-process.md`（Rune）。
> 自动化入口：`.github/workflows/ci-nsh.yml`、`.github/workflows/release-nsh.yml`。

## 1. 版本号管理

- 唯一手改来源：`apps/desktop-tauri/package.json`。
- `bash scripts/bump-version.sh <x.y.z>` 同步 7 处：根 `Cargo.toml` 的
  `[workspace.package]`、`apps/desktop-tauri/src-tauri/Cargo.toml` 与 `tauri.conf.json`、
  `apps/desktop-gpui/Cargo.toml`、`apps/desktop-rune/Cargo.toml`、
  `apps/desktop-nsh/nsh.json`（TSX 应用版本；打包/更新/关于页均读它，经 `nsh` 注入 `appInfo()`）。
- 随后在 `apps/desktop-nsh/ext/qraft-native` 执行
  `cargo update -p qraft-native -p qraft-core -p qraft-runtime` 刷新 ext crate `Cargo.lock` 版本行。
- `node scripts/verify-release-tag.mjs v<x.y.z>` 校验 tag 格式、7 处版本一致、
  `CHANGELOG.md` 与 `apps/desktop-tauri/src/lib/changelog.ts` 双更新日志、GPUI About
  同步以及 tag 在 `origin/main` 祖先（CI 使用 `fetch-depth: 0`）。
- `node scripts/check-nsh-parity.mjs` 额外校验 nsh 0.10.1 + CLI 版本、工具目录 46+2、
  TSX 依赖仅限 nsh*、双子语法 key、布局/动效常量、工作区接线、工作流与打包脚本。

## 2. 自动化构建校验（CI）

`.github/workflows/ci-nsh.yml` 在 `windows-latest` 执行，本地等价命令：

```bash
# 0. 安装最新 nsh CLI（0.10.1）
nsh --version                         # 期望 nsh 0.10.1

# 1. 静态对齐门禁
node scripts/check-nsh-theme.mjs
node scripts/check-nsh-ledger.mjs
node scripts/check-nsh-parity.mjs

# 2. Rust nshm（ext/qraft-native）
cd apps/desktop-nsh/ext/qraft-native
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked                   # 276 项：含共享 lang_service/office_layout、46 工具样例冒烟、PDF/Office/Markdown、偏好契约与 N10/第 61 轮路由

# 3. TSX 壳
cd ../..
nsh check                             # tsc（含 .nsh/types 生成）+ ext cargo check
nsh test                              # nsh/test + Rust 测试（319 项：Rust 276 + TSX 43）；需隔离数据目录（见下）
nsh build --release                   # 打包 TSX bundle 字节码
```

`nsh test` 数据隔离（避免污染真实偏好/历史；每个测试引擎共享同一进程的 Rust 持久化）：

```bash
export QRAFT_APP_IDENTIFIER=cn.wait.qraft.test
export QRAFT_NSH_PREFS=/tmp/qraft-nsh-test/prefs.json
export QRAFT_NSH_CONFIG=/tmp/qraft-nsh-test/config.json
export QRAFT_NSH_WORKSPACE=/tmp/qraft-nsh-test/workspace.json
rm -rf "$APPDATA/cn.wait.qraft.test" /tmp/qraft-nsh-test
mkdir -p /tmp/qraft-nsh-test && touch /tmp/qraft-nsh-test/{prefs,config,workspace}.json
nsh test
```

任一失败阻断合并；不依赖 Tauri/GPUI job（ext crate 独立 workspace，避免依赖图互相拖慢）。

## 3. 多平台打包标准

当前已验证平台：**Windows x64**（`nsh-platform-windows 0.10.1` 经 nsh 运行时）。

| 产物 | 命名 | 生成方式 |
| ---- | ---- | -------- |
| 应用目录 | `Qraft/`（`Qraft.exe` + `nsh/` 运行时与 `bundle.nshc`/`app.json`） | `nsh package --target windows --out .nsh/out` |
| 便携归档 | `Qraft-NSH-<ver>-Windows-x64.zip` | `node apps/desktop-nsh/scripts/package-windows.mjs --package-dir .nsh/out/Qraft --out-dir dist/nsh` |
| 更新归档 | `Qraft-<ver>-windows-x86_64.zip` | `nsh package` 在 `nsh.json` 配置 `updater` 时自动写出到 `.nsh/out`，随便携打包复制 |
| 安装器（未签名） | `Qraft-NSH-<ver>-Windows-Amd64-Setup.exe` | `apps/desktop-nsh/scripts/package-nsh-installer.ps1 -PackageDir .nsh/out/Qraft`（NSIS 3，写 HKCU 快捷方式/卸载项与 40 扩展名 OpenWith 关联） |
| 更新清单（nsh/updater） | `latest.json`（可选 `latest.json.sig`） | `package-windows.mjs` 调 `nsh update-manifest --entry apps/desktop-nsh --out <out> --archives <更新归档> --base-url <releases/download/<tag>>`；`nsh.json` 的 `updater.github` 指向 `mecoren/qraft`；配置 `NSH_UPDATER_SECRET_KEY=<secret 路径>` 时追加 `--key` 生成 `latest.json.sig` |
| 回退下载清单 | `latest-nsh.json` | 打包脚本生成（version / url / sha256 / size，指向便携 zip，供壳内 Rust 回退检查） |
| 依赖清单 | `qraft-nsh-sbom.cdx.json` | `apps/desktop-nsh/scripts/nsh-sbom.mjs`（CycloneDX 1.5，含 git commit / nsh 版本 / 平台属性） |
| 校验和 | `SHA256SUMS.txt` | 覆盖 `Qraft/Qraft.exe`、`Qraft/nsh/app.json`、便携 zip、更新归档、`latest.json`、`latest-nsh.json`、SBOM / 安装器 |

- 便携 zip 内为应用目录内容（`Qraft.exe` + `nsh/` + `VERSION.txt`），解压即可运行。
- 更新清单签名：离线执行 `nsh keygen <name>` 生成 `.secret`/`.pub`；仅把 `.pub` 内容写入 `nsh.json` 的
  `updater.publicKey`（第 61 轮已配置公钥，对应私钥只保存在离线密钥文件并通过 CI 仓库 Secret
  `NSH_UPDATER_SECRET_KEY` 注入，禁止入库）。第 65 轮本机缺失原离线私钥，已用 `nsh keygen qraft-updater`
  轮换并把新公钥写入 `nsh.json`（`QLM+/tXamfafiLJGa2TQIzxilkOoWzuiScjf8fz+8gI=`）；新私钥保存在仓库外
  `%USERPROFILE%\.config\qraft\qraft-updater.secret`，发布前需把同一私钥写入 GitHub Secret
  `NSH_UPDATER_SECRET_KEY`。打包时配置 `NSH_UPDATER_SECRET_KEY=<secret 路径>` 后
  `package-windows.mjs` 给 `nsh update-manifest` 传 `--key`，校验 `latest.json.sig` 已生成并纳入
  `SHA256SUMS.txt`；未配置密钥时 `nsh update-manifest` 会按 `nsh.json` 规则拒绝生成 unsigned 清单。
  `check-nsh-release-assets` 在签名文件存在时校验其已登记且非空；本地签名/验签链路已用
  `NSH_UPDATER_SECRET_KEY` 实跑，真实 GitHub Release 下载→验签→安装仍需发布端到端执行（外部 gate）。
- 安装器未签名，不写 HKLM，不改默认打开方式；只写 HKCU OpenWithProgids
  （ProgID `Qraft.Nsh`，40 扩展名，与 GPUI / Tauri 对齐），卸载时对称移除。
- 平台编译矩阵：`.github/workflows/nsh-hosted-compile.yml` 在 Windows / Ubuntu / macOS runner
  对 `ext/qraft-native` 做 `cargo check --locked --all-targets`（非 Windows 为诊断性
  `continue-on-error`，用于尽早发现跨平台编译回归）；正式发布资产当前仍为 Windows x64，
  Linux/macOS/ARM64 需对应 nsh 后端 runner 验收后产出。

## 4. 测试验收

发版 job 在构建后强制执行：

1. `cargo test --release --locked`（`ext/qraft-native`：283 单测 + 共享纯逻辑 + 46 工具样例冒烟）
2. `nsh check` + `nsh test`（TSX 58 用例 + Rust 283 用例 = 341 通过）
3. `check-nsh-theme` / `check-nsh-ledger` / `check-nsh-parity`（16/16）与 `verify-release-tag` 静态门禁
4. `nsh package --target windows --out .nsh/out` 生成应用目录与更新归档
5. `NSH_UPDATER_SECRET_KEY` → `nsh update-manifest --key` 生成签名 `latest.json.sig`；打包后
   `sha256sum -c SHA256SUMS.txt` 复算校验和；`check-nsh-release-assets.mjs` 验 manifest/zip/更新归档/SBOM/签名清单
6. 发布前人工核对：深色/亮色主题、中/英语言、设置/更新弹窗/工作区/工具执行截图走查；
   本地性能脚本 `scripts/nsh-perf.ps1` 记录启动 / RSS / 空闲 CPU（指向 `dist/nsh/Qraft/Qraft.exe`）、
   `scripts/nsh-long-session.ps1 -Enforce` 记录 46 工具多轮长会话 RSS 稳态增长、`run-visual-matrix.ps1 -Shell nsh` 校验视觉矩阵

## 5. 灰度发布（rc）

1. 预发布 tag：`v<x.y.z>-rc.N`；`release-nsh.yml` 对 `*-rc.*` 标记 Pre-release，
   资产仅作手工灰度下载，不覆盖稳定用户入口。
2. soak 至少 24 小时：收集启动失败、46 工具执行异常、窗口态/偏好读写与安装/
   卸载反馈；不在 rc 期间追加功能。
3. 阻断问题修复后递增 `N` 重打 rc；全部通过后打正式 `v<x.y.z>`。
4. 正式 Release 上传同一套 zip / Setup / manifest / SHA256SUMS。

## 6. 正式发布步骤

1. `bash scripts/bump-version.sh <x.y.z>` + ext `cargo update`，同步写
   `CHANGELOG.md` 与 `apps/desktop-tauri/src/lib/changelog.ts`（同一次提交）。
2. 本地跑全量门禁（第 2 节 + 第 4 节）；`git status` 确认无截图/密钥/临时产物。
3. `git tag v<x.y.z> && git push origin main --tags`。
4. `release-nsh.yml` 自动完成 audit → Windows ext 测试 + nsh check/test → nsh package →
   便携 zip + 更新归档 + `latest.json`（`nsh update-manifest`）+ SBOM → NSIS 安装器 →
   SHA256 复算 → GitHub Release 上传。
5. 发布后核对 Release 资产名、大小、SHA256SUMS、`latest.json`/`latest-nsh.json` 与 SBOM，记录到验收日志。

## 7. 异常回滚预案

- **发布资产缺陷**：删除对应 tag / Release 资产，重打 `v<x.y.z+1>` 或 `-rc.N+1`；不原地覆盖
  已发布 tag。
- **更新清单错误**：回滚 `latest.json` / `latest-nsh.json` 指向上一版资产；已配置 `updater.publicKey`
  时错误/未签名清单会被客户端验签拒绝（应用保持原版本），发布环境缺 `NSH_UPDATER_SECRET_KEY`
  时打包脚本 fail-fast，不会产出 unsigned 清单。
- **文件关联问题**：设置 → 常规「撤销文件关联」或卸载器对称删除
  `HKCU\Software\Classes\Qraft.Nsh` 与 40 扩展名 OpenWithProgids。
- **本地数据兼容**：`config.json` / `history.jsonl` / `prefs.json` / `editor-workspace.json`
  只做合并写入与未知字段保留；回滚旧版本不丢用户偏好。
