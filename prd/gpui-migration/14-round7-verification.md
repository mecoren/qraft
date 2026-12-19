# 第七轮完整成熟度验收（2026-12-08）

> 计划：`12-round7-completion-plan.md`。基线：`main` @ `1e77dcf`（第六轮验收归档）。
> 口径不变：布局与功能以 Qraft Tauri 为准；组件工艺 / 动效 / 性能参照 Argus。
> 43 工具 + 4 页面 + 浮层；PDF / Office / Markdown 与 Monaco 多光标等维持 CAP 决策。

## 1. 本轮提交

| 提交 | 内容 |
| ---- | ---- |
| `829620d` | 第七轮计划 |
| `c6a52ab` | 差距表与阶段细化 |
| `d31abc7` | JSON 多文档固定 / 重命名 / 关闭确认 / 独立缩进 / 持久化 |
| `93be6a9` | 引入 `regex-syntax` / `sqlformat` / `xsd-schema` |
| `7e7c24e` | 文本比较内联 + 同步滚动开关 + 正则四模式（Unit tests / Tools） |
| `0facc30` | 图片元数据全量解析 + 证书扩展 / ASN.1 / 报告复制 |
| `8e259ef` | SQL 真方言 + XSD 真校验 |
| `ec3c290` | popout 共享工具实体与关闭回写 |
| `e808b7a` | i18n 生成物 |
| `bf91178` | 动效与交互节奏对齐 Argus（Toast / 浮层出入场 / 常量收口） |
| `34137c1` | PNG 批量压缩队列与参数对齐 |
| `dfdd110` | 启动埋点落文件、正则结果代次、动效 lint 收尾 |
| `6a18608` | 第七轮 UI 审计与验收记录 |
| `605bd69` | 第六轮审计修正（空态 / 配置区 / 实时重算 / 密钥遮罩） |
| `0f5365c` | OxiPNG 文档标记修正 |
| `57deb10` | 启动聚焦根视图，消除搜索光标空转 |
| `6489c14` | 第八轮审计与验收记录（同工作区并行批次） |

## 2. 本轮落地

### 2.1 JSON 格式化器多文档

- 文档固定（稳定置顶）、右键重命名（预填/全选/Enter 提交）、关闭一律确认（空/非空文案）。
- 每文档独立缩进覆盖（配置栏「跟随设置」一键清除）；内容首行派生标题（>3 字符、32 截断）。
- 文档工作区持久化 `tool_prefs.json_formatter_docs_v1`：载荷自适应防抖（500ms/2s/5s）、
  hydrate 前不写盘、注入内容与已存文档合并、旧数据字段缺省兼容。

### 2.2 文本比较

- 并排 / 行内分段控件；行内按对齐行渲染 `-`/`+`/上下文与双行号，红绿底，统计与相似度联动。
- 同步滚动开关（仅并排显示）；「只看差异」在行内模式折叠未变更行、并排模式收起编辑区
  全高展示差异列表（GPUI 无 Monaco view zone 的等价呈现）。

### 2.3 正则 Regex Lab

- 下沉 `logic::regex_lab`（匹配/替换/解释树/单元测试/调试回放/六语言代码生成），不经 IPC；
  计算放后台 executor，代次守卫防止旧结果覆盖。
- 九枚 flags（`g i m s x U u y R`），`U`/`R` 映射 `swap_greed`/`crlf`；文本 1MB / 匹配 5000
  截断徽标；匹配列表 200 条先渲染可继续加载；编译错误显示 `@N` 并点击聚焦输入。
- 四模式页签：匹配 / 替换 / 单元测试（增删用例、Should match 断言、通过/失败统计）/
  工具（调试器逐步回放 + 六语言代码生成）。

### 2.4 图片元数据 / 证书

- PNG IHDR / pHYs / tEXt / zTXt / iTXt / acTL / bKGD / tRNS + chunk 表（≤200，截断标记）；
  JPEG JFIF + SOF + EXIF IFD0/ExifSubIFD 30 项白名单；WebP VP8/VP8L/VP8X + EXIF + ANMF；
  GIF / BMP 头部；整份报告复制。
- 证书：SAN / KeyUsage / EKU / BasicConstraints 摘要 + 其余扩展类型与 critical；
  自签名判断；ASN.1 递归原文（折叠面板）；整份报告复制（不含 ASN.1/PEM）。

### 2.5 PNG / SQL / XSD

- PNG：OxiPNG 1/2/4/6 等级、有损 64/128/192/255 四档 + Floyd 抖动、批量队列
  （≥2 文件入队、逐项状态、批量压缩/清空/下载、汇总）。
- SQL：`sqlformat` 真解析；12 方言（PostgreSQL / SQL Server 用对应词法器，其余 Generic）；
  upper/lower/preserve、2/4 空格/Tab、minify；输入或选项变化 200ms 防抖实时输出，无显式按钮。
- XSD：`xsd-schema` 真实 XSD 1.0 校验；400ms 防抖、XML/XSD 分侧预检、错误列表 +
  行号 chip（PSVI 实例路径回查）、2MB/侧上限。

### 2.6 壳层与动效

- popout 与主窗共享同一 `ToolView` 实体：主窗让出渲染权并显示「已在独立窗口打开」，
  关闭后自动恢复；真实进程验证「弹窗内输入 → 关闭 → 主窗内容保留」。
- 启动埋点 `QRAFT_GPUI_STARTUP_TRACE_FILE` 补齐 `app-init / first-frame / window-open`
  落文件（release 无控制台）。
- 动效常量集中 `ui/motion.rs`（Argus 规格：遮罩 167ms、面板 83/100ms、Toast 250/167ms /
  2.5s、侧栏 167ms）；`reduce_motion` 直落。

## 3. 验证

| 项 | 结果 |
| --- | --- |
| `cargo test -p qraft-gpui` | 441 passed / 0 failed |
| `cargo test -p qraft-core` | 261 passed / 0 failed |
| `cargo test -p qraft-runtime` | 82 passed / 0 failed |
| 根包 `cargo test` | lib 85 passed / 0 failed（集成测试全绿） |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| workspace `cargo clippy --all-targets -- -D warnings` | 通过 |
| `cargo fmt --check` | 通过 |
| `pnpm test` | 190 文件 / 2217 用例通过 |
| `pnpm lint` | 0 error（159 既有 warning） |
| `pnpm typecheck` | 通过 |
| `pnpm prettier --check "apps/desktop-tauri/src/**/*.{ts,tsx,css}"`（CI 口径） | 通过 |
| `gen-gpui-{theme,i18n,about,catalog} --check` | 一致 |
| `check-gpui-tools.mjs` | 43 registered / 43 expected（3 cut）— OK |
| `check-gpui-ledger.mjs --strict` | 通过 |
| 43 工具截图批次 | `TOTAL 43 FAIL 0` |
| release 冒烟 | 见 §5 |

## 4. 已知差异（登记）

以下为 GPUI Kit 0.11 / 渲染模型限制，均已用等价形态呈现或有明确降级提示：

1. **文本比较内联**：单栏统一 diff 为只读；修改侧编辑需切回并排。Tauri 使用 Monaco
   inline DiffEditor + view zone。
2. **并排「只看差异」**：GPUI 编辑器无 view zone，开启时收起编辑区、全高展示对齐差异列表；
   Tauri 在原编辑器内折叠未变更行。行内模式的折叠不受影响。
3. **正则错误列**：点击错误条聚焦 pattern 输入；GPUI `InputState` 未公开选区 API，
   不能像 Tauri 那样选中出错字符。
4. **SQL 方言**：`sqlformat` 仅 Generic / PostgreSQL / SQL Server 三套词法；其余 9 种方言
   映射 Generic（方言选项真实参与解析，但非逐方言专属词法）。
5. **XSD 1.1**：`xsd-schema` 默认 XSD 1.0；`xs:assert` / type alternatives 报不支持。
   `xs:include/import` 走本地 catalog + 文件系统，无网络。
6. **ASN.1 原文**：OCTET STRING 内嵌 DER 不二次展开（Tauri `toString('asn')` 会展开）。
7. **JSON 关闭确认**：居中模态卡片；Tauri 为锚定 Tab 的 Popover。文案与三动作一致。
8. **popout**：主窗在弹窗存在期间显示占位（同一实体不能双窗口渲染）；关闭即恢复。
9. **面板缩放入场**：GPUI Kit 0.11 无 `paint_transform`，仅 83ms 淡入；96%→100% 缩放
   需升级 0.12（Argus vendored 补丁）。
10. **空闲帧时钟**：可见窗口空闲 CPU 1.6–1.7%，高于 Argus 的约 1%（其 gpui-pre
    按需失效补丁）；无操作响应差异，登记待升级。
11. **CAP 决策不变**：PDF / Office / Markdown 入口砍掉（CAP-02/03/04）；Monaco 多光标 /
    折叠 / Minimap / LSP 砍掉（CAP-01）。

## 5. 性能（release，2026-12-08）

> 环境：Windows 11 x64，release（thin LTO + strip）。脚本：`QRAFT_GPUI_STARTUP_TRACE=1`
> + `QRAFT_GPUI_STARTUP_TRACE_FILE`，`MainWindowHandle` 20ms 轮询。

| 轮次 | 外部可见 | app-init | first-frame | window-open | 稳定 RSS | 空闲 CPU |
| ---- | -------- | -------- | ----------- | ----------- | -------- | -------- |
| 1 | 3169 ms（首跑 Defender 扫新 exe） | 387 ms | 473 ms | 508 ms | 66.5 MB | 1.56% |
| 2 | 499 ms | 374 ms | 462 ms | 482 ms | 66.3 MB | 1.56% |
| 3 | 471 ms | 359 ms | 440 ms | 462 ms | 66.4 MB | 1.56% |

- 内部首帧中位数 **462 ms**（≤ 550ms 目标达成）；RSS 66.3–66.5MB（≤100MB）。
- 空闲 CPU 20s 复测 1.72%：高于 1.0% 目标，原因是 GPUI Kit 0.11 可见窗口的帧时钟
  持续提交空帧；Argus 用 vendored gpui-pre 的按需帧时钟补丁降到约 1%。升级 0.12 /
  vendor 补丁前登记为已知差异（不影响操作响应）。
- 冒烟：最终 04:01 二进制（含全部审计修正）连续两轮 `TOTAL 43 FAIL 0`；
  并行负载下曾出现单次启动竞态（单实例/窗口句柄），串行重跑稳定复现 FAIL 0。
- 对照第六轮：启动 548–903ms、RSS 62–78MB、空闲 CPU 0–4.5%。

## 6. 证据与回退

- 截图：`evidence/r7-*.png`、`evidence/r7-audit/*.png`、`evidence/r7-final-smoke5|6/`（本地留存）。
- 本文件是第七轮范围记录；全仓库最终门禁与第八轮审计修正以 `16-round8-verification.md` 为准。
- 回退：回退单位是提交；Tauri 壳与 `apps/desktop-tauri/src/` 前端零改动；删除 `qraft-gpui` 产物 / `prefs.json` /
  注册表项即可回到 Tauri 版。
