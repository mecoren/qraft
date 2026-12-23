# GPUI 发版流程（与 Tauri 同构）

> 适用：`apps/desktop-gpui`（`qraft-gpui`）便携归档与 Windows NSIS 安装器。
> 对齐基准：`prd/14-build-and-distribution.md`（Tauri）与
> `prd/rune-migration/04-release-process.md`（Rune）。
> 自动化入口：`.github/workflows/release.yml` 的 `gpui` job、`publish-extras`、
> `normalize-assets`；本地等价检查见 `prd/gpui-migration/README.md`。

## 1. 版本单一来源

- 唯一手改来源：`apps/desktop-tauri/package.json`。
- `bash scripts/bump-version.sh <x.y.z>` 同步根 `Cargo.toml` 的
  `[workspace.package]`、`apps/desktop-tauri/src-tauri/Cargo.toml` 与
  `tauri.conf.json`、`apps/desktop-gpui/Cargo.toml`、`apps/desktop-rune/Cargo.toml`。
- 随后在四个 workspace 分别 `cargo update -p <pkg>` 刷新各自 `Cargo.lock`。
- `node scripts/verify-release-tag.mjs v<x.y.z>` 校验 tag 格式、六处版本、
  `CHANGELOG.md` 与 `apps/desktop-tauri/src/lib/changelog.ts` 双日志、tag 在
  `origin/main` 祖先。
- 版本号变更必须同时更新 CHANGELOG 与 GPUI 生成物；
  `node scripts/gen-gpui-about.mjs --check` 防止关于页滞后。

## 2. 自动构建校验

| 阶段 | 命令 | 阻断 |
| ---- | ---- | ---- |
| 版本/tag 前置 | `verify-release-tag.mjs` + `check-gpui-parity.mjs` | 是 |
| 格式/静态检查 | `cargo fmt --check`、`cargo clippy --all-targets -- -D warnings` | 是 |
| 测试 | `cargo test --locked`（GPUI 独立 workspace） | 是 |
| 契约 | `check-gpui-tools` / `ledger --strict` / `gen-* --check` / `check-gpui-installer` / `check-gpui-budgets` | 是 |
| 前端等价 | `pnpm prettier/lint/typecheck/test`（`apps/desktop-tauri`） | 是 |

`[profile.release] panic = "unwind"` 是工具执行隔离的前提，发版禁用 `abort`。

## 3. 多平台打包

- 六平台矩阵（原生 runner）：Windows x64/arm64、Linux x64/arm64、macOS x64/arm64。
- 便携归档：`Qraft-GPUI-<ver>-<Platform>-<Arch>.zip`（Windows）或 `.tar.gz`
  （Linux/macOS），内容为二进制 + `PORTABLE-README.md` + `VERSION.txt`，平铺无目录壳。
- Windows 追加未签名 NSIS 安装器：
  `Qraft-GPUI-<ver>-Windows-<Arch>-Setup.exe`，只写 `HKCU`，登记
  `Qraft.Toolbox` ProgID 与 40 个扩展名的 `OpenWithProgids`。
- 每个平台生成 CycloneDX SBOM：`qraft-gpui-sbom-<platform>-<arch>.cdx.json`，
  与归档/安装器同批上传；本地验收可用 `node scripts/gpui-sbom.mjs` 从独立 workspace
  的 `Cargo.lock` 生成同格式清单。
- 体积与运行时预算由 `scripts/gpui-budgets.json` 约束，超限阻断发布。

## 4. 测试验收

- 发版前本地必须跑通 `prd/gpui-migration/README.md` 的「质量门禁」清单。
- 46 工具 release 冒烟：`scripts/gpui-smoke.ps1` 连续两轮 `TOTAL 46 FAIL 0`。
- 性能三轮（`scripts/gpui-perf.ps1`）：首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1%。
- 安装器静态契约：`check-gpui-installer.mjs`（扩展名/卸载对称/流水线接线）。
- 发布物料：`check-gpui-release-assets.mjs` 重算 `SHA256SUMS` 中每个文件的
  SHA256，并确认归档/安装器/SBOM 全部登记、清单不含自身。

## 5. 灰度发布（rc）

1. 打 `v<x.y.z>-rc.N` tag（pre-release 通道）；打 tag 前先用
   `bash scripts/bump-version.sh <x.y.z>-rc.N` 把六处版本同步为预发布号
   （脚本接受 SemVer 预发布段），`verify-release-tag` 才能通过。`release.yml`
   将 Release 标记为 Pre-release，`latest.json` 不把 rc 推送给稳定用户。
2. soak 至少 24 小时：收集启动失败、工具崩溃、安装/卸载与文件关联反馈。
3. 仅在 rc 期间修复阻断问题并递增 `N`；不做功能追加。
4. rc 通过后打正式 `v<x.y.z>`；正式 Release 才进入 updater manifest。
5. GPUI 归档不进入 `latest.json`（自动更新沿用 Tauri NSIS + minisign 链路），
   因此 rc/stable 切换只影响 Release 附件与预发布标记。

## 6. 正式发布

1. `verify-release-tag` + parity + 全量门禁全绿后推 tag。
2. `build` 与 `gpui` 矩阵并行走完；`gpui` 产出归档、安装器、SBOM。
3. `publish-extras` 下载 `qraft-{portable,sbom,gpui}-*`，生成
   `Qraft-GPUI-<ver>-SHA256SUMS.txt`（覆盖归档/安装器/SBOM）并上传；
   `check-gpui-release-assets.mjs` 在同一步复核。
4. `normalize-assets` 统一命名；`publish-updater-manifest` 单点写 `latest.json`。
5. 发布后核对 Release 资产、SHA256SUMS、SBOM 与安装器大小，记录到验收文档。

## 7. 回滚预案

- **资产级回滚**：保留最近两个稳定版的归档、安装器、SBOM 与 SHA256SUMS；
  撤包时删除问题版本资产并在 Release 说明中标注，不覆盖其他版本。
- **更新清单回滚**：把 `latest.json` 指回上一个稳定版（旧 manifest 覆盖即回滚）；
  不删除旧版资产，保证已更新用户可重新下载。
- **安装器回滚**：卸载问题版本后安装上一稳定版；用户数据
  （`config.json` / `history.jsonl` / `prefs.json` / `editor-workspace.json`）
  保持向后兼容，不因回滚清空。
- **数据安全**：回滚不执行破坏性迁移；若新版本写入新字段，旧版本忽略未知字段。
- **演练**：每个稳定版发布前用本地两份归档模拟「撤包 → 恢复上一版 → 校验
  SHA256SUMS」，结果写入验收记录。

## 8. 与 Tauri 的差异（已登记）

- GPUI 安装器未签名、未公证；SmartScreen 可能提示。
- macOS/Linux 只有 CI 编译与 `cargo test`，无本机真机安装验证。
- GPUI 不写 `latest.json`，不提供独立自动更新；更新能力复用 Tauri 安装链路。
