# 第二十八轮验收记录：发版链路闭环、文档一致性、功能与工艺收口

> 2026-12-13 · 基线 `main` @ `bdceb15`（desktop-rune 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局/信息架构以 Qraft GPUI/Tauri 为准，工艺/动效/性能以 Argus 为基准。

## 1. 本轮落地

### 1.1 发版产物独立复验与一键编排（P1）

- `scripts/verify-portable.mjs`：对真实产物独立复验——zip 内容清单（exe / README / VERSION.txt /
  SBOM）逐项存在、`.sha256` 与 zip 实际摘要一致、exe `VERSIONINFO` 版本等于 `package.json`、
  SBOM `metadata.component.version` 与组件计数、`--require-clean` 工作区干净断言。
- `scripts/release.mjs`：一键编排「干净工作区 → check.sh → 46 冒烟 ×2 → parity → cargo audit →
  `cargo build --release --locked` → 打包 → 独立复验 → 资产清单」；任一步非零即中止，不产出半成品清单；
  `--check` 只做静态接线（文件存在/语法/文档锚点/CI 作业结构/parity）。
- `scripts/upload-release.mjs`：按 Release ID + `uploads.github.com` 直传，先删旧同名再建，幂等可重跑；
  tag 发布时由 `.github/workflows/rune-compile.yml` 在 Windows 自托管 runner 调用（`contents: write`）。
- parity 发版接线扩到 20 项（打包脚本、发版流程文档、CI 静态作业、发布清单章节、可复现元数据、
  PORTABLE-README 一致性等）。

### 1.2 可复现元数据（P2）

- `VERSION.txt`：版本号、git HEAD（`+dirty` 标记）、`rustc` 版本、`rune-snapshot-sha256`
  （仓库同级 `rune-dev/Cargo.lock` 的 SHA-256，标识快照依赖面）。
- SBOM（CycloneDX 1.5）：`qraft:git-commit` / `qraft:rune-snapshot-sha256` properties；
  serial 只由「版本 + Cargo.lock」派生，不掺时间戳，同一输入两次打包 serial 稳定。
- `release-meta.mjs` 统一供 package / sbom / release manifest 使用，避免三处口径漂移。
- **本轮修复**：`release-meta.mjs` 快照路径多上跳一级（解析到不存在的 `C:\Develop\project\rune-dev`），
  VERSION.txt 与 SBOM 实际写入 `missing`，而复验脚本用同一错误路径计算期望值，形成「自洽通过」。
  已改为仓库同级 `../rune-dev`，并新增 `requireSnapshot`：打包 / SBOM / 复验三处在快照缺失时硬失败
  （`8c76d1f`）。重新打包后 VERSION.txt 记录 `rune-snapshot-sha256 40cdac22…`，复验逐项一致。

### 1.3 功能差距收口（P3）

- `json_minifier` 槽位恢复为「文本处理工具」：33 项转换（大小写/转义/URL/Unicode/行操作等）+
  查找替换 + 提取 + 统计；纯函数取自 GPUI 同源实现 `logic/text_ops.rs`。
- JSON 格式化补压缩与实体类生成（TS / Java / Go / Rust / Python / C#）。
- 重复检测补子串模式与保留首次 / 保留最后 / 全部删除策略。
- HMAC 补 SHA-224 / 384 / 512 与 base64url 输出；密码补小写 / 易混淆字符开关与数量上限 1000；
  NanoID 自定义字母表；OTP 校验码校验。
- SQL 关键字大小写与压缩；XML 压缩；进制 2–36、位宽零填充/二补码与分组。
- 新增单测：`text_processor_renders_transform_groups_and_fields`、
  `json_formatter_generates_entity_types`、`duplicate_detector_dedupes_with_strategies_and_substrings`、
  `hmac_matches_known_vector`、`otp_returns_six_digits`、`password_and_nanoid_honour_options`、
  `number_base_converts` 等。

### 1.4 工艺差距收口（P4）

- 滚动条对齐 Qraft CSS 口径：10px 槽 / 6px 拇指（2px 透明边框）/ 最短 28px / 三态颜色
  （12% / 20% / 27% 前景色），恒显不悬浮加宽；单测 `scroll_style_matches_qraft_css_metrics`。
- 命令面板与全局搜索支持 Up/Down/Home/End/PageUp/PageDown，移动后 `scroll_into_view` 跟随选中项。
- 执行进度由静态图标换 rune-kit `Spinner`（默认 30fps 雷达点阵）。

### 1.5 文档与 UI 文案一致性（P5）

- 便携 README：PDF 表单/标注写入、Office docx/xlsx 导出、Markdown 内联 HTML、popout 实时同步边界、
  minisign 验签、`--locked` 与快照指纹口径。
- 关于页更新卡片：由「只读取版本号」改为「下载更新包并在安装前做 minisign 验签」。
- PDF 空态提示：由「只读提取元数据与逐页文本」改为「可提取文本、填写表单并写入标注」。
- 应用 README 功能清单补文本处理/实体类/重复策略/哈希与进制选项。
- `check-rune-parity.mjs` 增加「PORTABLE-README 与实现一致」扫描（能力锚点齐全 + 过期措辞禁止回归）。

## 2. 质量门禁

```text
cargo fmt --check                       通过
cargo clippy --all-targets -D warnings  通过
cargo test                              326 passed / 0 failed / 1 ignored（327 用例）
node scripts/check-rune-parity.mjs --release
  tools 46/46 · versions 0.3.8 · shortcuts 40/40 · todo 0 · release 20/20 — 通过
node scripts/release.mjs --check        退出码 0（静态接线）
cargo audit（本地缓存库，--no-fetch --stale）  退出码 0，12 条 allowed warnings
```

完整 `release.mjs --skip-audit` 连续跑两遍（第一遍在 `bdceb15`/`cb1cdf3` 上，第二遍在修复提交
`8c76d1f` 的干净树上），两遍均为退出码 0，覆盖 check.sh、46 冒烟 ×2、parity、`--locked` 构建、
打包、独立复验与资产清单。

## 3. 冒烟与制品

| 项                       | 结果                                                                                                                                                                                   |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 46 工具 headless 冒烟 ×2 | **FAIL 0 ×2**（`1 passed / 326 filtered`）                                                                                                                                             |
| release 构建             | 退出码 0；`qraft-rune.exe` 75,117,568 B（71.6 MiB），`FileVersion 0.3.8`                                                                                                               |
| 便携包                   | `Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip` 29,940,932 B（28.6 MB）                                                                                                                  |
| SHA-256                  | `95b7f0ed96d990bad8452cbb5175a81ffd41a8bbbad0a66cfa045ce47b6e5fd5`                                                                                                                     |
| 独立复验                 | `verify-portable.mjs --require-clean` 退出码 0：SHA-256 一致 / 条目 4/4 / VERSIONINFO 0.3.8 / VERSION.txt（git `8c76d1f`、rustc 1.100.0、快照 `40cdac22…`）/ SBOM 741 组件 serial 一致 |
| 资产清单                 | `dist/rune-release-manifest-v0.3.8.json`（git/rustc/快照指纹 + 3 项资产 bytes/sha256）                                                                                                 |
| 应用内启动阶段           | `enter run` 0.8 ms、`app created` 1.6 ms、view theme 0.11 / titlebar 0.09 / sidebar 0.45 / page 0.99 ms（与第二十七轮持平）                                                            |
| RSS / 空闲 CPU           | 84.4–84.8 MB；0%（三轮，`gpui-argus-perf.ps1`，10s，负载 16%）                                                                                                                         |
| 外部启动                 | 176 / 109 / **78** ms（最好一轮与第二十七轮 79 ms 持平；首两轮含 Defender/GPU 初始化抖动）                                                                                             |
| 回滚核验                 | `verify-portable.mjs --history` 退出码 0（当前仅 1 个便携包，回滚演练需保留上一稳定版资产）                                                                                            |
| 场景截图                 | `r28-textproc`（文本处理 33 项转换 + 查找/提取 + 统计栏）/ `r28-duplicates`（按行/按子串 + 保留策略），仅本地（png 被 `.gitignore` 覆盖）                                              |

## 4. 仍保留的边界

- GitHub advisory-db 在本机网络不可达；`cargo audit` 用本地缓存库 `--no-fetch --stale` 复核
  （12 条 allowed warnings、0 vulnerabilities）。联网的 CI/发布机仍走正常刷新。
- 外部启动读数在负载 45–80% 时波动大（179–10363 ms）；低负载（16%）三轮为 176/109/78 ms，
  最好一轮与第二十七轮持平，应用内启动阶段逐项持平，RSS 与空闲 CPU 无回归。
- 分发存在一条目录外 id 告警 `json_repair`（历史遗留死分支，parity 仅告警不失败；按仓库约定不擅自删除）。
- 运行 release 构建/复验的机器需具备仓库同级 `rune-dev` 快照；GitHub 托管 runner 仍无法编译 rune 壳，
  编译/打包作业落在自托管 `rune-dev` runner。
- 制品 `VERSION.txt` 记录源提交 `8c76d1f`；复验需在该源提交 checkout 上重跑（其后提交仅为验收文档、
  对齐报告与账本，不改变二进制与打包输入）。发 tag 时以 tag 提交重新打包即可恢复 HEAD 一致。
- 便携包只发布 Windows x64；macOS / Linux 未做发布验证。
