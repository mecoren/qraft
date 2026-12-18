# Changelog — Qraft Mobile

遵循 Keep a Changelog，版本号与 `version.properties` 同步。

## [1.2.0] - 2026-12-19

在 1.1.0 基础上收口工具能力、修复格式解析边界，并把发版流程升级为带说明与清单的可追溯门禁。

### Added

- 二维码工具新增 SVG 矢量导出（4 模块静区、`shape-rendering="crispEdges"` 与 PNG 双导出）。
- 视频转 GIF 支持片段起点与时长裁剪（自动按视频总时长收敛），帧位图提取后即时回收降低峰值内存；
  全局调色板由 3-3-2 升级为 252 色 6×7×6 均匀调色板。
- 文件夹分析器新增可选「搜索文件内容」：逐行忽略大小写匹配、`路径:行号:摘要` 展示、最多 100 条命中。
- 新增 `PngOptimizer`：逐行尝试 5 种 PNG 滤波器取启发式最优，Deflate level 9 压缩，不透明图输出 RGB、
  透明图输出 RGBA；PNG 压缩器改为后台协程执行并回收量化位图。
- 图片元数据解析扩展相机/镜头/曝光标签与 GPS IFD（十进制度经纬度、海拔、UTC 时间）。
- 公钥解析支持 PKCS#1 RSA 公私钥；加密 PKCS#8 PEM 给出明确解密提示。
- 「关于」页新增应用内更新日志（1.2.0 / 1.1.0 / 1.0.0 双语），与 `CHANGELOG.md` 同源维护。
- 发版自动化：`scripts/changelog-section.sh` 与 CHANGELOG 门禁、`RELEASE_NOTES.md` 与
  `release-manifest.json` 生成、`verify-release.sh` 清单/哈希/字节数校验、CI GitHub Release 发布、
  `scripts/perf-sample.sh` 冷启动/PSS 采样；`check.sh` 增加全部脚本 `bash -n` 静态检查。

### Fixed

- `XmlFormatter.minify` 改为按标签扫描：只删除标签间纯空白节点，保留单行文本内容中的空白、注释与 CDATA；
  格式化器展开的含换行缩进文本仍会裁剪。
- SQL 格式化器：tokenizer 识别 `<>`/`!=`/`<=`/`>=` 等双字符运算符，函数参数内逗号不再换行，
  `GROUP BY`/`ORDER BY`、多表 JOIN 与比较运算符空白规范化。
- YAML 格式化器保留块标量（`|`/`>`）内容并按父级缩进平移，压缩时保留块标量内 `#` 行；
  TOML 格式化器支持多行三引号字符串、引号内 `=`/`#`、表头/数组表规范化与行尾注释保留。
- Markdown 解析新增 GFM 表格、任务列表 `- [ ]`/`- [x]`、删除线、图片，并限制链接仅允许安全协议与相对地址，
  阻断 `javascript:`/`data:` 注入；预览与 HTML 导出同步渲染。
- 密码强度改为按当前勾选字符集与「排除易混淆」实时计算（同时修正原符号集 24→25 的计数偏差）。
- `rememberOpenFile` 读取失败不再静默吞错，错误回传至各工具页展示。
- 图标按钮、工具行、筛选/选项 chip、底栏补充 `Role`、`selected`、`contentDescription` 可访问性语义。

### Changed

- 版本升至 1.2.0，versionCode 3；单测 45 → 58 项，补充格式器/Markdown、GIF/SVG、PNG 编码往返、
  文件夹内容检索、EXIF/GPS、PKCS#1、密码字符集与更新日志版本同步用例。
- `docs/PLAN.md`、`docs/PARITY.md`、`docs/RELEASE.md`、`docs/PERF.md` 与 README 同步到 1.2.0。

### Known limitations

- 仓库内无 Flutter 工程，无法进行 1:1 像素对照或同机 Flutter 性能 A/B；基线为桌面端目录与 Miuix/SaltUI 规范。
- 仅配置并验证 Android 目标（minSdk 24 / targetSdk 37）；iOS/桌面目标未在当前 Windows 环境构建。
- 仍保留 14 项 ◐ 边界：PDF 表单填写/批注、Office 分页渲染与版式、Markdown Mermaid/KaTeX/大纲、
  SQL/YAML/TOML 完整 AST、PNG 与 pngquant/OxiPNG 等价度、证书/密钥高级格式、文件夹单文件解析、
  文本编辑器语法高亮、IPv4/IPv6 归属地（按本地优先约束不联网）等，详见 `docs/PARITY.md`。

## [1.1.0] - 2026-12-19

在 1.0.0 基础上完成 UI 库融合、发布完整性门禁、功能补齐与测试加固。

### Added

- SaltUI `SaltTheme` + `Card` 接入 Linear 色板，QraftCard 使用 SaltUI 卡片表面；开关改用
  Miuix 原生 `Switch`，获得弹性滑块、拖拽与触感反馈。
- PDF 阅读器新增 `PdfInspector`：解析 PDF 版本、加密标记、页数、AcroForm 与只读表单字段
  （含 PDF 字面量/十六进制/UTF-16BE 字段名与值），并在界面以只读表单字段弹层展示。
- `scripts/gradle-env.sh`：JDK 17+ 自动解析，兼容 `JAVA_HOME` 指向旧 JDK 的开发机。
- `scripts/verify-release.sh`：校验版本号对齐、SHA256SUMS、APK package/versionCode/versionName、
  不可调试、无额外权限、v2 签名与 APK/AAB 体积预算；`release.sh` 自动调用。
- `scripts/check-parity.sh`：常态化校验移动端 48 个目录 id 与桌面端 `tool-catalog.ts` 一致，
  且每个 id 都有实现入口；接入 `check.sh` 与 CI。
- CI release job 新增 tag 与 `version.properties` 一致性校验。
- 单元测试由 25 项扩充到 45 项：目录契约、收藏/最近使用持久化清洗、设置往返、PDF 解析、
  Base64/GZip/AES/JWT/OTP/IPv4/IPv6/JSON/CSV/Markdown/格式化器边界。

### Fixed

- 首页分类筛选下收藏区未按分类过滤，导致跨分类收藏混入。
- HTML 编解码器图标 glyph 误写为实体字符串 `&lt;`。
- Markdown 预览有序列表错误显示为圆点。
- 文件夹分析器修改文件名搜索词后不重新分析；现在随输入防抖刷新。
- `Base64Codec.decode` 接受非法长度（如单字符）返回空字节；现在拒绝长度 mod 4 == 1 的输入。
- `XmlFormatter.minify` 对格式化后的 XML 残留缩进空白；现在清理标签邻接空白。
- IP 解析器、关于页与 README 中"可选联网查询归属地"的失实描述；移动端不申请网络权限。

### Changed

- 版本升至 1.1.0，versionCode 2。
- 暗色主题副标题由"暖黑画布"改为准确的"中性暗色画布"。
- `Release` 流程补全版本/签名/校验和/体积/权限校验，并同步 `docs/RELEASE.md`、`docs/PARITY.md`、
  `docs/PERF.md` 与 `docs/PLAN.md`。
- 文件夹分析器描述明确为文件名搜索（不含内容 grep）。

### Known limitations

- 部分重型工具仍为首版能力：PDF 无表单填写/批注，Office 无分页渲染与版式保真，Markdown 无
  Mermaid/KaTeX，SQL/YAML/TOML 为启发式格式化，IP 解析不含归属地。
- 详见 `docs/PARITY.md`。

## [1.0.0] - 2026-12-15

首个移动端正式版本。

### Added

- Compose Multiplatform + Miuix + SaltUI 的移动端壳层：首页、搜索、分类筛选、收藏、最近使用、设置与关于。
- 46 个工具，与桌面端目录同 id、同分类、同中英文名称：
  - 编解码：Base64、GZip、HTML、JWT、Basic Auth、证书、公钥、AES。
  - 格式化：JSON、SQL、XML、YAML、TOML。
  - 转换：Cron、IPv4 子网、IP 解析、JSON↔CSV、时间戳、进制、JSON 表格、颜色。
  - 文本：文本处理、比较、列表比对、重复行、Markdown、文件夹分析。
  - 生成：哈希、HMAC、Lorem、密码、UUID、ULID、NanoID、OTP、二维码。
  - 测试：正则、XML/XSD。
  - 编辑器：多标签文本编辑器、PDF 阅读器、Office 查看/编辑。
  - 图像与媒体：图片转换、PNG 压缩、图片元数据、色盲模拟、视频转 GIF。
- 本地优先：无遥测、无账号；文件通过 SAF 读写，不上传。
- 深色/浅色/跟随系统主题，中文/English 双语界面，收藏与最近使用持久化。
- 引擎单测 25 项（RFC 6238、RFC 4180、SHA/MD5/HMAC 向量、子网边界、Cron、序列化等）。

### Known limitations

- 部分重型工具为首版能力：PDF 无表单/批注，Office 无分页渲染，Markdown 无 Mermaid/KaTeX，IP 归属地未联网。
- 详见 `docs/PARITY.md`。
