# 04 · desktop-nsh N9 计划：Tauri 业务能力全对齐与生产级收口

> 2026-12-18 · 基线 `main` @ `9d1db52`（N8 全面 TSX 化 + nsh 0.10.1 收官）
> 技术栈：**nsh 0.10.1**（crates.io / GitHub 最新 release，`nsh-core` / `nsh-base`(nsh Kit) / `nsh-cli` 同日发布）
> 基准对象：`apps/desktop-tauri`（Tauri）为功能/业务能力唯一基准；视觉保持现有 Linear 设计语言；
> 不引入 WebView 与任何第三方 UI 框架/组件库（仅 `nsh`、`nsh/*`、`qraft-native` 与相对模块）。
> 账本：仓库根 `.goal-loop-ledger.md`「desktop-nsh N9」小节。

## 0. 版本判定（N9.1）

| 项 | 结论 | 依据 |
| --- | --- | --- |
| nsh CLI | `nsh 0.10.1 (b799cb0)` 为最新 | crates.io `nsh-cli` newest=0.10.1；GitHub Releases `v0.10.1`（2026-12-18） |
| nsh Kit | `nsh-base` / `nsh-core` 等 0.10.1（`editor/highlight/math` 特性） | crates.io `nsh-core`/`nsh-base` newest=0.10.1 |
| nightly 预发布 | 不适用于带 Rust nshm 的应用 | `nightly` 构建自 main `f930f60`，`nsh-release.json` version=`0.10.0`；官方安装文档明确「Apps written in Rust build their runner with NSH's crates on crates.io at the CLI's version, the last release's; for those apps, use a release or the source」，nightly 会按 0.10.0 找 crates.io 依赖，与 `ext/qraft-native` 的 `nsh-core 0.10.1` 类型/版本不兼容 |
| 结论 | 保持 0.10.1（当前可用的互联网最新版本），并优先采用 0.10.1 新增的 `nsh/base` 原语（Select / Tabs / Checkbox / Menu / Popover / Tooltip / DataTable / DiffView / ColorPicker 等）提升交互与性能 | 已复核；本文档与 parity 门禁记录 |

## 1. 基线核查（N9.0）

- `git fetch --all --prune`：远端仅 `origin/main`，本地仅 `main`，无其它待合并分支；`git pull --ff-only` 已最新。
- 基线门禁：`nsh check` 0 错；ext `cargo test --locked` 219 passed；`nsh test` 228 passed（9 TSX + Rust）。
- 差距盘点（详见 §4 对齐矩阵）：设置/关于、壳层交互（剪贴板检测 / Send-to / 搜索文本模式 / 侧栏右键 / 标题栏菜单）、
  46 工具的参数与业务能力（自动运行、结构化输出、文件通道、批量、历史、JSONPath/Tree、正则实验室、文本对比视图等）、
  文档工作区（编辑器标签/编码/大文件、Markdown 工具栏、PDF 连续滚动/点击标注等）存在系统缺口。

## 2. 原子节点与验收条件

| 阶段 | 节点 | 交付内容 | 验收条件（Oracle） | 预估 |
| --- | --- | --- | --- | --- |
| N9 基座 | N9.0 | 拉取/核对 main、分支 `nsh/n9-parity`、本计划、账本记账 | 文档入库；分支自 `main` 切出；基线门禁读数记录 | 0.5 h |
| N9 基座 | N9.1 | 最新 nsh / nsh Kit 复核与 adoption 清单（0.10.1 原语 + nightly 判定） | 版本判定表落盘；parity 门禁校验 0.10.1；`nsh --version` 记录 | 0.5 h |
| N9 基座 | N9.2 | 偏好与原生能力基座：`prefs.json`/`config.json` 扩展字段（主题/字体/编辑器/JSON/快捷键/通用/智能检测）；系统字体枚举；`ip_lookup` 网络白名单（ip-api.com/flagcdn.com，仅 Rust）；新增共享纯逻辑（IPv6、文件哈希、base64 变体、JSON 排序/转换、时间戳 extra 等） | ext `cargo test` 覆盖新增字段往返与逻辑用例；网络访问仅白名单文件；`cargo fmt/clippy` 0 | 3 h |
| N9 壳层 | N9.3 | 设置弹窗 5 分区（主题 / 字体 / 通用 / 工具设置 / 快捷键）+ 关于弹窗 4 分区（应用信息 / 更新日志 / 开源许可 / 开源组件）；快捷键捕获与运行时重绑；编辑器展示/命名风格/JSON 缩进偏好 | TSX 用例：设置切分区/改语言/主题/自定义 accent/保存快捷键；About 4 分区可见；`nsh test` 绿 | 4 h |
| N9 壳层 | N9.4 | 壳层交互：剪贴板智能检测条 + 提示预填（handoff）；Send-to 菜单；命令面板分组（检测/动作/工具+分类徽标+计数）；全局搜索（功能模式索引设置/页面 + 文本模式搜索已开编辑器标签，支持大小写/整词/正则与替换）；侧栏右键菜单（popout/收藏/收藏排序）与固定编辑器；欢迎页 4 KPI；标题栏工具菜单与 popout；历史相对时间/虚拟化；扩展快捷键绑定 | 新增 TSX 用例覆盖检测条、面板动作、搜索模式、右键收藏排序；`nsh test` 绿 | 4 h |
| N9 引擎 | N9.5 | 工具引擎升级：`ToolSpec` 支持 Select/数字/密码/条件显示/自动运行；`ToolRunResult.extra` 结构化返回；通用面板行/表/预览渲染、每行复制、错误定位、单工具快捷键、Send-to；Rust spec/handlers 全 46 工具参数与业务能力对齐（password/nanoid count、base64 模式、hash 文件/算法、timestamp 字段、color 名称、cron 描述/前后 N 次/时区、number base 2–36/位宽、ipv6、json sort/convert/repair、文本处理 33 项 + 查找替换/提取/词频等） | ext 单测 + `all_46_tools_pass_smoke_samples`；`nsh check` 0；spec/params 覆盖断言 | 6 h |
| N9 工具 | N9.6 | 重点工具专用视图：JSON 格式化器（树/JSONPath/修复/排序/转换/历史/多文档/缩进）、正则实验室（flags/匹配表/替换/解释/模板/测试）、Base64（多模式/文件通道/预览/自动）、文本处理器（33 变换 + 查找替换/提取/词频/统计）、文本对比（双输入/差异视图/忽略选项/交换/补丁导出/标签）、哈希（文件通道）、时间戳、颜色、IP 解析（IPv6/归属地）、Cron、二维码（扫描/导出 PNG·SVG）、OTP（校验/倒计时）、图像工具（预览/批量/参数）、JSON↔CSV、JSON 表格、进制转换、证书/公钥/JWT 结构化、文件夹分析（scan/search/file + 取消）、重复/列表比对等 | 每个专用视图至少 1 条 TSX 用例；46 工具样例冒烟 46/46 ×2；手动/自动化交互核对 | 10 h |
| N9 工作区 | N9.7 | 编辑器：标签固定/重排/右键/重命名/重开、Ctrl+Tab/Alt+N、编码/EOL/缩进状态与切换、语言选择、大文件只读窗口、保存冲突/外部变更提示、换行/字号持久化；Markdown：完整格式工具栏、复制富文本/HTML 源码、标签固定/右键、front-matter；PDF：连续滚动、滚轮缩放、点击落点标注、JPEG/缩放导出、合并已开标签、脏关闭确认；Office：标签图标/关闭确认与详情 | 工作区 TSX 用例覆盖关键路径；`nsh test` 绿 | 6 h |
| N9 收口 | N9.8 | 布局/动效/性能：主题与字体令牌应用到根元素；`nsh/base` 原语替换手写控件；面板 min-h-0/滚动/空态修复；减少动效与过渡；release 启动/RSS/空闲 CPU 3 轮采样 | `scripts/nsh-perf.ps1 -Rounds 3` BUDGET_OK；截图核对主路径 | 3 h |
| N9 交付 | N9.9 | 对齐门禁更新（`check-nsh-parity.mjs` 新能力项）；README / 02-alignment-report / 03-verification-log / 00-master-plan / 账本；全量 CI 等价验证；release `nsh build` + `nsh package` + 便携包/资产校验；真实窗口走查（本地截图不入库）；按大步骤提交并合并回 `main` | 所有检查退出 0；`nsh test`/Rust 测试 ×2；parity PASS；release 产物/校验/性能读数；提交记录在 `main` | 4 h |

预估总工期约 **41 h**（自动化连续执行为主）。

## 3. 本地等价验证清单

```bash
# ext Rust nshm
cd apps/desktop-nsh/ext/qraft-native
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked

# TSX 应用
cd apps/desktop-nsh
nsh check
QRAFT_NSH_PREFS=<tmp>/prefs.json QRAFT_NSH_CONFIG=<tmp>/config.json QRAFT_NSH_WORKSPACE=<tmp>/ws.json nsh test
nsh build --release
nsh package --target windows --out .nsh/out

# 仓库根
node scripts/check-nsh-parity.mjs
node scripts/verify-release-tag.mjs v0.3.8 --skip-git
node scripts/check-gpui-parity.mjs
node apps/desktop-nsh/scripts/package-windows.mjs --skip-build \
  --package-dir apps/desktop-nsh/.nsh/out/Qraft --out-dir dist/nsh
node scripts/check-nsh-release-assets.mjs --dir dist/nsh
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-perf.ps1 -Rounds 3 -IdleSeconds 3

# 既有三壳门禁（不回归）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cd apps/desktop-tauri && pnpm prettier --check "src/**/*.{ts,tsx,css}" && pnpm lint && pnpm typecheck && pnpm test
```

## 4. 对齐矩阵（Tauri 基准 → nsh 落地，N9 完成后回填）

### 4.1 工具清单

| toolId | Tauri 业务能力要点 | N9 落地目标 | 节点 |
| --- | --- | --- | --- |
| base64_codec | 编/解码；text/url/css/html/hex/ascii/basic_auth/file/image/audio/video/pdf 模式；url_safe/hex_case/strict/data_url；文件通道；二进制预览/另存；错误定位；自动运行 | 全模式后端 + 专用视图（文件/预览/另存/自动/定位） | N9.5/9.6 |
| certificate_decoder | 结构化（Subject/Issuer/Serial/Validity/算法/指纹/扩展/ASN.1）、有效期状态/剩余天数/自签、整段复制、自动解析 | 结构化 `extra` 行 + 有效期状态 + 自动解析 | N9.5/9.6 |
| public_key_decoder | 类型/算法/位数/OID/RSA 指数模数/EC/Ed25519/指纹/结构化报告/自动解析 | 结构化 `extra` 行 + 指纹 + 自动解析 | N9.5/9.6 |
| gzip_codec | 压缩/解压；文件通道；压缩比；Data URL 兼容；自动运行 | 文件通道 + 压缩比 + 自动运行 | N9.5/9.6 |
| html_codec | 编/解码；minimal/non_ascii/all 仅编码显示；自动运行 | 条件配置 + 自动运行 | N9.5 |
| jwt_parser | Header/Payload/Signature 分区、各段复制、iat/nbf/exp 状态与时间、纠错、自动解析 | 专用视图（分段/状态/复制/自动） | N9.6 |
| basic_auth_generator | 生成（用户名/密码分开，密码掩码）/解码（接受 Authorization 前缀/裸 Base64/明文）、自动 | 专用视图（双字段/掩码/宽松解码/自动） | N9.6 |
| regex_tester | flags UI、匹配表/分组/位置、替换、单元测试、调试、代码生成、解释、速查/模板、持久化 | 专用视图（flags/匹配表/替换/解释/模板/持久化；调试/代码生成视后端能力） | N9.6 |
| xml_xsd_tester | 双编辑器 XSD/XML、400ms 自动校验、行号徽标 | 双输入视图 + 自动校验 + 行号 | N9.6 |
| json_formatter | 多文档/历史、树/JSONPath/JMESPath、13 排序、多格式转换、修复、展开、时间戳、嗅探、统计/精度告警、自动格式化 | 专用视图（树/JSONPath/排序/转换/修复/历史/多文档/自动） | N9.5/9.6 |
| json_minifier (TextProcessor) | 33 变换 + 查找替换 + 提取预设 + 词频 + 删含关键字行 + 前缀 + 行号 + 统计/复制 + As input + Paste/Open/Clear | 专用视图（33 变换 + 高级操作 + 统计 + As input） | N9.5/9.6 |
| sql_formatter | 12 方言、大小写、缩进、压缩（压缩隐藏缩进）、自动运行 | 参数对齐 + 条件显示 + 自动运行 | N9.5 |
| xml_formatter | 缩进 2/4/Tab/Minify、属性换行、自动运行 | 参数对齐 + 自动运行 | N9.5 |
| yaml_formatter | 缩进 2/4/Minify、键排序、文档统计、错误行列、自动运行 | 参数对齐 + 统计/错误行 + 自动运行 | N9.5 |
| toml_formatter | 缩进 2/4、对齐等号、重排键、错误定位、元信息、自动运行 | 参数对齐 + 错误定位 + 自动运行 | N9.5 |
| hash_calculator | 文本/文件、5 算法（md5/sha1/sha256/sha512/blake3）、文件进度/取消、算法切换重算、自动/手动 | 文件通道 + 算法对齐 + 重算 + 专用视图 | N9.5/9.6 |
| lorem_ipsum | 粒度/数量/开头、实时生成、重新生成 | 自动运行 + 重新生成 | N9.5 |
| password_generator | 长度/字符集/排除易混淆、数量 1–1000、强度/熵、生成按钮 | 数量/熵 + 专用视图（强度条/批量） | N9.5/9.6 |
| qrcode_tool | 生成/扫描（默认扫描）、文件/拖放/粘贴、PNG+SVG 导出、自动生成、图像预览 | 专用视图（扫描/生成/导出/预览/自动） | N9.5/9.6 |
| uuid_generator | v4/v7、数量 1–1000、大写/连字符、快捷键、前端校验 | 参数对齐 + 快捷键 + 错误兜底 | N9.5 |
| ulid_generator | 数量 1–100（默认 5）、Crockford、快捷键 | 默认值/快捷键对齐 | N9.5 |
| nanoid_generator | 数量 1–500（默认 5）、长度、字母表校验（≥2/≤255/无重复）、拒绝采样 | 数量 + 校验语义 + 自动 | N9.5 |
| hmac_generator | 密钥掩码必填、5 算法、3 编码、自动计算、错误文本 | 掩码/必填/自动 + 算法对齐 | N9.5 |
| otp_generator | TOTP/HOTP、校验码、倒计时、自动刷新、密钥空默认、位数 6–8、计数器 | 专用视图（倒计时/校验/自动/计数） | N9.5/9.6 |
| aes_crypto | 加/解密、口令/原始密钥、掩码、自动计算、原始密钥校验、错误面板、Send-to | 自动 + 掩码 + 校验/错误 + Send-to | N9.5/9.6 |
| color_blindness_simulator | 原图 + 三型同屏（Protan/Deutan/Tritan）、逐图保存、拖放/粘贴、自动 | 专用视图（三型同屏 + 保存） | N9.5/9.6 |
| image_converter | 格式 PNG/JPEG/WebP、质量 10–100、缩放 10–200%、指定宽度、背景合成、批量、实时预览、下载 | 缩放/背景/批量/实时预览 + 专用视图 | N9.5/9.6 |
| png_compressor | 无损 oxipng 级别 / 有损量化（64/128/192/255 + 抖动）、批量、对比预览、压缩率/耗时 | 有损量化 + 级别 + 批量 + 对比视图 | N9.5/9.6 |
| image_metadata | 预览 + 结构化（文件/结构/EXIF/文本块/PNG chunks）、本地化报告复制、自动、拖放 | 结构化 `extra` + 预览 + 复制报告 | N9.5/9.6 |
| video_to_gif | 起止秒、5/10/15/24 fps、320/480/640/854、预览、下载、进度 | 参数对齐 + GIF 预览/下载 + 进度 | N9.5/9.6 |
| text_compare | 双输入/多标签、忽略空白/大小写/换行、交换、补丁导出、内联/折叠/跳变、持久化 | 专用视图（双输入/差异/选项/交换/补丁/标签） | N9.6 |
| list_comparer | 4 模式、大小写默认关、trim 默认开、可选计数、双列表、实时 | 专用视图（双输入/实时/计数开关） | N9.6 |
| duplicate_detector | 行/子串(偏移/长度)、keep first/last/remove all、含唯一、统计表、TSV 导出、去重写回、实时 | 专用视图（模式/策略/表/导出/写回） | N9.6 |
| folder_analyzer | scan/search/file 三模式、正则/忽略大小写、进度/取消、统计卡/表、文件摘要/预览、拖放 | 专用视图（三模式/表/取消/摘要） | N9.5/9.6 |
| text_editor / markdown_editor / pdf_editor / office_editor | 工作区见 §4.2 | 见 N9.7 | N9.7 |
| cron_parser | 5/6 段、预设、人性化描述、字段拆解、前/后 N 次、时区 21 项、复制 | 后端描述/前后 N 次/时区 + 专用视图 | N9.5/9.6 |
| ipv4_subnet_calculator | CIDR/掩码解析、14 行信息、逐项复制、子网拆分预览、自动 | 专用视图（全字段 + 拆分 + 复制） | N9.6 |
| json_csv_converter | 方向/分隔符/表头/推断（默认关）/深度、方向条件显示、下载、实时 | 参数默认 + 条件显示 + 下载 + 实时 | N9.5/9.6 |
| ip_parser | IPv4/IPv6、PTR/整型/十六进制/二进制、域范围归类、归属地查询（网络白名单）、卡片/复制、自动 | IPv6 逻辑 + 归属地白名单 + 专用视图 | N9.2/9.5/9.6 |
| timestamp_converter | 当前时间条、Now、时区 21 项默认本地、秒/毫秒/ISO/本地/偏移/星期/年内天/ISO 周/相对时间、逐项复制、自动、handoff | 后端 extra 字段 + 专用视图 | N9.5/9.6 |
| number_base_converter | 2–36 进制、位宽 0/8/16/32/64、补码/溢出、分组默认开、逐项复制/复制全部、实时 | 专用视图（2–36/位宽/复制） | N9.5/9.6 |
| json_array_table | 表头/深度、可排序表格、复制 TSV/Markdown、CSV/TSV 下载、行数上限、矩阵支持、自动 | 专用视图（表格/排序/导出） | N9.5/9.6 |
| color_converter | 取色器 + 文本、from_format 含 name、色块/明暗阶/多格式行/最近色名、逐项复制、自动 | 专用视图（取色/色阶/多格式行） | N9.5/9.6 |

### 4.2 壳层 / 工作区 / 布局

| 维度 | Tauri 基准能力 | N9 落地目标 | 节点 |
| --- | --- | --- | --- |
| 设置 | 5 分区：主题（system + 5 预设 + 自定义 accent + 色板验证）、字体（系统字体枚举/搜索、UI/Mono、5 字号档、5 字重档、双预览）、通用（maxHistory/confirmOnClear/语言/智能检测）、工具设置（编辑器展示 8 项 + 命名风格启用/顺序、JSON 缩进）、快捷键 27 项捕获/保存/恢复默认 | 完整 5 分区 + 持久化 + 即时生效 + 测试 | N9.2/9.3 |
| 关于 | 4 分区：信息（版本/更新检查/栈/来源）、更新日志（手风琴，双语）、开源许可、开源组件（前端/Rust 分组） | 完整 4 分区（数据来自应用内 changelog/许可清单） | N9.3 |
| 命令面板 | 检测分组（不筛选）+ 工具模糊搜索（中英/关键词 + 分类徽标）+ 动作（popout/首页/设置/历史/清空历史）+ 计数 + 关闭按钮 | 同结构（检测/动作/工具 + 计数/分类） | N9.4 |
| 全局搜索 | 功能模式（工具/工具分区/设置/设置字段/页面 + 跳转高亮）+ 文本模式（打开标签搜索、大小写/整词/正则、替换、防抖、Load more） | 功能模式全索引 + 文本模式（已开标签搜索/替换） | N9.4 |
| 智能检测 | 8 类启发式、PREMIUM 排序、≤3 条、顶部提示条（chip 预填/关闭）、聚焦重检、设置开关、面板检测分组 | 检测逻辑（Rust 或 TS 纯函数）+ 提示条 + handoff + 设置开关 | N9.2/9.4 |
| Send-to | 目标：文本编辑器/JSON 格式化/压缩/Base64/哈希/文本处理/文本对比两侧；剪切板与输出区入口 | 输出区 Send-to 菜单 + handoff 消费 | N9.4 |
| 侧栏 | 右键菜单（popout/收藏/收藏上移下移）、固定文本编辑器、展开/折叠、分类手风琴、底部三项 | 右键菜单 + popout + 收藏排序 + 固定编辑器 | N9.4 |
| 欢迎页 | Hero + 4 KPI 卡片 + 最近 ≤6 + 收藏 + 分类卡网格 + 反馈卡 | Linear 风格 4 KPI + 现有内容 | N9.4 |
| 历史 | 虚拟列表、相对时间、空态、禁用清空 | 200 条虚拟/相对时间 | N9.4 |
| 标题栏 | 品牌 + 工具菜单栏（编辑器 File/View、Markdown File）、居中图标/名称 + popout、窗控 | 标题栏工具菜单（nsh Menu）+ popout 按钮 | N9.4 |
| 更新 | 手动/自动检查、安装模式、下载进度、安装/打开 Releases/稍后、安装中禁止关闭 | 沿用 latest.json 检查；下载/安装按 nsh 更新链路评估后落地或登记边界 | N9.3/9.9 |
| 编辑器工作区 | 多标签（固定/拖拽/溢出/中键/右键/重命名/重开）、目录树、对比、本地历史、冲突对话框、编码/EOL/缩进、语言选择、大文件只读、换行/字号持久化 | 标签增强 + 编码/EOL/缩进/语言 + 大文件只读 + 冲突/外部变更 + 持久化（目录树/本地历史/对比按成本登记边界） | N9.7 |
| Markdown 工作区 | WYSIWYG + 源码、完整格式工具栏、标签固定/右键、复制富文本/HTML 源码、导出 HTML/MD、front-matter、状态栏 | 完整工具栏（标题/粗斜删/代码/引用/列表/任务/表格）、标签固定/右键、复制富文本/HTML 源码、front-matter；WYSIWYG 维持边界 | N9.7 |
| PDF 工作区 | 连续滚动、滚轮缩放、点击落点标注、侧栏表单/标注编辑、提取、合并全部、JPEG/缩放导出、脏关闭确认 | 连续滚动（按页懒渲染）+ 滚轮缩放 + 点击落点 + JPEG/PNG 导出 + 合并全部 + 脏关闭确认 | N9.7 |
| Office 工作区 | 多标签（类型图标）、Word 段落编辑、Excel 网格/导出、PPT 幻灯片预览、旧格式引导 | 标签图标/关闭确认 + 现有能力收口；版式还原维持边界 | N9.7 |
| 动效/性能 | 83/167/250ms、减少动效、hover/press、启动/RSS/CPU 预算 | 过渡/减少动效一致 + perf 3 轮达标 | N9.8 |

## 5. 能力边界登记规则

无法在 nsh 壳内与 Tauri 100% 等价的能力（如 Tips/WYSIWYG、Monaco LSP/Minimap、PDF 版式、Office 版式还原、
NSIS 签名、非 Windows 后端等）必须登记在 `02-alignment-report.md`「已登记边界」，注明原因与替代路径；
不得静默缺失或假 UI 冒充。每个 N9 节点完成时同步回填本矩阵「落地结果」。

## 6. 提交与合并策略

- 每完成一个独立节点（或同一主题的原子批次）：
  1) 跑对应门禁（ext fmt/clippy/test、`nsh check`、相关 `nsh test`、parity）；
  2) 单行 Conventional Commits 中文提交（`feat(nsh): …` / `test(nsh): …` / `docs(nsh): …`）；
  3) 在 `main` 上 `--no-ff` 合并该批次分支（保持 `main` 可运行）。
- 最终 N9.9 全量验证后再次合并、回填文档，工作区保持干净。

## 7. N9 执行结果（2026-12-19）

| 节点 | 结果 | 验证读数 |
| --- | --- | --- |
| N9.0/N9.1 | 完成：main 分支与远端核对、计划/账本落盘；复核 crates.io `nsh-cli`/`nsh-core`/`nsh-base` 最新 `0.10.1`、GitHub Releases `v0.10.1`；nightly 不适用于 Rust nshm 应用 | `nsh 0.10.1 (b799cb0)`；`git fetch --all --prune` 无其它分支；基线 228 TSX+Rust 测试 |
| N9.2/N9.3 | 完成：偏好扩展（设置 5 分区/关于 4 分区/快捷键 27 项/编辑器展示/命名风格/JSON 缩进/智能检测）、字体枚举、IP 归属地白名单、扩展纯逻辑与 46 工具 spec/参数对齐、设置/关于 UI | ext `cargo test` 260 passed；`nsh check` 0；`nsh test` 271 passed（当阶段）；parity 10/10 |
| N9.4 | 完成：剪贴板智能检测条、Send-to、命令面板分组、全局搜索功能/文本模式与替换、侧栏右键收藏排序、历史相对时间/清空确认、快捷键扩展 | `nsh test` 274 passed（当阶段）；parity 10/10 |
| N9.5 | 完成：`ToolSpec` Select/Password/multiline/条件可见/自动运行；`extra`/`alerts` 透传；46 工具参数与 handler 能力补齐（含新 `files.read_text_encoded`/`write_text_encoded`/`stat` 与 PDF 导出格式） | ext 260 passed（含 `all_46_tools_pass_smoke_samples`）；`nsh check` 0 |
| N9.6 | 完成：25 个专用 TSX 视图（编解码/格式化/生成器/图像/文本/转换器）全部接入 `tool-view.tsx`，其余 17 个通栏共享配置/分栏/extra/预览/Send-to | TSX 23 用例；`nsh test` 283 passed；parity 新增第 11 项（25 视图 + 工作区/桥接标记） |
| N9.7 | 完成：编辑器（编码/EOL/缩进/语言格式 Popover、大文件只读、外部修改/冲突三选、标签固定/右键/重命名/移动/重开、Alt+1..9、换行与字号持久化）；Markdown（格式工具栏、front matter 标签、复制富文本、标签固定/右键/重命名/移动、hydration 竞态防覆盖）；PDF（按页懒渲染连续滚动、滚轮缩放、点击落点、PNG/JPEG 导出、合并已开标签、脏关闭确认）；Office（标签类型图标、详情条、脏关闭确认） | `nsh test` 283 passed（含编辑器/Markdown/PDF/Office/编解码/数据/媒体 7 条新用例）；ext fmt/clippy/test 0/0/260 |
| N9.8 | 完成：主题/字体 token 落到根主题（UI/Mono/字号缩放）、减少动效联动、空态居中与 `min-h-0` 修复、编辑器状态栏改 Popover 按需挂载（避免受控输入重渲染竞态）、专用视图全部补 Send-to | `nsh check` 0；`nsh test` 283 passed ×2；根 workspace cargo fmt/clippy/test 全绿；Tauri 薄壳 fmt/clippy 全绿；桌面前端 prettier/lint/typecheck/test 全绿；release 性能采样见 03 §9.2 |
| N9.9 | 完成：parity 11/11、文档/README/账本回填、release 打包与便携资产校验、tag 门禁、工作区提交并按批次合并 `main` | 详见 `03-verification-log.md` §9 与 `.goal-loop-ledger.md` N9.9 行 |

### 7.1 已登记边界（N9 最终）

- 编辑器：无 LSP/Monaco/Minimap；>2 MB 文本整文件载入后只读（未流式分页）；编码切换作用于保存写回编码。
- Markdown：TextView 原生受限 Markdown 预览（非 WYSIWYG 富文本编辑）。
- PDF：连续页按可见范围懒渲染（上限 100 MB），侧栏无缩略图；表单写回不重建外观流、批注为增量内容流。
- Office：不还原版式（docx 段落写回、xlsx 单元格编辑导出、pptx 大纲），旧格式仅引导提示。
- 文件夹分析阻塞执行无取消；历史页同步读取最近 200 条（未虚拟列表）；图片批量逐张执行/保存（无批量另存目录）。
- 更新仅检查提示并打开 Releases 页，不自动下载/验签/安装；仅 Windows x64、安装器未签名。
