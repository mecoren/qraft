# desktop-rune 发版流程（对齐 Tauri 发版规范）

> 2026-12-12 · 适配 desktop-rune 0.3.8
> 口径：流程阶段与 `.github/workflows/release.yml`、`docs/release-checklist.md` 一一映射；
> 受 Rune 预发布框架的本机快照约束，编译/打包在发版机器执行，CI 负责静态对齐校验。

## 0. 与 Tauri 发版流程的映射

| 阶段       | Tauri 实现                                                     | Rune 实现                                                                | 差异 / 边界                                  |
| ---------- | -------------------------------------------------------------- | ------------------------------------------------------------------------ | -------------------------------------------- |
| 版本号管理 | `scripts/bump-version.sh` 单一来源 `apps/desktop/package.json` | 同一脚本同步 `apps/desktop-rune/Cargo.toml`                              | 无差异                                       |
| 提交与标签 | 单行 Conventional Commits；tag `vX.Y.Z`                        | 同一规则；灰度用 `vX.Y.Z-rc.N`                                           | 无差异                                       |
| 预发布审计 | release.yml `audit`：cargo audit + pnpm audit                  | 发版机器对 rune `Cargo.lock` 跑 cargo audit；CI `rune-static` 跑对齐校验 | rune 依赖树独立，审计按 rune 的 lock         |
| 构建校验   | CI 矩阵 build + tauri-action                                   | 发版机器 `scripts/check.sh` + 46 冒烟 + release 构建                     | GitHub runner 无 rune-dev 快照，无法编译本壳 |
| 打包       | tauri-action：NSIS/MSI/dmg/deb/AppImage                        | `apps/desktop-rune/scripts/package.mjs`：版本化便携 zip + SHA256         | 仅 Windows x64；其它平台未做发布验证         |
| 资产命名   | `scripts/release-asset-map.sh` 规范名                          | `Qraft-<ver>-Windows-Amd64-Rune-Portable.zip`（同构命名）                | 资产由发版人手工上传                         |
| 更新清单   | `latest.json` + updater 签名                                   | 不适用：便携包不参与自更新；关于页只读检查 `latest.json`                 | 无自动更新通道                               |
| 测试验收   | `docs/release-checklist.md` §1–§5                              | 同一清单 §8「Rune 便携版」                                               | 无差异                                       |
| 灰度       | tag → Release（可 Pre-release）→ 稳定                          | `vX.Y.Z-rc.N` → Pre-release → soak → 稳定                                | 无差异                                       |
| 正式发布   | tag 触发 CI；资产规范化后发布                                  | 手工附加 zip/sha256 + Release Notes                                      | 无 CI 构建产物                               |
| 回滚       | 标记 Pre-release、重建旧 latest.json                           | 撤回/标记 Pre-release、恢复上一版 zip 与校验和                           | 便携版无需重建 manifest                      |

## 1. 版本号规则

1. 版本号只在 `apps/desktop/package.json` 维护；运行 `bash scripts/bump-version.sh X.Y.Z`。
2. 脚本会同步根 `Cargo.toml` `[workspace.package]`、`apps/desktop/src-tauri/Cargo.toml` 与
   `tauri.conf.json`、`apps/desktop-gpui/Cargo.toml`、`apps/desktop-rune/Cargo.toml`。
3. 按脚本提示刷新各 workspace 的 lock（rune 侧）：

   ```bash
   cd apps/desktop-rune && cargo update -p desktop-rune -p qraft-core
   ```

4. **不要手改**上述版本字段；改完跑 `node scripts/check-rune-parity.mjs`，版本必须五处一致。
5. toolId 是收藏/最近使用的持久化引用，发版不得改名；只新增 id。

## 2. 发版前置校验（全部退出码 0）

```bash
cd apps/desktop-rune
bash scripts/check.sh                                   # fmt + clippy -D warnings + cargo test
cargo test every_tool_opens_and_renders -- --nocapture  # 46/46 渲染，连跑两遍
node ../../scripts/check-rune-parity.mjs --release      # 工具/版本/快捷键/占位/发版接线
cargo audit --file Cargo.lock --ignore RUSTSEC-2026-0194 --ignore RUSTSEC-2026-0195
# 两条豁免与根 release.yml 同口径（quick-xml 0.38 的 CVSS 7.5 告警；
# 升级到 0.41 需等 rune 快照升级，届时删除豁免）。
cargo build --release                                   # 发布构建
```

对齐报告同时刷新并入库：

```bash
node scripts/check-rune-parity.mjs --release --write   # 更新 prd/rune-migration/parity-report.md
```

## 3. 打包

```bash
cd apps/desktop-rune
node scripts/package.mjs
# dist/Qraft-<ver>-Windows-Amd64-Rune-Portable.zip
# dist/Qraft-<ver>-Windows-Amd64-Rune-Portable.zip.sha256
# dist/qraft-rune-sbom.cdx.json（CycloneDX 1.5）
```

zip 内容：`qraft-rune.exe`、`README.md`（`prd/rune-migration/PORTABLE-README.md`）、`VERSION.txt`、
`qraft-rune-sbom.cdx.json`。脚本内置 4 轮重试，规避 Defender 扫描锁文件导致的空 zip；
打包前用 exe 的 `VERSIONINFO` 校验版本（`build.rs` 注入），拒绝「旧 exe + 新版本号」的错配产物。
`rune-sbom.mjs` 直接读 `apps/desktop-rune/Cargo.lock` 生成应用 + 全部依赖组件，
覆盖 rune-dev 路径依赖；Tauri 壳的 SBOM 仍由 CI 的 cargo-cyclonedx 生成。

产物校验：

```bash
certutil -hashfile dist/Qraft-<ver>-Windows-Amd64-Rune-Portable.zip SHA256
# 与 .sha256 文件第一列逐字符一致
```

## 4. 测试验收

按 `docs/release-checklist.md` §8 执行：解压 zip → 启动 → 10 个 P0 工具 → 编辑器/文档三件套 →
数据目录隔离 → 关闭无残留进程 → 性能与空闲 CPU 读数回填
`prd/rune-migration/01-acceptance.md`。

## 5. 灰度发布

1. 以 `vX.Y.Z-rc.N` 打 tag，创建 **Pre-release**，附 rune zip + sha256 + SBOM（Tauri 资产由 release.yml
   自动产出）。release.yml 对含 `-` 的 tag 自动置 `prerelease: true`，normalize 步骤沿用该值，
   因此灰度版不会顶掉 `/releases/latest` 指向的稳定 `latest.json`。
2. soak 至少 48 小时或一轮外部反馈；期间只修 P0/P1，修复后递增 `rc.N`。
3. 晋级条件：46 冒烟 ×2 通过、无数据损坏/崩溃、性能不低于上一稳定版基线。
4. 晋级方式：同一 commit 重新打包（校验和随构建时间变化，需重传），Release 取消 Pre-release；
   或直接发布 `vX.Y.Z` 稳定 tag。
5. 灰度期内旧稳定版资产保持可下载，便于对照与回退。

## 6. 正式发布

1. 确认版本号、双更新日志（`CHANGELOG.md` + `apps/desktop/src/lib/changelog.ts`）与 Release Notes 同源。
2. Release 附 rune 便携 zip、`.sha256`、Tauri 全平台资产、`latest.json`、SBOM。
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
- 覆盖：工具 46 项覆盖 / 版本五处一致 / README 快捷键逐键可追溯 / TODO·FIXME 零残留 / 发版接线存在。
- 报告是机器生成的当前快照；人工审计结论仍写在 `01-acceptance.md`，两者不一致时以校验器为准并修代码或脚本。

## 9. 书面边界

- GitHub CI 不能编译本壳：`apps/desktop-rune/Cargo.toml` 依赖仓库兄弟目录的 rune-dev 快照
  （约 185 MB），干净 checkout 无法解析 path 依赖。编译门禁由 `scripts/check.sh` 在本地/发版机器强制执行。
- 只发布 Windows x64：Mica、Windows Media Foundation、HKCU 文件关联均为 Windows 优先实现；
  macOS / Linux 未做发布验证，不产出未经验证的资产。
- 便携包不接自更新：关于页的更新检查只读官方 `latest.json`，安装动作运行官方安装包，不替换 `qraft-rune.exe`。
