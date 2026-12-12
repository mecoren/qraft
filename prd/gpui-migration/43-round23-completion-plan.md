# 第二十三轮实施计划（发版流程对齐与 GPUI 发布产物）

> 基线：`main` @ `406862e`（第二十二轮收口）· 日期：2026-12-13
> 口径：布局与目录以 Qraft Tauri 为基准，组件工艺与运行时性能以 Argus 为基准；
> Windows 本机是唯一可运行验证环境，macOS/Linux 以 CI 真编为验收。
> 目标：把 GPUI 壳接入与 Tauri 壳同一套 tag 发版流水线，补齐 Argus 式的
> 「tag ↔ 版本文件 ↔ 双更新日志」前置校验，产出多平台发布资产并纳入对齐度校验。

## 0. 本轮范围

| 轨道 | 内容 | 完成判据 |
| ---- | ---- | -------- |
| A. 发版前置校验 | 新增 `scripts/verify-release-tag.mjs`：tag 格式、6 处版本来源、`CHANGELOG.md`、`changelog.ts`、tag 在 `origin/main` 上 | 正确 tag 退出码 0；错误 tag/版本/日志缺失退出码 1 并给出可读原因 |
| B. GPUI 发布构建 | `release.yml` 新增 `gpui` 矩阵 job：Windows x64/arm64、Linux x64/arm64、macOS x64/arm64 构建 release 并打包 | workflow 结构校验通过；矩阵覆盖 6 平台 |
| C. 发布资产 | 打包脚本支持 `--release --bin --platform --arch`；上传 artifact；`publish-extras` 追加 GPUI 资产并生成 SHA256SUMS | 本地产出归档内含二进制 + README + VERSION；命名与 Tauri 资产不冲突 |
| D. 对齐校验扩展 | `check-gpui-parity.mjs` 增加发版工作流契约校验（tag 校验步骤、GPUI job、打包命令、publish-extras 匹配、发布文档） | 校验项全绿，输出纳入对齐报告 |
| E. 本地验证 | YAML 解析、打包脚本实跑、parity、GPUI fmt/clippy/test、workspace 测试、前端四项、46 工具冒烟 ×2、性能三轮 | 全部退出码 0 或读数达阈值 |
| F. 文档与提交 | 计划 / 验收 / 对齐报告 / PORTABLE-README 回填，按阶段提交 | 文档与实测一致，`git status` 干净 |

## 1. 阶段与节点

### P1 发版前置校验（先有守门，再接流水线）

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P1-1 | `verify-release-tag.mjs`：解析 `vX.Y.Z`，核对 package.json / tauri.conf.json / 根 Cargo.toml / src-tauri / desktop-gpui / desktop-rune 六处版本 | `node scripts/verify-release-tag.mjs v0.3.8` 通过 |
| P1-2 | 双更新日志校验：`CHANGELOG.md` 的 `## [0.3.8]` 段与 `changelog.ts` 的 `version: '0.3.8'` | 缺任一项时退出码 1 |
| P1-3 | tag 在 `origin/main` 上：`git merge-base --is-ancestor <tag> origin/main`，`--skip-git` 供无仓库环境使用 | 本地 v0.3.8 通过；伪造 tag 失败 |
| P1-4 | `release.yml` audit job 增加 checkout `fetch-depth: 0` 与 tag 校验步骤（仅 tag 触发） | workflow 可解析；步骤顺序正确 |

### P2 GPUI 发布构建与打包

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P2-1 | 扩展 `package-gpui-portable.mjs`：`--release --bin <path> --platform <windows\|linux\|macos> --arch <x64\|arm64> --out-dir <dir>`，按平台选 zip/tar.gz | 本机实跑产出 `Qraft-GPUI-0.3.8-Windows-Amd64.zip` |
| P2-2 | 归档内容固定为二进制 + `README.md`（PORTABLE-README）+ `VERSION.txt`；Windows 保留 Defender 占用重试 | 解压核对三件套 |
| P2-3 | `release.yml` 新增 `gpui` job：6 平台矩阵、各自安装依赖、`cargo build --release --locked --target <triple>`、调用打包脚本、上传 `qraft-gpui-*` artifact | 矩阵与二进制路径一致 |
| P2-4 | Linux 依赖复用 CI `gpui-linux` 清单；macOS 原生 + x86_64 交叉；Windows x64 原生 + arm64 交叉 | 与既有 CI job 口径一致 |

### P3 发布资产与对齐校验

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P3-1 | `publish-extras` 下载 pattern 扩为 `qraft-{portable,sbom,gpui}-*`，追加 GPUI 归档到 Release | pattern 覆盖三类资产 |
| P3-2 | 同 job 生成 `Qraft-GPUI-<ver>-SHA256SUMS.txt`（仅 GPUI 资产），随附上传 | 本地对归档计算校验和一致 |
| P3-3 | `check-gpui-parity.mjs` 新增两项：`发版标签校验`（调用 verify 脚本 `--skip-git`）与 `发版流水线`（release.yml 契约标记） | 6/6 → 8/8 |
| P3-4 | `normalize-assets` 不改名/不删除 GPUI 资产（名称前缀不落入 Tauri 映射） | 静态检查映射规则 |

### P4 本地验证

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P4-1 | Python `yaml.safe_load` 解析 release.yml；确认 job 图与步骤 | 解析无异常 |
| P4-2 | 打包脚本实跑 + 解压核对 + `sha256sum` 对照 | 三件套齐全、校验和一致 |
| P4-3 | `node scripts/check-gpui-parity.mjs` | 8/8 通过 |
| P4-4 | GPUI：`cargo fmt --check`、`cargo clippy --all-targets -- -D warnings`、`cargo test --locked` | 全部退出码 0 |
| P4-5 | workspace：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` | 全部退出码 0 |
| P4-6 | 前端：prettier / lint / typecheck / 全量 test | 全绿 |
| P4-7 | release 冒烟 ×2 + 性能三轮 | `TOTAL 46 FAIL 0` ×2；首帧 ≤550ms、RSS ≤100MB、空闲 CPU ≤1% |

### P5 文档与提交

| 节点 | 任务 | 验证 |
| ---- | ---- | ---- |
| P5-1 | `44-round23-verification.md` 记录实测输出；更新 `42-parity-report.md` | 与命令输出一致 |
| P5-2 | `PORTABLE-README.md` 增补发布资产、校验和、回滚说明与平台边界 | 与 workflow 命名一致 |
| P5-3 | 分阶段提交（计划 / 发版接入 / 文档），Conventional Commits + 中文描述 | `git status` 仅剩预期文件 |

## 2. 明确边界（沿用已确认决策）

| 项 | 状态 |
| -- | ---- |
| GPUI 独立安装包 / 代码签名 / 公证 | 本轮只产便携归档；安装器与签名随后续安装器批次 |
| GPUI 自动更新 | 继续复用 Tauri `latest.json` + NSIS 验签；GPUI 资产不进入 updater manifest |
| Linux / macOS 真机运行 | 本机无真机；发布资产由 CI 构建，README 标注运行验证边界 |
| PDF 渲染 / Office 版式 / Markdown WYSIWYG / LSP | 按 CAP 决策保留 |
| 灰度发布 | 沿用 `prd/14-build-and-distribution.md`：canary manifest + stable manifest，GPUI 便携资产不参与 |

## 3. 风险

- `release.yml` 只在 tag/手动触发，矩阵 job 无法在本地完整执行；以 YAML 结构校验 + 单平台打包实跑替代。
- Windows arm64 与 macOS x64 为交叉编译，GPUI 依赖可能存在目标特有问题；若 CI 失败，按平台降级为原生 runner 并登记。
- 新增 GPUI job 会拉长 Release 时长；使用独立 rust-cache key，避免与 Tauri build 互相挤占。
- `publish-extras` 新增资产后，Release 列表变长；命名带 `GPUI` 前缀避免与 Tauri 资产混淆。
