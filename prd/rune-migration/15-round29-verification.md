# 第二十九轮验收记录：双语错误收口、输入健壮性与栈溢出修复

> 2026-12-14 · 基线 `main` @ `9b1944e`（desktop-rune 0.3.8）
> 口径沿用 `00-implementation-plan.md`：布局/信息架构以 Qraft GPUI/Tauri 为准，
> 工艺/动效/性能以 Argus 为基准。本轮不扩张功能面，集中修复用户可见缺陷并复核交付链路。

## 1. 本轮落地

### 1.1 工具错误与实体注释双语收口

对 46 个工具逐项执行「空输入 + 垃圾输入」扫描（使用同一份默认参数），未发现 panic，
但暴露三类用户可见缺陷，均已修复：

- `cron_parser`：共享逻辑返回的 `tools.cron_parser.error_*` 键被原样展示。执行层现在按
  `Lang` 翻译（5 段/6 段要求、无效表达式分别给出中英文可读文案），未知键回退「Cron 表达式无效」。
- `number_base_converter`：错误文本里的 `tools.number_base_converter.error_*` 与
  `{{base}}` 占位被原样展示。现在输出「空输入 / 不是有效的 N 进制数」或
  「Empty input / Not a valid base-N number」。
- `json_formatter`：实体生成错误硬编码中文，且 `generate_entity_code` 固定传 `Lang::ZhCn`。
  现在解析失败、未知实体语言、JSONPath 错误、序列化失败都跟随界面语言；实体注释也随语言。
- 共享逻辑 `EntityLanguage::label()` 只有中文标签，英文注释会出现「Java 类」。改为按 `Lang`
  返回双语标签（`matches!` 判断，两壳通用），并新增共享用例覆盖中英文。
- 草稿恢复：`drafts.json` 保存的「未命名 N」标签名在切换语言后仍是旧文案。恢复时对无路径
  标签按当前语言与顺序重新生成（`Untitled N` / `未命名 N`），有路径标签保持原名。

### 1.2 全工具输入健壮性回归

新增 `every_tool_survives_empty_and_garbage_input`：46 工具 × 空输入/垃圾输入，断言
不 panic、错误非空、输出/状态/错误均不含 `tools.` 原始 i18n 键。该用例同时作为
后续新增工具的错误文案门禁。

### 1.3 查找替换栏栈溢出（debug）

`qraft-rune --scene editor-find` 在 debug 构建下稳定栈溢出（release 因优化后帧更小
而不触发）。PE 头确认主线程栈仅 1 MiB；`build.rs` 对 Windows 目标追加
`/STACK:8388608`，提交量仍按需增长。修复后 debug 26 个无头场景全部退出码 0，
release PE 的 `SizeOfStackReserve` 实测 8 MiB。

### 1.4 发版元数据工具链修正

`release-meta.mjs` 在仓库根采集 `rustc --version`（stable 别名 1.100.0），而二进制由
`apps/desktop-rune/rust-toolchain.toml` 固定的 1.99.1 编译。改为在工具目录采集，
`VERSION.txt` / SBOM 的 `rustc` 与实际构建一致（与第二十八轮快照路径缺陷同类：
打包与复验共用同一错误路径会「自洽通过」）。

## 2. 质量门禁

```text
cargo fmt --check                       通过
cargo clippy --all-targets -D warnings  通过
cargo test                              330 passed / 0 failed / 1 ignored
46 工具 headless 冒烟 1/2               1 passed / 330 filtered
46 工具 headless 冒烟 2/2               1 passed / 330 filtered
node scripts/check-rune-parity.mjs --release
  tools 46/46 · versions 0.3.8 · shortcuts 40/40 · todo 0 · release 20/20 — 通过
node scripts/release.mjs --check        退出码 0（静态接线）
```

终门禁 `bash scripts/check.sh` 连续两遍：330 passed ×2。

共享逻辑回归：`apps/desktop-gpui` 的 `cargo check --all-targets` 退出码 0（约 2 分钟），
`cargo test --bin qraft-gpui json_entity` **11 passed / 0 failed**（含新增的双语标签与
根不是对象注释用例）。

## 3. 性能（release，本机）

| 项               | 结果                                                                                                                      |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------- |
| 外部启动（三轮） | **2866 / 78 / 62 ms**（首轮为新二进制 Defender 首扫；第二十八轮 176/109/78）                                              |
| RSS（三轮）      | 83.2 / 83.6 / 83.1 MB（第二十八轮 84.4–84.8）                                                                             |
| 空闲 CPU（10s）  | 0% / 0% / 0%                                                                                                              |
| 应用内启动阶段   | `enter run` 0.6–0.8 ms、`app created` 1.5–5.8 ms、视图 theme 0.10 / titlebar 0.08 / sidebar 0.38–0.45 / page 0.90–0.94 ms |
| release 二进制   | 75,119,104 B（71.6 MiB），`FileVersion 0.3.8`                                                                             |

热启动 62–78 ms 优于第二十八轮最好一轮 78 ms；RSS 略降；空闲 CPU 持平。

## 4. 制品与发版链路

```text
node scripts/release.mjs --skip-audit   退出码 0（质量门禁 → 冒烟 ×2 → parity
                                        → build --locked → package → verify → manifest）
便携包        Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip  28.6 MB
SHA-256       932f26a4e4e95528997ca8d0728d553f5510e3ef963ed6080b7b1b2223842c1e
独立复验      verify-portable.mjs --require-clean 退出码 0
              SHA-256 一致 / 条目 4/4 / VERSIONINFO 0.3.8 / SBOM 741 组件
VERSION.txt   git 750dba0（clean）· rustc 1.99.1 · rune-snapshot-sha256 40cdac22…
产物冒烟      解压 zip 后运行 qraft-rune.exe --scene welcome 退出码 0（PNG 322,409 B）
```

## 5. 仍保留的边界

- `cargo audit` 未在联网 advisory-db 上运行；第二十八轮的离线复核结论（12 条 allowed
  warnings、0 vulnerabilities）仍然有效，CI/发布机走正常刷新。
- 外部启动首轮 2866 ms 为新构建首次扫描（未签名 71.6 MiB exe）；热启动 62–78 ms。
- 分发存在目录外 id 告警 `json_repair`（历史遗留死分支，parity 仅告警不失败）。
- `toml` 依赖在 manifest 中被标记未使用（警告，历史遗留；按仓库约定不擅自删除）。
- 便携包只发布 Windows x64；macOS / Linux 未做发布验证。
- 制品 `VERSION.txt` 记录源码提交 `750dba0`；其后提交仅为验收文档与账本，不改变二进制与打包输入。
  在最终 HEAD 上复跑 `verify-portable --require-clean` 会因该文档提交报 VERSION.txt/SBOM
  git 与 HEAD 不一致（预期差异）；在产物源提交 `750dba0` 上的独立复验已退出码 0。
