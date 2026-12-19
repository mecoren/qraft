# 第三十轮验收记录：功能级平价收口（JSON / 时间戳 / IP / Cron）

> 2026-12-14 · 基线 `main` @ `e446455`（desktop-rune 0.3.8）
> 口径沿用 `00-implementation-plan.md`：功能以 Tauri 版为真相源，布局/信息架构以
> Qraft GPUI/Tauri 为准，工艺/动效/性能以 Argus 为基准。

## 1. 差距来源与选择

用 Tauri 工具 locale（`apps/desktop-tauri/src/i18n/locales/tools/*.zh.json`）反查 Rune 源码，
再逐工具对照实现，排除纯文案差异后确认 5 个真实功能缺口（详见 `16-round30-plan.md`
§1）。选择标准：用户主路径可见、可复用现有纯逻辑、不触碰 CAP-B 书面边界。

## 2. 本轮落地

### 2.1 JSON 格式化器：多格式解析、12 种键排序、JMESPath 双引擎

- 复用 GPUI 纯逻辑 `apps/desktop-gpui/src/ui/tools/json_ops.rs`（`#[path]`，零 GPUI 依赖），
  与 Tauri `parseSmart` 同口径：JSON5 / XML / URL 参数 / Properties / YAML / TOML /
  转义字符串均可作为输入；状态栏显示嗅探到的格式（`XML` / `JSON5` / `escaped`）。
- 键排序由单一 `sort_keys` 开关升级为 13 档 `Select`（保持原序 + 12 种模式，含自然/
  长度/十六进制/反转/随机），排序在值上递归应用，数组顺序不变（与 Tauri `sortJsonKeysBy` 一致）。
- 查询新增 `engine` 分段（JSONPath / JMESPath），JMESPath 使用与 GPUI 同版本的
  `jmespath 0.5`；查询结果数量与引擎名进入状态栏。
- 严格 JSON 快路径仍交给 qraft-core 后端格式化（`build --locked` 已含新依赖），
  非 JSON/排序路径先智能解析再交后端，统计信息与缩进选项不变。

### 2.2 JSON 快捷动作：转义 / 去转义 / 嵌套展开 / 时间戳互转

输入卡标题栏新增 4 个动作（与 Tauri 同语义）：

- **转义 / 去转义**：输入不变，结果写输出；去转义失败把错误写入输出区错误位。
- **嵌套展开**：`expandNestedJson` 语义，展开字符串叶子里的 JSON 后写回输入并重新格式化，
  无命中时如实提示且不改输入。
- **时间戳互转**：下拉选择「时间戳 → 日期 / 日期 → 时间戳」，批量改写后写回输入并重新格式化。
- 快捷动作结果同步写入当前 JSON 文档标签，切换标签不丢失。

实现拆成 `run::json_escape/json_unescape/json_expand_nested/json_convert_timestamps`
纯函数与 `tools::json_*_current` 状态层函数，UI 只转发事件，便于单测。

### 2.3 时间戳转换器：本地化结果行与「现在」按钮

- 空时区默认回退 `local`（原为 UTC），与 Tauri 默认行为一致。
- 结果行由后端英文汇总改为按 `extra` 本地化：Unix 秒/毫秒、ISO 8601、本地时间、UTC 偏移、
  星期、年内第几天、ISO 周号、相对时间；双语跟随界面语言。
- 星期按所选时区重新计算（后端 `weekday_index` 是 UTC 语义，跨日时区会差一天）；
  相对时间按 `Intl.RelativeTimeFormat` 口径（过去为负、最大合适单位、yesterday/last week
  等特例），并修正后端 `now - target` 的符号方向。
- 输入卡新增「现在」动作：写入当前毫秒并执行，对应 Tauri 的 Now 按钮。

### 2.4 IP 解析器：IPv4 / IPv6 CIDR 子网

`ip_parser` 从「裸 IP 分类」升级为 `地址/前缀` 解析：

- IPv4：整数/十六进制/二进制、CIDR、子网掩码、通配符、网络/广播地址、可用主机范围与数量、
  总地址数、`in-addr.arpa` PTR、A–E 分类与保留段标记；`/31` `/32` 按 RFC 3021 处理。
- IPv6：压缩/完全展开、CIDR、网络地址、子网末地址、总地址数（`/0` 输出 2^128 十进制文本）、
  `ip6.arpa` nibble PTR、回环/组播/未指定/链路本地/唯一本地作用域、IPv4-mapped。
- 前缀越界（如 `/33`）返回可读错误。

### 2.5 Cron 解析器：常用表达式预设

输入卡新增 8 个常用表达式下拉（每分钟 / 每 5 分钟 / 每小时 / 每天零点 / 工作日 9 点 /
每周日零点 / 每月 1 号 / 每年 1 月 1 日），选择即写入输入并执行。

## 3. 质量门禁

```text
bash scripts/check.sh          第 1 遍：370 passed / 0 failed / 1 ignored
bash scripts/check.sh          第 2 遍：370 passed / 0 failed / 1 ignored
cargo fmt --check              通过
cargo clippy --all-targets -D warnings  通过
node scripts/check-rune-parity.mjs --release
  tools 46/46 · versions 0.3.8 · shortcuts 40/40 · todo 0 · release 20/20 — 通过
```

新增/更新用例：`json_formatter_sorts_keys_by_all_modes`、
`json_formatter_parses_non_json_formats`、`json_formatter_queries_with_jmespath`、
`json_quick_actions_escape_unescape_expand_and_timestamps`、`json_quick_actions_write_state`、
`timestamp_rows_follow_the_interface_language`、`ipv4_subnet_and_ip_parser`（CIDR/IPv6 断言）
以及既有 cron/时间戳用例。

## 4. 发版链路

```text
node scripts/release.mjs --skip-audit   退出码 0（干净树 → 门禁 → 46 冒烟 ×2 → parity
                                        → cargo build --release --locked → package →
                                        verify-portable --require-clean → manifest）
release 构建                    22 分 12 秒（含新增 jmespath 依赖）
便携包                         Qraft-0.3.8-Windows-Amd64-Rune-Portable.zip  28.8 MB
SHA-256                        70adcfeae7fad2a96be97f156acd2e88a616d7d83be8a1e3fba0e8b46860b8f7
独立复验                       verify-portable --require-clean 退出码 0
                               SHA-256 一致 / 条目 4/4 / VERSIONINFO 0.3.8 / SBOM 744 组件
VERSION.txt                    git e446455（clean）· rustc 1.99.1 · rune 快照 40cdac22…
产物冒烟                       解压 zip 后运行 qraft-rune.exe --scene welcome 退出码 0（PNG 323,282 B）
元素树                          release 包内 JSON 工具页存在 Key sort / Query engine /
                               JMESPath / Escape / Unescape / Expand nested / Timestamps
```

`--skip-audit` 的口径与第二十八/二十九轮一致：本机网络不可达 GitHub advisory-db，
离线缓存复核仍为 12 条 allowed warnings、0 vulnerabilities；联网发布机走正常刷新。

## 5. 性能（release，本机）

| 项               | 结果                                                                       |
| ---------------- | -------------------------------------------------------------------------- |
| 外部启动（三轮） | **2814 / 79 / 64 ms**（首轮为新构建 Defender 首扫；第二十九轮 2866/78/62） |
| RSS（三轮）      | 83.1 / 83.4 / 84.3 MB（第二十九轮 83.1–83.6）                              |
| 空闲 CPU（10s）  | 0% / 0% / 0%                                                               |
| 应用内启动阶段   | `enter run` 0.6–0.7 ms、`app created` 1.7–5.8 ms、各视图 0.08–0.92 ms      |
| release 二进制   | 72.3 MiB（VERSIONINFO 0.3.8）                                              |

热启动最好一轮 64 ms，较第二十九轮 62–78 ms 持平；RSS、空闲 CPU、应用内阶段均无回归。

## 6. 仍保留的边界

- **IP 归属地在线查询**仍未接入 Rune（Tauri 经 `ip_lookup` 白名单访问 ip-api.com）；
  涉及新增网络出口与线程回写，留待单独立项，本轮只做离线解析。
- **Cron 自然语言描述**仍缺（Tauri 用 cronstrue、GPUI 有简化 describe）；本轮只补预设，
  避免把 GPUI UI 层描述函数下沉为跨壳重构。
- **正则测试器**的单元测试页签、表达式解释与快速参考仍未对齐 Tauri。
- CAP-B 书面边界不变：PDF 表单/标注编辑、Office 版式还原与写回、Markdown 内联 HTML、
  popout 跨窗口共享实体、安装器签名与 macOS/Linux 发布验证。
- `cargo audit` 未在联网 advisory-db 上运行（离线复核结论有效）。
- 分发仍存在目录外 id 告警 `json_repair`（历史遗留死分支，仅告警）。
