# 第三十轮计划（2026-12-14）：功能级平价收口

## 0. 目标与验收口径

目标：以 Tauri 版为功能真相源、Argus 为工艺/性能基准，补齐 `apps/desktop-rune` 当前仍缺失的
**可见功能**（非 CAP-B 书面边界），保持单一逻辑源（`#[path]` 复用 GPUI 纯逻辑），并复验发版链路。

Oracle：

1. `apps/desktop-rune/scripts/check.sh` 连续两遍退出码 0（fmt + clippy -D warnings + test）。
2. `node scripts/check-rune-parity.mjs --release` 退出码 0（tools 46/46、release 20/20）。
3. `node scripts/release.mjs --skip-audit` 退出码 0（干净树 → 门禁 → 冒烟 ×2 → parity →
   `build --release --locked` → 打包 → 独立复验 → 清单）。
4. 新增功能均有单测覆盖；不引入假按钮与占位符（parity 的 TODO/FIXME 扫描为 0）。

## 1. 差距来源

用 Tauri 工具 locale（`apps/desktop-tauri/src/i18n/locales/tools/*.zh.json`）反查 Rune 源码命中率，
再逐工具对照实现，排除纯文案差异后确认以下真实功能缺口：

| 工具          | Tauri 能力                                                                                                                     | Rune 现状                                        |
| ------------- | ------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------ |
| JSON 格式化器 | 多格式自动解析（JSON5/XML/URL/Properties/YAML/TOML）、12 种键排序、JSONPath + JMESPath 双引擎、转义/去转义/嵌套展开/时间戳互转 | 严格 JSON、单一升序开关、仅 JSONPath、无快捷动作 |
| 时间戳转换器  | 本地时区默认、本地化结果行（含星期/相对时间）、现在按钮                                                                        | 默认 UTC、后端英文汇总、无现在按钮               |
| IP 解析器     | IPv4/IPv6 地址与 CIDR、子网/广播/可用主机/PTR                                                                                  | 仅裸 IP 分类                                     |
| Cron 解析器   | 常用表达式预设                                                                                                                 | 手输表达式                                       |

## 2. 分阶段节点

| 节点                               | 交付标准                                                                                                       | 验收方式                                                     | 预估      |
| ---------------------------------- | -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ | --------- |
| P1 JSON 多格式 + 键排序 + JMESPath | 复用 `json_ops` 纯函数；`sort` 下拉 13 档；`engine` 分段；XML/JSON5/URL/escaped 输入可格式化；查询支持两种引擎 | 新增 4 条单测（多格式/排序/JMESPath/排序状态）；`cargo test` | 60–90 min |
| P2 JSON 快捷动作                   | 输入卡新增转义/去转义/嵌套展开/时间戳菜单；4 个动作与 Tauri 同语义（转义类写输出，转换类写回输入）             | 纯函数 + 状态层 2 条单测；46 工具渲染冒烟                    | 45–60 min |
| P3 时间戳结果本地化 + 现在         | 结果行随界面语言；空时区回退 `local`；星期按所选时区计算；相对时间含 yesterday 等特例；现在按钮写入当前毫秒    | 双语用例断言标签/星期/相对时间；既有双向转换用例更新         | 45–60 min |
| P4 IP 解析 CIDR                    | IPv4/IPv6 皆支持 `addr/prefix`：网络/掩码/广播/可用主机/总数/PTR/完全展开/作用域                               | 新增 CIDR 与 IPv6 断言；非法前缀报错                         | 45–60 min |
| P5 Cron 预设                       | 输入卡下拉 8 个常用表达式，选择即写入并执行                                                                    | 46 工具渲染冒烟 + 既有 cron 用例                             | 20–30 min |
| P6 门禁与发版复验                  | check.sh ×2、parity、release 全链路、文档与账本回填                                                            | 命令退出码与日志                                             | 60–90 min |

## 3. 风险与边界

- `json_ops` 位于 `apps/desktop-gpui/src/ui/tools/`，已确认零 GPUI 依赖（仅 serde/rand），
  沿用 `video_to_gif_gif.rs` 的 `#[path]` 先例；不复制业务规则。
- 新增 `jmespath` 依赖与 GPUI 同版本（0.5），本地 cargo 缓存已有，`--locked` 兼容。
- 排序/查询/快捷动作都在工具执行线程或 UI 状态层完成，不新增 IPC 与网络访问。
- 以下为 CAP-B 书面边界，本轮不动：PDF 表单/标注编辑、Office 版式还原与写回、
  Markdown 内联 HTML、popout 跨窗口共享实体、安装器签名与 macOS/Linux 发布验证。
