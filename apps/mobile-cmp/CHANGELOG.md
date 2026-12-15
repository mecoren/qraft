# Changelog — Qraft Mobile

遵循 Keep a Changelog，版本号与 `version.properties` 同步。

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
