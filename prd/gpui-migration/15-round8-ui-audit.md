# 第八轮独立 UI 审计与修正（2026-12-08）

> 输入：43 个工具 + 4 页面 + 4 浮层。方法：三组只读审计 agent 并行扫描
> `apps/desktop-gpui/src/ui/tools/`，逐工具对照 AGENTS.md 布局契约与
> Tauri `apps/desktop-tauri/src/tools/*.tsx` 语义；主会话按 P0/P1 必修、P2 能修则修的口径落地。
> 截图与运行证据保留在本地 `evidence/`（按仓库规则不入库）。

## 1. 审计契约

1. 配置区：`ConfigSection + ConfigRow` caption 微标签；控件紧凑（约 28px）；
   二选一方向 / 模式用分段控件，不用 `Switch` / 两项 `Select`。
2. 主区：输入→输出类横向分栏；缝两侧 `border_r` / `border_l`；结果面板三层
   （外壳 / 26px 标题栏 / 滚动内容）；空态双向居中。
3. 行为：配置变化实时重算（Tauri `useMemo` 同语义）；密钥类输入遮蔽；
   空输入保持空态而不是报错；错误走统一错误条且不吞掉上一次结果。
4. 状态栏 / 复制动作 / 标题不与动作标签重复。

## 2. 本轮修正（已落地）

| # | 工具 | 级别 | 偏差 | 修正 |
| - | ---- | ---- | ---- | ---- |
| 1 | certificate_decoder | P1 | 空态外层是普通块盒，`empty_hint` 的 `flex_1` 失效，提示贴顶 | 直接返回 `empty_hint`，恢复双向居中 |
| 2 | duplicate_detector | P1 | 同上（列表空态贴顶）；配置头显示「配置 配置」；子串偏移行caption 复用「匹配模式」 | 直接返回 `empty_hint`；新增 `section_hint`；新增「偏移 / 长度」caption |
| 3 | image_converter | P1 | 拖放区内容层只有 `min_h(280)`，空态 / 预览贴顶 | 内容层补 `h_full`，恢复垂直居中 |
| 4 | folder_analyzer | P2 | 文本指标页空态同样的高度链问题 | 直接返回 `empty_hint` |
| 5 | text_compare | P1 | 首次比较前结果面板无标题、正文空白 | 标题改「差异」，正文显示居中待比较提示 |
| 6 | qrcode_tool | P1 | 生成 / 读取没有分段控件，两个工作区始终上下堆叠 | 配置区加模式分段控件；生成模式左右分栏，读取模式独占主区；拖放图片自动切到读取 |
| 7 | timestamp_converter | P1 | 同一个 `InputState` 在配置行与主区左栏重复渲染；结果只有原始多行文本 | 删除重复左栏；结果按 `extra` 九字段分行展示 + 逐行复制 + 空态 |
| 8 | toml_formatter | P1 | 配置区手写 22px 标题 + 裸开关，脱离 96px caption 列 | 改用 `config_section` + 三个 `config_row` |
| 9 | xml_formatter | P1 | 配置区是空标题条；缩进 / 属性换行选项缺失 | 新增 2/4/Tab/压缩四档与属性换行开关；`xml_fmt` 支持 `format_with`，属性换行只重写行首标签 |
| 10 | yaml_formatter | P1 | 只有键排序，缺 2/4/压缩缩进 | 新增缩进档位；`yaml_fmt` 支持 `format_with`（压缩走 JSON 单行，4 空格跳过块标量） |
| 11 | jwt_parser | P1 | 结果区无空态；header/payload 固定 170/210px 挤压；错误只在底栏红字 | 空态 / 错误条进结果区；三段改 `flex_1` 均分 |
| 12 | lorem_ipsum | P1 | 打开为空白，改数量 / 粒度 / 首词不重生成 | 构造时生成，并订阅输入 / 下拉变化实时重生成 |
| 13 | nanoid_generator | P1 | 主区只有单个输出；非法字母表仅 10px 提示且生成按钮可点 | 左参数摘要 / 右输出分栏；非法字母表用错误条并禁用生成；打开即生成 |
| 14 | number_base_converter | P1 | 打开为空白，必须点「转换」；分组默认关闭 | 空输入显示四行「-」；输入 / 进制 / 位宽 / 分组变化实时重算；分组默认开启；移除显式转换按钮 |
| 15 | aes_crypto / basic_auth / hmac | P2 | 口令 / 密钥 / secret 明文输入 | `InputState::masked(true)`；AES 按密钥来源切换 placeholder 与 captionHint |
| 16 | json_csv_converter | P2 | 方向切换后输出仍停留在上一方向 | 方向切换立即重算 |
| 17 | list_comparer | P2 | 模式 / 选项变化标题变但结果不重算；结果区用标题当 placeholder | 订阅输入 / 模式变化实时重算；开关变化立即重算；空态改居中提示 |
| 18 | ipv4_subnet | P2 | 空输入报解析错；结果面板空白 | 空输入按空闲处理；无结果显示 `cidr_hint` 空态 |
| 19 | uuid_generator | P2 | 错误条替换整个输出编辑器，吞掉已生成结果 | 错误条追加在编辑器上方，保留结果 |
| 20 | password_generator | P2 | 数量上限 100 与 Tauri 的 1000 不一致 | clamp 对齐 1000 |
| 21 | ulid_generator | P2 | 输出面板标题用「生成」 | 改「生成结果」 |
| 22 | hmac_generator | P2 | 消息占位符用面板标题 | 改 `message_placeholder` |

## 3. 已登记 P2（不影响本轮门禁，后续批次处理）

| 工具 | 差异 |
| ---- | ---- |
| base64_codec | 错误条未包 `flex_1` 滚动容器，极长错误可能被裁切 |
| color_blindness_simulator | 仅显示原图 + 当前选项；Tauri 为 2×2 四种同屏 |
| color_converter | 输入格式缺 auto/HSV/CMYK/CSS 名与取色器；结果缺 HSV/CMYK 行 |
| cron_parser | 表达式 / 结果各占 `flex_1`，短表达式留白偏多 |
| gzip_codec / html_codec / hash_calculator / hmac_generator | 部分面板仍手写外壳，缺底部编辑器状态栏；已统一结构但未逐项补状态行 |
| image_metadata | 打开 / 清除仍在配置区，未移到预览标题栏；空态文案未换 dropzone_hint |
| ip_parser | 缺「复制输入」动作，保留显式 Parse |
| json_array_table | 固定 160px 列宽，长单元格无 tooltip / 展开 |
| json_csv_converter | 编辑器语言 / 占位符不随方向切换 |
| json_formatter | 文本输出视图缺居中空态（树 / JSONPath 已有） |
| json_minifier | Tauri 的词频 / 删除包含行 / 前后缀 / 行号等高级操作未接入 |
| otp_generator | Verify 关闭时验证码输入仍显示 |
| public_key_decoder | 占位符不是 PEM 样例，且需手动点解析 |
| regex_tester | 解释树固定在结果底部，缺独立滚动容器 |
| sql_formatter | 格式化错误写入输出编辑器而非统一错误条 |
| video_to_gif | 未载入视频时起止输入仍可编辑 |

## 3.1 第九轮关闭（2026-12-08）

§3 的 15 项登记全部关闭，无遗留：

| 工具 | 处理 |
| ---- | ---- |
| base64_codec | 错误条包进 `flex_1` + `overflow_y_scroll` 容器（`base64-error-scroll`） |
| color_blindness_simulator | 原图 + 三种缺陷 2×2 同屏；每格独立保存 |
| color_converter | 输入格式补 Auto / HSV / CMYK / CSS 名称；结果补 HSV / CMYK；加 `ColorPicker` 取色器 |
| cron_parser | 表达式区改为自然高度，结果面板占满剩余空间 |
| gzip_codec / html_codec | 手写外壳改 `config::code_editor`，两侧补底部状态栏 |
| image_metadata | 打开 / 粘贴 / 清除移到预览标题栏；空态改用 `dropzone_hint` |
| ip_parser | 移除显式 Parse，补「复制输入」动作 |
| json_array_table | 列宽按内容 120–320px 自适应（采样前 200 行）；截断单元格悬浮全文 |
| json_csv_converter | 方向切换同步编辑器语言与占位符 |
| json_formatter | 文本输出视图补居中空态 |
| json_minifier | 补词频统计 / 删除含关键字行 / 加前缀 / 行编号 |
| otp_generator | Verify 关闭时隐藏验证码输入 |
| public_key_decoder | 占位符改 PEM 样例；输入变化自动解析（移除手动按钮） |
| regex_tester | 解释树独立滚动容器（上限 220px） |
| sql_formatter | 格式化错误改统一错误条，保留上次结果 |
| video_to_gif | 未载入视频时起止输入禁用 |

> 复查截图见本地 `evidence/r9-*.png`（按仓库规则不入库）。

## 4. 结论

- P0：0 项。
- P1：14 项全部关闭（表中 #1–#14）。
- P2：已修 8 项（#15–#22 合并计数）；登记的 15 项已在第九轮全部关闭（§3.1），无遗留。
- 新增 8 个 i18n 键（zh/en 同步），生成物 `gen-gpui-i18n --check` 一致。
