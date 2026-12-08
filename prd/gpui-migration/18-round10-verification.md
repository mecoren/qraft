# 第十轮「Argus 级完全交付」验收（2026-12-08）

> 计划：`17-round10-parity-rebaseline.md`（P1 清单）+ 第十轮实施计划。
> 口径：视觉 / 布局 / 页面以 Qraft Tauri 为准；组件工艺、动效与运行时性能以
> 本地 Argus 为工程基准。PDF / Office / Markdown 与 Monaco 高级编辑能力维持
> CAP-01..04，不在本轮范围。

## 1. 提交

| 提交 | 内容 |
| ---- | ---- |
| `630782f` | vendor gpui-pre 0.3.15 补丁与 sqlformat 方言表 |
| `7c87d99` | 第九轮补齐与 UI 审计修正 |
| `6bea21c` | 第八/九轮验收与性能记录 |
| `6eb5f46` | 第十轮 parity 重基线与差距登记 |
| `9146bda` | 壳层区域缓存与帧隔离 |
| `f4bafb9` | P1 parity 收口与壳层细节 |
| `d3d5735` | 第十轮验收与性能证据、便携打包重试 |
| `2b43460` | 根表面主题、content zoom、滚动隔离与 a11y 基线 |

## 2. P1 收口（18/18）

| # | 工具 | 结果 |
| - | ---- | ---- |
| 1 | certificate_decoder | 输入 300ms 防抖解析；空输入清报告 |
| 2 | gzip_codec | 输入即时重算；空输入清空；删除文件通道提示 |
| 3 | html_codec | 输入 / 方向 / 转义级别订阅；空输入空态 |
| 4 | basic_auth_generator | 双输入 + 方向实时；空输入不报错 |
| 5 | aes_crypto | ready 门禁 + 订阅；空输入不产生结果 |
| 6 | toml_formatter | 四触发 400ms 防抖；错误保留上次结果 |
| 7 | hash_calculator | 文件模式切算法重跑；计算回左栏并空文本禁用；SHA-256 标签 / meta |
| 8 | qrcode_tool | 读取模式左右分栏；默认读取；专用 EC/scale；无码禁用导出；PNG 1024 |
| 9 | nanoid_generator | 三输入订阅；非法字母表错误 + 禁用；生成回左栏 |
| 10 | hmac_generator | 四输入订阅；空消息 / 密钥不产出；secret 前置 |
| 11 | text_compare | 满高双栏 + 可折叠差异列表；26px 工具条；paste/clear |
| 12 | duplicate_detector | 恢复 Select；删除额外开关；统计回标题栏；行 hover |
| 13 | ipv4_subnet_calculator | CIDR 实时；动态 split；千分位；截断说明 |
| 14 | json_csv_converter | 输入实时转换；状态栏编辑框；错误留在输出 |
| 15 | timestamp_converter | 默认 local；当前时间横幅；21 时区；结果顺序 |
| 16 | json_array_table | 列排序；Markdown/CSV/TSV 导出；铺满宽度；状态栏 |
| 17 | command palette | 剪贴板检测组；清空历史；43 工具总数 footer |
| 18 | global search | 768px；footer i18n；正则非法态 |

## 3. P2 / P3 处理

本轮顺手关闭的 P2：设置 / 关于 header 48px、nav 208/176、内容 p-24、圆角 12、
菜单行 36px/14px；历史页 raw toolId + 独立时间 + mono 摘要；侧栏行高 32、顶栏 52；
浮层 scrim 80%；所有 `split_half` 缝两侧 `border_r/border_l`；方向/模式 TabBar
统一 `.segmented()`；JSON 表格导出与排序。

仍登记（P2）：欢迎页 Logo / KPI 阴影、标题栏 Logo、侧栏搜索图标、命令面板空态高度、
image_converter WebP 质量、png_compressor 并排对比布局、color_converter 梯度与逐值复制、
video_to_gif 动画预览、OTP 验证码输入位置等。明细见 `17-round10-parity-rebaseline.md` §3。

P3 完成度：区域缓存 / 浮层帧隔离、表格排序导出、配置缝边框、主题尺寸与 segmented 控件
已落地；本轮追加根表面插件（rem 16 / CJK 字体回退 / `tnum` / 1.4 行高 / 全局字重）、
字号档位 `set_content_zoom`、JSON 表格与大文件列表的滚动 glide 隔离，以及侧栏 /
工具卡 / 设置与关于菜单 / 命令面板 / 搜索结果 / 历史行的 `role` + `aria_*` 基线。
仍登记后续：Argus `CellValues`/`ShapePool` 全表缓存、菜单键盘焦点模型、与菜单互斥的
Tooltip、完整 UIAutomation 文本上报；本轮不宣称与 Argus 完全等同。

## 4. 门禁

| 项 | 结果 |
| --- | --- |
| `cargo fmt --all -- --check` | 通过 |
| `cargo clippy -p qraft-gpui --all-targets -- -D warnings` | 通过 |
| workspace `cargo clippy --all-targets -- -D warnings` | 通过（仅既有 manifest 未用依赖提示） |
| `cargo test -p qraft-gpui` | 449 passed / 0 failed |
| `cargo test`（根包 + core + runtime） | 85 / 261 / 82 全绿 |
| `pnpm lint` / `pnpm typecheck` / `prettier --check` | 0 error / 0 error / 通过 |
| `pnpm test`（全量） | 190 文件 / 2217 用例通过 |
| `gen-gpui-i18n --check` | 2209 keys 一致 |
| `check-gpui-tools` / `check-gpui-ledger --strict` | 43/43；1267 行通过 |
| 43 工具 release 冒烟 | `TOTAL 43 FAIL 0` ×2（`scripts/gpui-smoke.ps1`） |

## 5. 性能（release，2026-12-08）

环境：Windows 11 x64，1536×1094 逻辑视口（scale 1.75），release（thin LTO + strip）。
脚本：`scripts/gpui-perf.ps1`（`QRAFT_GPUI_STARTUP_TRACE` + MainWindowHandle 轮询）。

| 轮次 | 外部可见 | first-frame | window-open | RSS | 空闲 CPU |
| ---- | -------- | ----------- | ----------- | --- | -------- |
| 1 | 2807 ms* | 415 ms | 456 ms | 76.6 MB | 0.00% |
| 2 | 329 ms | 359 ms | 391 ms | 76.7 MB | 0.00% |
| 3 | 310 ms | 339 ms | 369 ms | 76.7 MB | 0.00% |

- *首轮外部可见含 Defender 扫描新 exe，不计入中位数。
- 首帧中位数 **359 ms**（目标 ≤550 ms）✓；RSS **76.7 MB**（≤100 MB）✓；
  空闲 CPU **0.00%**（≤1.0%）✓。
- P3 根表面插件（CJK 回退 / tnum / 1.4 行高 / 全局字重）与区域缓存使首帧较第九轮
  260 ms 增加约 99 ms；在 rem 已是 16px、字号为 standard 时跳过重复的
  `set_rem_size` / `set_content_zoom` 后，已从 587 ms 回落到 359 ms。仍低于预算。
- 首次替换二进制后的 Defender 扫描轮次（外部 2840 ms）不计入中位数。
- 同机 Argus 对照：本机已有 Argus 实例占用单实例，`--test --identifier` 实例需
  Argus `window-probe` 驱动（隐藏窗口无 `MainWindowHandle`），本轮 `gpui-perf.ps1`
  未取得可比的 Argus 读数；因此以绝对门槛 + 第九轮基线验收，Argus 相对对照登记为
  后续测量项。

## 6. 交付物

- 便携包：`dist/gpui-portable-v0.3.8.zip`（19.3 MB；exe + README + VERSION；
  `scripts/package-gpui-portable.mjs` 在 Defender 占用 exe 时自动重试）。
- 差距表：`17-round10-parity-rebaseline.md`；本验收文档；`evidence/performance-gpui.md`
  追加第十轮读数。
- 证据截图保留本地 `evidence/r10-*.png`（按仓库规则不入库）。

## 7. 差异口径（最终）

- CAP-01..04 不变：Monaco 多光标 / 折叠 / Minimap / LSP、PDF / Office / Markdown 入口
  仍不在 GPUI 壳；文本比较内联 diff 只读；SQL 排版由本地 `sqlformat` 完成；
  XSD include/import 仍走本地 catalog；ASN.1 仅展开合法构造 DER。
- P2 登记项与 P3 后续项见 §3；本轮不宣称与 Argus 的表格缓存/a11y/字体插件事务完全等同。
