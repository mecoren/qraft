# Qraft Mobile

Qraft 的 Compose Multiplatform 移动端，与桌面端共享工具语义与本地优先原则。
仓库内没有 Flutter 工程，视觉与功能对标基线为桌面端 `tool-catalog.ts` 与 Miuix OS4 原生设计语言。

## 构建

```bash
cd apps/mobile-cmp
./gradlew :composeApp:assembleDebug
# 产物：composeApp/build/outputs/apk/debug/composeApp-debug.apk

./gradlew :composeApp:testDebugUnitTest
./gradlew :composeApp:assembleRelease   # 需本地签名配置，见 docs/RELEASE.md
bash scripts/check.sh                   # CI 等价门禁（JDK 自动解析 + 单测 + Debug + Android Lint + 目录对标 + 对标报告 + 脚本语法）
bash scripts/check-parity.sh            # 与桌面端 tool-catalog 的 48 个 id / 实现入口/能力矩阵一致性
bash scripts/changelog-section.sh 1.11.0 # 提取指定版本更新日志并校验存在
bash scripts/release.sh                 # Android Lint + 单测 + Debug + Release 通用/分 ABI APK/AAB + SHA256 + 清单/说明 + 产物校验
bash scripts/verify-release.sh          # 版本/多 ABI/签名/校验和/体积/权限/网络白名单/清单完整性校验
bash scripts/parity-report.sh           # 生成常态化对标报告 docs/PARITY_REPORT.md
bash scripts/promote-release.sh --version 1.11.0 --stage internal  # 灰度/正式推进与回滚记录
bash scripts/perf-sample.sh             # 已连接设备上的冷启动 / 温启动 / PSS 采样（Markdown）
```

当前版本 **1.11.0**：46 个工具、243 项引擎/状态/二进制单测；采用纯 Miuix 单栈，OS4 顶栏与玻璃胶囊底部菜单、
横向滑动主页签、主题设置页与原生组件，触感与预测返回设置完整接线，英文界面错误与归属地查询语言同步；
1.11.0 完成大数进制/编解码/文本统计/语言识别热路径与后台计算收口、证书 EKU/SKI/AKI 与 ASN.1、公钥 RSA/EC 参数、
GZip/Base64 文件流程、WCAG 对比度与方向感知转场/交互动效；
1.10.0 完成线性空间 Myers 差异、后台防抖语法高亮与渲染缓存、分类识别色/弹簧按压/列表动效，
并新增 BLAKE3、JWT EdDSA、文件哈希/Base64 文件能力与约 190 个 HTML 实体；
PNG 支持自适应调色板 Indexed PNG 与批量 ZIP，IP 解析器支持显式白名单归属地查询，PDF 支持表单填写与批注，
Office 支持 docx 分页与段落编辑导出，Markdown 支持二维公式与六类 Mermaid 图表；能力矩阵 46 ✅ / 0 ◐。
能力矩阵见 `docs/PARITY.md`，对标报告见 `docs/PARITY_REPORT.md`，
发布/灰度/回滚见 `docs/RELEASE.md`，性能采样见 `docs/PERF.md`，实施节点见 `docs/PLAN.md`。

要求：JDK 21（`scripts/gradle-env.sh` 会在 `JAVA_HOME` 指向旧 JDK 时自动回退到 PATH 上的
JDK 17+）、Android SDK（compileSdk 37.2）、Gradle wrapper 9.9.4；AGP 9.5.3。

> AGP 9 的内置 Kotlin 与 KMP application 插件互斥，本工程在 `gradle.properties`
> 显式关闭内置 Kotlin 与新 DSL，由 Kotlin Multiplatform 插件负责编译。

## 技术栈

- Compose Multiplatform 1.13.0 / Kotlin 2.5.0 / AGP 9.5.3 / Gradle 9.9.4
- Miuix UI 0.9.5-rc06（ui / icons-symbol / blur / glass / material / preference，OS4 顶栏、底栏、卡片与偏好项）
- 无其它 UI 框架；源码门禁禁止 Material、SaltUI、原生 `BasicText`/`BasicTextField`、`AndroidView`/`android.widget`，`check.sh`/`release.sh` 纳入 Android Lint
- kotlinx-coroutines 1.11.0 / kotlinx-serialization 1.13.0 / kotlinx-datetime 0.9.1 / Okio 3.19.0
- AndroidX Activity Compose 1.13.1 / Core KTX 1.20.0 / DocumentFile 1.1.0 / ZXing 3.6.0 / desugar_jdk_libs 2.1.5
- BouncyCastle 1.87（bcprov / bcpkix，加密私钥与证书扩展解析）
- PDFBox-Android 2.0.27.0（非 UI 功能库，PDF 表单填写与批注写回；排除其旧版 BouncyCastle）
- 无其它 UI 框架；无遥测；默认零网络访问。仅 IP 解析器在用户显式点击归属地查询时访问白名单域名 `ip-api.com`（`network_security_config` 明文白名单仅该域名），其余工具完全离线

以上依赖在 2026-12-27 通过 Maven Central / Google Maven `maven-metadata.xml` 与 Gradle 官方版本接口复核，UI 与核心依赖保持当前最新稳定版（Miuix 最新发布为 0.9.5-rc06，Compose/Kotlin/AGP 仅有 alpha/beta/RC 预发布更新）。

## 目录

```
composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/
  core/       工具模型、引擎、i18n、持久化、平台接口
  ui/         主题、首页、工具页、通用组件
composeApp/src/androidMain/   Android 入口、文件/图像/PDF/Office 等平台能力
docs/                        计划、发版、对标报告、性能采样
scripts/                     版本、构建、校验脚本
```
