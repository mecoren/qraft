# Qraft Mobile

Qraft 的 Compose Multiplatform 移动端，与桌面端共享工具语义与本地优先原则。

## 构建

```bash
cd apps/mobile-cmp
./gradlew :composeApp:assembleDebug
# 产物：composeApp/build/outputs/apk/debug/composeApp-debug.apk

./gradlew :composeApp:testDebugUnitTest
./gradlew :composeApp:assembleRelease   # 需本地签名配置，见 docs/RELEASE.md
bash scripts/check.sh                   # CI 等价门禁
bash scripts/release.sh                 # 签名 APK + AAB + SHA256SUMS
```

当前版本 **1.0.0**：46 个工具、21 项引擎单测；能力矩阵见 `docs/PARITY.md`，
发布/灰度/回滚见 `docs/RELEASE.md`，性能采样见 `docs/PERF.md`。

要求：JDK 21、Android SDK（compileSdk 37.2）、Gradle wrapper 9.6.1。

> AGP 9 的内置 Kotlin 与 KMP application 插件互斥，本工程在 `gradle.properties`
> 显式关闭内置 Kotlin 与新 DSL，由 Kotlin Multiplatform 插件负责编译。

## 技术栈

- Compose Multiplatform 1.13.0 / Kotlin 2.5.0
- Miuix UI 0.9.5-rc06（控件与动效基准）
- SaltUI 3.1.0（主题、玻璃材质、列表美学）
- 无其它 UI 框架；无遥测；不申请网络权限，除非用户主动查询 IP 归属。

## 目录

```
composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/
  core/       工具模型、引擎、i18n、持久化、平台接口
  tools/      各工具的业务实现（纯 Kotlin，可单测）
  ui/         主题、首页、工具页、通用组件
composeApp/src/androidMain/   Android 入口、文件/图像/PDF 等平台能力
docs/                        计划、发版、对标报告
scripts/                     版本、构建、校验脚本
```
