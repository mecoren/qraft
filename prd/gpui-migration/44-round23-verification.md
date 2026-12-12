# 第二十三轮验收记录（发版流程对齐与 GPUI 发布产物）

> 基线：`main` @ `406862e` + 本轮改动 · 日期：2026-12-13
> 计划：`43-round23-completion-plan.md`
> 环境：Windows 11 x64；Rust 1.100；Node 24；pnpm 9

## 1. 本轮交付

### 1.1 发版前置校验（两壳共用）

- 新增 `scripts/verify-release-tag.mjs`：校验 `vX.Y.Z` 格式、6 处版本来源
  （`package.json` / `tauri.conf.json` / 根 `Cargo.toml` / `src-tauri` /
  `desktop-gpui` / `desktop-rune`）、`CHANGELOG.md` 段、`changelog.ts` 条目，
  以及 tag 是否为 `origin/main` 的祖先。
- `release.yml` 的 `audit` job：checkout 改为 `fetch-depth: 0`，tag 触发时执行
  `git fetch origin main --depth=1` + 校验脚本；随后复跑 `check-gpui-parity`。
  版本/日志/分支任一不一致即拦截，不进入 6 平台构建。

### 1.2 GPUI 六平台发布矩阵

- `release.yml` 新增 `gpui` job（`needs: [audit]`，90 分钟超时）：
  Windows x64 / arm64、Linux x64 / arm64、macOS arm64 / x64。
- Windows arm64 走 `windows-11-arm` 原生 runner；Linux arm64 走
  `ubuntu-22.04-arm`；Linux 依赖清单与 CI `gpui-linux` 同口径；macOS x64
  在 arm64 runner 上交叉编译。
- 构建 `cargo build --release --locked --target <triple>`，调用打包脚本生成
  便携归档，上传 `qraft-gpui-<platform>-<arch>` artifact。

### 1.3 发布资产

- `publish-extras` 依赖 `[build, gpui]`，下载 pattern 扩为
  `qraft-{portable,sbom,gpui}-*`，把 GPUI 归档追加到同一 GitHub Release。
- 新增 `Generate GPUI checksums` 步骤：只对 `Qraft-GPUI-*.zip` /
  `*.tar.gz` 生成 `Qraft-GPUI-<ver>-SHA256SUMS.txt`，重跑不会把校验和自身算进去。
- GPUI 资产不进入 `latest.json`；`normalize-assets` 的映射不匹配
  `Qraft-GPUI-` 前缀，保持原名。

### 1.4 打包脚本

- `scripts/package-gpui-portable.mjs` 支持两种模式：
  - 本地：`dist/gpui-portable-v<ver>.zip`（Windows）/ `.tar.gz`（其他平台）。
  - 发布：`--release --bin --platform --arch --out-dir` →
    `Qraft-GPUI-<ver>-<Platform>-<Arch>.zip`（Windows/macOS）/
    `.tar.gz`（Linux）。
- 归档固定包含二进制 + `README.md`（PORTABLE-README）+ `VERSION.txt`，文件
  平铺在根；Windows 保留 Defender 占用重试，GNU tar 在 Windows 下使用
  POSIX 路径 + `--force-local`；输出 SHA256 供对照。

### 1.5 对齐校验扩展

- `check-gpui-parity.mjs` 从 6 项扩到 8 项：
  - 发版标签契约：调用 `verify-release-tag.mjs v<ver> --skip-git`。
  - 发版流水线：GPUI 六平台矩阵、release 构建、打包命令、artifact 名、
    `publish-extras` pattern 与 SHA256SUMS 标记。
- 便携版文档口径增加发布资产命名与校验和检查。

## 2. 门禁结果（本机）

| 项 | 结果 |
| -- | ---- |
| `cargo fmt --check`（qraft-gpui） | 通过 |
| `cargo clippy --all-targets -- -D warnings`（qraft-gpui） | 通过（3m11s） |
| `cargo test --locked`（qraft-gpui） | **543 passed / 0 failed** |
| `cargo fmt --all -- --check`（仓库根） | 通过 |
| `cargo clippy --workspace --all-targets -- -D warnings` | 通过 |
| `cargo test --workspace --locked` | 通过（退出码 0） |
| `cargo fmt --check` / `clippy` / `check --locked`（src-tauri） | 通过（clippy 6m24s，check 16.56s） |
| `node scripts/check-gpui-parity.mjs` | **8/8 通过** |
| `node scripts/check-gpui-tools.mjs` | 46 registered / 46 expected |
| `node scripts/gen-gpui-theme/i18n/catalog --check` | 一致（7 / 2312 / 48） |
| `node scripts/check-gpui-ledger.mjs --strict` | 通过（1267 行 / 46 工具 / 零待实现） |
| `pnpm prettier --check "src/**/*.{ts,tsx,css}"` | 通过 |
| `pnpm lint` | 0 error（159 既有 warning） |
| `pnpm typecheck` | 通过 |
| `pnpm test`（全量） | **190/190 文件、2217/2217 通过（187.03s，EXIT 0）** |

### 2.1 前端全量测试负载复测

首轮全量测试与 `src-tauri` 的 clippy/check 并行，宿主同时有外部项目的 rustc 构建占满
CPU，出现 2 文件 / 9 例等待超时（非断言失败）。停止本轮并发编译、外部构建结束后重跑：

| 运行 | 环境 | 结果 |
| ---- | ---- | ---- |
| 第 1 次（全量并行） | 与 Tauri clippy/check + 外部 rustc 构建并行 | 2 failed / 188 passed 文件；9 failed / 2208 passed 用例（等待超时） |
| 第 2 次（全量并行） | 外部构建结束、CPU 空闲 | **190/190 文件、2217/2217 用例通过，187.03s，EXIT 0** |

## 3. 发版链路验证

| 项 | 结果 |
| -- | ---- |
| `release.yml` YAML 解析（Python `yaml.safe_load`） | 通过；jobs = audit / build / gpui / publish-updater-manifest / publish-extras / normalize-assets |
| `gpui` 矩阵 | 6 项：Windows x64/arm64、Linux x64/arm64、macOS arm64/x64 |
| `verify-release-tag.mjs v0.3.8` | 通过（6 处版本 + 双日志 + tag 在 origin/main） |
| `verify-release-tag.mjs 0.3.8` | 退出码 1（tag 格式非法） |
| `verify-release-tag.mjs v0.3.9 --skip-git` | 退出码 1（6 处版本不一致，逐项列出） |
| 发布归档（Windows x64） | `Qraft-GPUI-0.3.8-Windows-Amd64.zip` 24.8MB（26,025,685 B）；条目 `qraft-gpui.exe` 75387904 / `README.md` 6006 / `VERSION.txt` 69；sha256 `3215e0e6…` |
| 发布归档（Linux arm64 分支） | `Qraft-GPUI-0.3.8-Linux-aarch64.tar.gz` 24.8MB；条目 `./qraft-gpui`、`./README.md`、`./VERSION.txt`；sha256 `3d8402fd…` |
| 归档内 README | 含发布资产表与 `Qraft-GPUI-<ver>-SHA256SUMS.txt`、Linux/macOS 路径说明 |
| SHA256SUMS 模拟 | 两项哈希与打包脚本输出一致（`3215e0e6…` / `3d8402fd…`） |
| 本地便携包回归 | `dist/gpui-portable-v0.3.8.zip` 24.8MB（sha256 `38f30e51…`；Defender 占用重试 1 次后成功） |

## 4. 真实进程冒烟与性能

| 项 | 结果 |
| -- | ---- |
| 46 工具冒烟 ×2 | `TOTAL 46 FAIL 0` / `TOTAL 46 FAIL 0`（release，20s 超时） |
| 首帧 | **377 / 404 / 381 ms**（阈值 ≤550ms） |
| 外部可见 | 330 / 345 / 433 ms |
| RSS | **77.6 / 77.7 / 78.5 MB**（阈值 ≤100MB） |
| 空闲 CPU | **0.16% / 0.16% / 0.47%**（阈值 ≤1%） |
| release 二进制 | `qraft-gpui.exe` 75,387,904 bytes（本轮无 Rust 代码改动，复用第二十二轮 release 构建） |

## 5. 未完成与风险

| 项 | 状态 |
| -- | ---- |
| GPUI 安装包 / 代码签名 / 公证 | 本轮只产便携归档；安装器随后续批次 |
| Linux / macOS 真机运行 | 无真机；归档由 CI 构建，README 已标注运行验证边界 |
| 发版工作流首次真实执行 | 需下一次 tag 触发验证六平台矩阵与 `publish-extras` |
| `windows-11-arm` runner | 与 Argus 发版同口径；若 runner 不可用需回退为 windows-2022 交叉编译 |
| gpui-kit 0.13.0 | 已发布（0.12.0 之上），锁定 gpui-pre 0.3.16；vendor 的 Argus 性能补丁基于 0.3.15，需整轮 rebase，未在本轮升级 |
| 灰度发布 | 沿用 `prd/14-build-and-distribution.md` 的 canary/stable manifest；GPUI 资产不参与 |
