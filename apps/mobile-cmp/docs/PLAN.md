# Qraft Mobile (Compose Multiplatform) 实施计划

> 目标：在 `apps/mobile-cmp` 交付可编译、可打包、可发布的 Qraft 移动端。
> 技术栈固定为 Compose Multiplatform + Miuix + SaltUI，不引入其它 UI 框架。
> 仓库内无 Flutter 工程，视觉基准按任务约定取 Salt Player / SaltUI 的开源设计语言，
> 并与桌面端工具目录、交互语义保持一致。

## 阶段与原子节点

| 节点 | 交付物 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P0-1 工具链 | Gradle 9.6.1 + Kotlin 2.5.0 + Compose MP 1.13.0 + AGP 9.3.1 + Miuix 0.9.5-rc06 + SaltUI 3.1.0 工程 | `:composeApp:assembleDebug` 退出码 0 且产出 APK | 0.5d |
| P0-2 基线 | 版本目录、wrapper、`.gitignore`、构建说明 | `git status` 干净；APK 可安装清单合法 | 0.5d |
| P1-1 设计系统 | Miuix/SaltUI 融合主题、动态取色、深色模式、字体与圆角 token | 首页/工具页在深色与浅色下无硬编码色 | 1d |
| P1-2 应用骨架 | 首页（搜索/分类/收藏/最近）、工具页、设置页、关于页、返回栈 | 真机/模拟器可导航；旋转与返回键正常 | 1d |
| P1-3 持久化 | 收藏、最近使用、主题、语言、编辑器草稿 | 冷启动回读一致；卸载重装清空 | 0.5d |
| P2-1 编解码 | Base64 / GZip / HTML / JWT / Basic Auth / 证书 / 公钥 | 每个工具至少 2 条引擎单测 + UI 冒烟 | 1.5d |
| P2-2 格式化 | JSON / SQL / XML / YAML / TOML / 文本处理 | 格式化、压缩、排序、转义、统计单测 | 1.5d |
| P2-3 转换器 | Cron / IPv4 / IP / 时间戳 / 进制 / JSON↔CSV / JSON 表格 / 颜色 | 边界值单测（闰年、/0、/32、非法输入） | 1d |
| P3-1 生成器 | Hash / HMAC / UUID / ULID / NanoID / 密码 / Lorem / OTP / AES / 二维码 | 每工具可复现输入输出 + 单测 | 1.5d |
| P3-2 测试器 | 正则、XML/XSD 校验 | 捕获组、非法模式、XSD 通过/失败 | 0.5d |
| P4-1 图像 | 图片转换 / PNG 压缩 / 元数据 / 色盲模拟 | 本地选图 → 处理 → 保存，不联网 | 1d |
| P4-2 文档 | 文本编辑器 / 文本比较 / 列表比较 / 去重 / 文件夹分析 / Markdown / PDF / Office / 视频转 GIF | 文件选择、预览、导出闭环 | 2d |
| P5-1 发版 | 版本单一来源、签名配置、APK/AAB、CI、灰度与回滚手册 | `scripts/release.sh` 本地跑通并产出签名产物 | 1d |
| P5-2 质量门禁 | 单测、lint、构建、安装冒烟、体积预算 | 全部退出码 0，报告落盘 | 0.5d |
| P6-1 对标 | 工具矩阵、交互差异、性能基准、遗留项 | 49 个工具逐项有状态与证据 | 0.5d |

## 验收口径

- 构建：`./gradlew :composeApp:assembleDebug :composeApp:assembleRelease` 退出码 0。
- 测试：`./gradlew :composeApp:testDebugUnitTest` 全绿，引擎单测覆盖 49 个工具的关键路径。
- 发布：`scripts/release.sh` 产出签名 APK + AAB，版本号与 `CHANGELOG.md` 同步。
- 性能：冷启动首帧、工具切换、内存占用有可复跑采样记录，并与桌面/Flutter 基线口径对照。
- 隐私：无遥测，网络仅在用户主动触发的 IP 归属查询时发生，且域名白名单与桌面一致。
