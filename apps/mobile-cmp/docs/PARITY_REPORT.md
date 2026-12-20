# Qraft Mobile 对标报告

> 自动生成，请勿手改；运行 `bash scripts/parity-report.sh` 更新，`--check` 校验与当前状态一致。
> 当前版本：1.8.0 (9)

## 目录与能力矩阵

| 项目 | 值 |
| --- | --- |
| 移动端目录 id | 48 |
| 桌面端目录 id（tool-catalog.ts） | 48 |
| 目录一致性 | ✅ 一致 |
| 能力矩阵版本头 | > 版本：1.8.0 · 46 个工具（与 `apps/desktop-tauri/src/lib/tool-catalog.ts` 同 id / 同分类 / 同双语名称） |
| 能力矩阵工具行 | 46 |
| ✅ 完整 | 46 |
| ◐ 可用（有明确差异） | 0 |

### 保留差异工具

（无）

## 质量门禁

| 项目 | 值 |
| --- | --- |
| 单元测试方法数 (@Test) | 201 |
| 当前版本更新日志条目 | ✅ 已包含 [1.8.0] |
| 发布产物 | 由 `scripts/release.sh` 生成于 `release/v<version>/`（git 忽略，不入库），`verify-release.sh` 校验 |

## UI 依赖约束（仅 Miuix）

| 依赖声明 | 模块 | 版本引用 |
| --- | --- | --- |
| miuix-ui | top.yukonga.miuix.kmp:miuix-ui | miuix |
| miuix-icons-symbol | top.yukonga.miuix.kmp:miuix-icons-symbol | miuix |
| miuix-blur | top.yukonga.miuix.kmp:miuix-blur | miuix |
| miuix-glass | top.yukonga.miuix.kmp:miuix-glass | miuix |
| miuix-material | top.yukonga.miuix.kmp:miuix-material | miuix |
| miuix-preference | top.yukonga.miuix.kmp:miuix-preference | miuix |

- 允许的 UI 库仅 Miuix（top.yukonga.miuix.kmp）。
- Material/第三方 UI 依赖声明扫描：✅ 未发现
- Material/SaltUI/原生 BasicTextField 源码扫描：❌ 发现：
composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/core/Changelog.kt:17:            LText("移除 SaltUI，接入 Miuix blur/glass/material/preference：OS4 玻璃顶底栏、浮动胶囊底栏与横向分页主页签", "Removed SaltUI and adopted Miuix blur/glass/material/preference: OS4 glass bars, floating capsule navigation and paged home tabs"),
composeApp/src/commonMain/kotlin/cn/wait/qraft/mobile/core/Changelog.kt:19:            LText("首页搜索、CodeArea 与高亮编辑器全部改用 Miuix TextField；门禁扫描禁止 Material/SaltUI/BasicTextField", "Home search, CodeArea and syntax editor now use Miuix TextField; gate forbids Material/SaltUI/BasicTextField"),
- UI 库声明数：6
