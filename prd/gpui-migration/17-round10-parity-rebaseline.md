# 第十轮 Parity 重基线（2026-12-08）

> 口径：布局 / 页面 / 功能以 Qraft Tauri+React 为准；组件工艺、动效与性能范式以
> Argus 为工程基准。范围：43 个 GPUI 工具 + 4 页面（欢迎 / 扩展 / 历史 / 设置·关于）
> + 4 浮层（命令面板 / 全局搜索 / 剪贴板检测条 / Toast）。
> 方法：三组只读审计并行，逐工具对照 Tauri TSX 与 AGENTS 布局契约；本文件是
> P4 收口清单，P1 全部关闭、P2 修复或登记后才进入最终门禁。

## 1. 结论

- **P0：0 项**（无崩溃 / 死锁 / 主路径不可用）。
- **P1：18 项**，全部列入 P4 必修。
- **P2：登记为可见但低风险偏差**，能修则修，不能修在验收文档说明原因。
- 共享布局项（所有工具）：分栏缝缺 `border_r` / `border_l`（`ui/tools/config.rs:373-392`）；
  配置行普遍未挂 Tauri 的行图标与 `captionHint`；复制动作无 Toast 反馈。

## 2. P1（P4 必修）

| # | 工具 / 区域 | 偏差 | GPUI 证据 | Tauri 基准 | 修复 |
| - | ----------- | ---- | --------- | ---------- | ---- |
| 1 | certificate_decoder | 仅在按钮 / handoff 时解析；输入变化或清空后报告不更新 | `ui/tools/certificate_decoder.rs:107-219` | `apps/desktop-tauri/src/tools/CertificateDecoder.tsx:103-142` | 订阅输入 300ms 防抖解析；空输入清空报告 |
| 2 | gzip_codec | 输入变化不重算，清空后保留旧输出；文件通道已砍但 headerHint 仍在宣传 | `ui/tools/gzip_codec.rs:60-152` | `apps/desktop-tauri/src/tools/GzipCodec.tsx:52-98` | 订阅输入即时重算；空输入清空；删除文件通道提示 |
| 3 | html_codec | 仅按钮触发；方向 / 转义级别切换后输出陈旧；空输入保留旧输出 | `ui/tools/html_codec.rs:59-149` | `apps/desktop-tauri/src/tools/HtmlCodec.tsx:36-131` | 订阅输入 + 方向 + 级别；空输入清空；去掉重复转换动作 |
| 4 | basic_auth_generator | 用户名 / 密码 / 编码输入不实时；方向切换保留上方向输出；空编码输入仍报错 | `ui/tools/basic_auth.rs:47-136` | `apps/desktop-tauri/src/tools/BasicAuthGenerator.tsx:28-192` | 订阅输入与方向；空输入空态；解码结果拆两行只读 |
| 5 | aes_crypto | 无 ready 门禁 / 订阅；空明文可加出非空信封；空密文报错；方向切换 placeholder 不变 | `ui/tools/aes_crypto.rs:50-231` | `apps/desktop-tauri/src/tools/AesCrypto.tsx:34-222` | ready 门禁 + 订阅；空输入清空不报错；placeholder 随方向 |
| 6 | toml_formatter | 输入 / 缩进 / 对齐 / 重排不自动格式化；错误条替换输出并吞掉上次结果 | `ui/tools/toml_formatter.rs:94-283` | `apps/desktop-tauri/src/tools/TomlFormatter.tsx:127-280` | 四项订阅 400ms 防抖；错误条叠在结果上方保留旧结果 |
| 7 | hash_calculator | 文件模式切算法不重算且无计算按钮；空文本可点计算；算法标签小写、缺 hint 与 meta | `ui/tools/hash_calculator.rs:65-353` | `apps/desktop-tauri/src/tools/HashCalculator.tsx:75-543` | 算法 Select 订阅后重跑文件哈希；compute 回左栏并空文本禁用；标签 / hint / meta 对齐 |
| 8 | qrcode_tool | 读取模式上下堆叠而非左右分栏；默认生成而非读取；纠错级别复用 HTML 文案；无码时可导出 | `ui/tools/qrcode_tool.rs:242-699` | `apps/desktop-tauri/src/tools/QrcodeTool.tsx:56-409` | 读取模式左右分栏；默认 scan；专用 EC/scale i18n；无码禁用导出；PNG 1024 |
| 9 | nanoid_generator | 字母表 / 长度 / 数量无订阅，非法状态与参数摘要不更新；非法生成静默 return；生成按钮在右栏 | `ui/tools/nanoid_generator.rs:22-214` | `apps/desktop-tauri/src/tools/NanoidGenerator.tsx:27-142` | 订阅三输入并 notify；非法时显式 error；生成移回左栏；参数改三行 dl |
| 10 | hmac_generator | 仅按钮计算；消息 / 密钥 / 算法 / 编码变化不重算；空输入仍产出 HMAC | `ui/tools/hmac_generator.rs:26-152` | `apps/desktop-tauri/src/tools/HmacGenerator.tsx:43-143` | 四项订阅即时重算；`!ready` 清空；secret 行前置 + privacy_hint |
| 11 | text_compare | 主区被 28px 标签栏 + 28px 工具条 + 固定 42% 编辑器 + 底部独立 diff 面板切碎；Tauri 为满高 diff 视图 | `ui/tools/text_compare.rs:1220-2157` | `apps/desktop-tauri/src/tools/TextCompare.tsx:562`；`apps/desktop-tauri/src/components/text-diff/TextDiffView.tsx:933-964` | 去掉固定 42%；diff 行留在编辑器内；列表可折叠；工具条 26px；补 paste/clear |
| 12 | duplicate_detector | 匹配 / 去重模式从 Select 改成 TabBar；新增 3 个开关且复用其他工具 i18n key；统计移到底栏 | `ui/tools/duplicate_detector.rs:540-879` | `apps/desktop-tauri/src/tools/DuplicateDetector.tsx:338-594` | 恢复 Select；删除未登记开关或补独立 key；统计回 26px 标题栏；行 hover |
| 13 | ipv4_subnet_calculator | CIDR 输入不订阅，必须点 Parse；split 选项恒显 8..32，未按 /32 隐藏 / 排除 base；缺千分位与“N of M” | `ui/tools/ipv4_subnet.rs:34-205` | `apps/desktop-tauri/src/tools/Ipv4SubnetCalculator.tsx:25-220` | 订阅 CIDR 即时重算；动态 split + 不可用提示；千分位；截断说明 |
| 14 | json_csv_converter | 输入 / 输出均无订阅，仅按钮转换；裸 Editor 无状态栏 / 清空；错误条替换整个输出；输入 JSON 高亮 | `ui/tools/json_csv_converter.rs:32-306` | `apps/desktop-tauri/src/tools/JsonCsvConverter.tsx:80-235` | 订阅输入即时转换；`editor_pane` + 状态栏；错误叠在输出内；输入纯文本 |
| 15 | timestamp_converter | 默认 UTC 而非 local；缺当前时间横幅（秒 / 毫秒 + 复制）；时区 6 个 vs 21；结果行顺序不同 | `ui/tools/timestamp_converter.rs:24-235` | `apps/desktop-tauri/src/tools/TimestampConverter.tsx:56-396` | 默认 local；补 NowBanner；补齐时区；行顺序对齐 |
| 16 | json_array_table | 无列排序（升 / 降 / 取消 + aria-sort）；仅 Copy TSV，缺 Markdown / CSV / TSV 导出；列宽按字符估计不铺满；状态栏无截断说明 | `ui/tools/json_array_table.rs:178-373` | `apps/desktop-tauri/src/tools/JsonArrayTable.tsx:79-286` | 排序状态 + 表头按钮 / 箭头；四种导出；`w-full` 布局；状态栏说明与右对齐 |
| 17 | command palette | 缺剪贴板检测分组（Tauri 第一组）与“清空历史”动作；footer 计数用过滤结果而非目录总数 | `ui/overlays.rs:220-380` | `apps/desktop-tauri/src/components/CommandPalette.tsx:81-184` | 加检测分组、清空历史、总数 footer |
| 18 | global search | footer 中文硬编码（英文界面仍中文）；宽度 760 vs 768；替换为独立行而非输入尾部开关；无正则非法态 | `ui/search_dialog.rs:22-312` | `apps/desktop-tauri/src/components/SearchDialog.tsx:386-490` | 文案进 i18n；768；尾部替换开关；非法正则态 |

### 2.1 P1 收口结果（2026-12-08）

18 项全部关闭，改动集中在 `apps/desktop-gpui/src/ui/tools/*` 与
`ui/{shell,overlays,search_dialog,settings,about,sidebar,history}.rs`：

- 实时重算：certificate / gzip / html / basic_auth / aes / toml / hash / nanoid /
  hmac / ipv4 / json_csv / timestamp / json_array_table 均改为输入或配置变化即重算，
  空输入回到空态、错误保留上次结果。
- 布局：text_compare 恢复满高双栏 + 可折叠差异列表；qrcode 读取模式左右分栏且默认读取；
  duplicate_detector 恢复 Select 控件与 26px 统计栏；json_array_table 增加列排序、
  Markdown/CSV/TSV 导出与铺满宽度。
- 壳层：命令面板补剪贴板检测组、清空历史与总数 footer；全局搜索 768px、footer 文案
  进 i18n、正则非法态；设置/关于 header 48px、nav 208/176、内容 p-24、圆角 12；
  历史页 raw toolId + 独立时间 + mono 摘要；侧栏行高 32 / 顶栏 52；浮层 scrim 80%。
- 共享：`split_half` 缝两侧补 `border_r/border_l`；方向/模式 TabBar 统一 `.segmented()`。

验证：`cargo fmt`、`clippy -D warnings`、`cargo test -p qraft-gpui` 449 全绿；
`gen-gpui-i18n --check`、`check-gpui-tools` 43/43、`check-gpui-ledger --strict` 通过。

## 3. P2 登记（P4 能修则修）

### 3.1 壳层与页面

| 区域 | 偏差 | 处理 |
| ---- | ---- | ---- |
| 标题栏 | 品牌 / 工具图标用通用 `code-xml` 而非 Qraft Logo；popout 无 aria-label | 换 Logo 资产 + aria-label |
| 侧栏 | 搜索框缺前置 Search 图标、高度 32 / 行高 30 与 Tauri 有差 | 补图标与高度 |
| 欢迎页 | Logo 被通用图标替代；KPI 卡阴影 / hero 底部留白 / 分区标题样式有差 | 对齐 Tauri |
| 历史页 | 显示工具名而非 raw toolId；时间未独立 muted span；摘要非 mono；header padding 6 vs 8 | 对齐 Tauri |
| 设置 | header 34-40 vs 48；左栏 176 vs 208；内容 p-16 vs p-24；行高 / 字号；圆角 10 vs 12 | 对齐 Tauri |
| 关于 | header 34-40 vs 48；nav 200 vs 176；内容 p-20 无 max-w-3xl；Logo 64 vs 80 | 对齐 Tauri |
| 浮层 | scrim `hsla(0,0,0,.35)` vs `black/80`；面板圆角 10 vs 12 | 统一 |
| 剪贴板条 | 未限制 3 个 chip；dismiss 无 aria-label | 截断 + aria |
| 命令面板 | 空态高度固定 180 | 对齐内容高度 |

### 3.2 工具

| 工具 | 偏差 | 处理 |
| ---- | ---- | ---- |
| base64_codec | 文件解码二进制预览砍掉；Data URL 默认关；状态缺输入→输出 / ms；文件信息缺 MIME | 默认开 + meta |
| public_key_decoder | 复制 PEM 而非解析报告；空态缺 KeyRound；缝边框 | 复制 reportToText + 图标 |
| jwt_parser | 状态 / 时间行移到底栏；裸 Editor；多一个解析按钮；signature_hint 缺失 | 移回结果区 + 状态栏 |
| regex_tester | 3 栏 40/36/24 被砍成 50/50；解释树只在 Match 底部；无缝边框 | 登记 CAP 或补第三栏 |
| xml_xsd_tester | verdict 160px 上限；裸 Editor；placeholder 语义错 | 去上限 + 状态栏 |
| json_formatter | 缺打开文件；文档 tab 32px 胶囊 vs 28px 下划线；缝边框 | 补动作 + tab 样式 |
| json_minifier | 转换按钮组 / 高级区默认展开被砍；缺 paste/open/clear；统计在自定义 footer | 登记 + 补输入动作 |
| sql_formatter | minify 时缩进行仍显示；重复“压缩”标签；缺 hints / 状态栏 | 条件隐藏 + 文案 |
| xml/yaml_formatter | 错误替换输出；缺图标 / 统计 / 错误定位 chip；多余格式化按钮 | 保留结果 + 统计 |
| lorem_ipsum | 三条 hint 缺失；数量非 number / 不钳制；图标 play vs RefreshCw | 补 hint + 数字输入 |
| password_generator | 长度 / 数量非 number；输入无订阅，强度条不实时 | 订阅 + 右对齐数字 |
| uuid/ulid_generator | 缺 hint / 图标；复制恒显；ULID 标题 / 占位差异 | 条件复制 + 文案 |
| otp_generator | 验证码输入在配置区而非右栏；位数 Select vs number；TabBar 未 segmented | 移回右栏 + 订阅 |
| color_blindness_simulator | 根重复边框；空态只有一行而非 2×2；无拖拽高亮；多余粘贴按钮 | 去边框 + 2×2 空态 |
| image_converter | WebP 质量滑杆无效；JPEG 背景色可编辑；预览 300px 上限；批量扩展名在下载时取当前格式 | 禁用 / 固化为 55% / run 时固化 |
| png_compressor | TabBar 未 segmented；单图非并排对比；文件动作在配置区；切模式清结果 | 分段 + 工具栏 + 保留结果 |
| image_metadata | 分栏 50/50 vs 45/55；标签列 96 vs 160；空态图标 / 拖拽高亮 | 对齐 |
| video_to_gif | 结果只显示首帧；无抽帧进度；裸数字；接受非视频；end 固定 3；错误替换结果 | 补进度 / 单位 / 格式门禁 |
| color_converter | 缺明暗梯度与逐值复制；无输出编辑器；格式 8 项含 OKLCH；色样 160 vs 64 | 对齐 Tauri |
| list_comparer | headerHint 重复 caption；多余 Compare 按钮；结果空态替换编辑器；三栏等分 | 删除 + 34/33/33 |
| folder_analyzer | 预扫描 Lines/Words 开关；模式 TabBar 在配置行；只读提示塞进 headerHint | 移除开关 / 页级 tabs / 独立提示 |
| text_editor | 侧栏与编辑器间缺 2px gap；状态栏 24 vs 22；语言图标缺失 | 对齐 |
| cron_parser | 默认表达式 / 数量不同；upcoming/previous 并排 vs 上下卡片；时区少 3 个；描述手写 | 对齐默认 / 布局 / 时区 |
| number_base_converter | 26px 标题行 vs h2；错误替换四行结果；溢出提示位置 | 保留结果 + 内联错误 |

## 4. 台账与验收

- 台账 `01-ui-parity-inventory.md`：1267 行，当前 `已实现=621 / 降级=385 / 砍掉=261`；
  本轮以本差距表为准，P1 关闭后同步更新对应行状态。
- `check-gpui-ledger --strict` 必须保持通过；新增/修改的 i18n key 需 zh/en 同步并
  重新生成 `i18n/generated/*`。
- P4 完成后以 `18-round10-verification.md` 记录：P1 全关、P2 明确处理、43 工具
  冒烟 ×2、全量门禁、性能读数。
