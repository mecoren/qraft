# Qraft Mobile 对标报告

> 自动生成，请勿手改；运行 `bash scripts/parity-report.sh` 更新，`--check` 校验与当前状态一致。
> 当前版本：1.5.0 (6)

## 目录与能力矩阵

| 项目 | 值 |
| --- | --- |
| 移动端目录 id | 48 |
| 桌面端目录 id（tool-catalog.ts） | 48 |
| 目录一致性 | ✅ 一致 |
| 能力矩阵版本头 | > 版本：1.5.0 · 46 个工具（与 `apps/desktop-tauri/src/lib/tool-catalog.ts` 同 id / 同分类 / 同双语名称） |
| 能力矩阵工具行 | 46 |
| ✅ 完整 | 35 |
| ◐ 可用（有明确差异） | 11 |

### 保留差异工具

- json_formatter
- yaml_formatter
- toml_formatter
- png_compressor
- image_metadata
- text_compare
- markdown_editor
- folder_analyzer
- pdf_editor
- office_editor
- ip_parser

## 质量门禁

| 项目 | 值 |
| --- | --- |
| 单元测试方法数 (@Test) | 123 |
| 当前版本更新日志条目 | ✅ 已包含 [1.5.0] |
| 发布目录（release/v1.5.0） | Qraft-1.5.0-arm64-v8a.apk Qraft-1.5.0-armeabi-v7a.apk Qraft-1.5.0-universal.apk Qraft-1.5.0-x86.apk Qraft-1.5.0-x86_64.apk Qraft-1.5.0.aab RELEASE_NOTES.md SHA256SUMS release-manifest.json |

## UI 依赖约束（仅 Miuix + SaltUI）

| 依赖声明 | 模块 | 版本引用 |
| --- | --- | --- |
| miuix-ui | top.yukonga.miuix.kmp:miuix-ui | miuix |
| miuix-icons-symbol | top.yukonga.miuix.kmp:miuix-icons-symbol | miuix |
| salt-ui | io.github.moriafly:salt-ui | saltui |

- 允许的 UI 库仅 Miuix（top.yukonga.miuix.kmp）与 SaltUI（io.github.moriafly）。
- Material/第三方 UI 引用扫描：✅ 未发现
- UI 库声明数：3
