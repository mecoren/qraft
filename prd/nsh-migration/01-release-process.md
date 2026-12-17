# 01 · desktop-nsh 发版流程

> 适用：`apps/desktop-nsh`（`qraft-nsh`，Native Shell 0.10 Windows x64）。
> 对齐基准：`prd/14-build-and-distribution.md`（Tauri）、
> `prd/gpui-migration/05-release-process.md`（GPUI）、
> `prd/rune-migration/04-release-process.md`（Rune）。
> 自动化入口：`.github/workflows/ci-nsh.yml`、`.github/workflows/release-nsh.yml`。

## 1. 版本号管理

- 唯一手改来源：`apps/desktop/package.json`。
- `bash scripts/bump-version.sh <x.y.z>` 同步 7 处：根 `Cargo.toml` 的
  `[workspace.package]`、`apps/desktop/src-tauri/Cargo.toml` 与 `tauri.conf.json`、
  `apps/desktop-gpui/Cargo.toml`、`apps/desktop-rune/Cargo.toml`、
  `apps/desktop-nsh/Cargo.toml`。
- 随后在 `apps/desktop-nsh` 执行 `cargo update -p qraft-nsh -p qraft-core -p qraft-runtime`
  刷新 `Cargo.lock` 版本行。
- `node scripts/verify-release-tag.mjs v<x.y.z>` 校验 tag 格式、7 处版本一致、
  `CHANGELOG.md` 与 `apps/desktop/src/lib/changelog.ts` 双更新日志、GPUI About
  同步以及 tag 在 `origin/main` 祖先（CI 使用 `fetch-depth: 0`）。
- `node scripts/check-nsh-parity.mjs` 额外校验 nsh 目录数量、禁用第三方 UI 依赖、
  中英 key、布局/动效常量、工作流与打包脚本接线。

## 2. 自动化构建校验（CI）

`.github/workflows/ci-nsh.yml` 在 `windows-latest` 执行，本地等价命令：

```bash
node scripts/check-nsh-parity.mjs
cd apps/desktop-nsh
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
cargo build --locked
./target/debug/qraft-nsh.exe --smoke
./target/debug/qraft-nsh.exe --smoke-tools
./target/debug/qraft-nsh.exe --smoke-tools   # 连续两轮 TOTAL 46 PASS 46 FAIL 0
```

任一失败阻断合并；不依赖 Tauri/GPUI job（nsh 独立 workspace，避免依赖图互相拖慢）。

## 3. 多平台打包标准

当前已验证平台：**Windows x64**（`nsh-platform-windows 0.10.0`）。

| 产物 | 命名 | 生成方式 |
| ---- | ---- | -------- |
| 主程序 | `qraft-nsh.exe` | `cargo build --release --locked` |
| 便携归档 | `Qraft-NSH-<ver>-Windows-x64.zip` | `node apps/desktop-nsh/scripts/package-windows.mjs --skip-build --out-dir extras/nsh` |
| 安装器（未签名） | `Qraft-NSH-<ver>-Windows-Amd64-Setup.exe` | `apps/desktop-nsh/scripts/package-nsh-installer.ps1`（NSIS 3，写 HKCU 快捷方式/卸载项与 40 扩展名 OpenWith 关联） |
| 更新/下载清单 | `latest-nsh.json` | 打包脚本生成（version / url / sha256 / size） |
| 校验和 | `SHA256SUMS.txt` | 覆盖 exe / zip / manifest / 安装器 |

- 归档平铺（exe + README.md + VERSION.txt），无目录壳。
- 安装器未签名，不写 HKLM，不改默认打开方式；只写 HKCU OpenWithProgids
  （ProgID `Qraft.Nsh`，40 扩展名，与 GPUI / Tauri 对齐），卸载时对称移除。
- 其他平台（Linux/macOS/ARM64）需对应 nsh 后端 runner 验收，当前不产出资产。

## 4. 测试验收

发版 job 在构建后强制执行：

1. `cargo test --locked`（236 单测 + 共享纯逻辑测试）
2. `qraft-nsh --smoke`：目录 48 / 工具 46 / 后端 10
3. `qraft-nsh --smoke-tools` 连续两轮 `TOTAL 46 PASS 46 FAIL 0`
4. `check-nsh-parity` 与 `verify-release-tag` 静态门禁
5. 打包后 `sha256sum -c SHA256SUMS.txt` 复算校验和
6. 发布前人工核对：深色/亮色主题、中/英语言、设置/更新弹窗/工作区/工具执行截图走查；
   本地性能脚本 `scripts/nsh-perf.ps1` 记录启动 / RSS / 空闲 CPU。

## 5. 灰度发布（rc）

1. 预发布 tag：`v<x.y.z>-rc.N`；`release-nsh.yml` 对 `*-rc.*` 标记 Pre-release，
   资产仅作手工灰度下载，不覆盖稳定用户入口。
2. soak 至少 24 小时：收集启动失败、46 工具执行异常、窗口态/偏好读写与安装/
   卸载反馈；不在 rc 期间追加功能。
3. 阻断问题修复后递增 `N` 重打 rc；全部通过后打正式 `v<x.y.z>`。
4. 正式 Release 上传同一套 zip / Setup / manifest / SHA256SUMS。

## 6. 正式发布步骤

1. `bash scripts/bump-version.sh <x.y.z>` + 各 workspace `cargo update`，同步写
   `CHANGELOG.md` 与 `apps/desktop/src/lib/changelog.ts`（同一次提交）。
2. 本地跑全量门禁（第 2 节 + 第 4 节）；`git status` 确认无截图/密钥/临时产物。
3. `git tag v<x.y.z> && git push origin main --tags`。
4. `release-nsh.yml` 自动完成 audit → Windows build/test/smoke → 便携 zip →
   NSIS 安装器 → SHA256 复算 → GitHub Release 上传。
5. 发布后核对 Release 资产名、大小、SHA256SUMS 与 `latest-nsh.json`，记录到验收日志。

## 7. 异常回滚预案

- **资产级回滚**：保留最近两个稳定版 zip / Setup / SHA256SUMS；撤包时删除问题版本
  资产并在 Release 说明标注，不覆盖其他版本。
- **安装器回滚**：卸载问题版本后安装上一稳定版；用户数据
  （`config.json` / `history.jsonl` / `prefs.json` / `.window-state.json`）保持向后
  兼容，回滚不执行破坏性迁移；旧版本忽略未知字段（含 `tool_prefs.nsh_ui`）。
- **配置回滚**：`prefs.json` 与 `config.json.tool_prefs.shell_ui` 采用最后写入者胜出，
  回滚到 GPUI/Tauri 后仍可读取；nsh 专属字段集中在 `tool_prefs.nsh_ui`，删除不影响
  其它壳。
- **窗态回滚**：`.window-state.json` 为共享格式，异常条目可在启动前删除，回退到
  默认 1200×800 逻辑窗口；nsh 启动时会按屏幕工作区夹取尺寸。
- **演练**：每个稳定版发布前用最近两份归档模拟「撤包 → 恢复上一版 → 校验
  SHA256SUMS」，结果写入验收记录。

## 8. 与参考实现的差异（已登记）

- 仅 Windows x64；未签名；无自动安装器更新链路（仅 `latest.json` 更新检查）。
- nsh 壳已消费文件打开参数（`[file]` / `--open <path>`）并在安装器与「设置 → 通用」
  对称注册/撤销 40 扩展名关联。
- 详细功能边界见 `02-alignment-report.md`。
