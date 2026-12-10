# desktop-rune 验收记录

> 2026-12-11 · 对应 `00-implementation-plan.md`。
> 验收口径：布局以 Qraft GPUI/Tauri 版为准，工艺/性能以 Argus 为质量基准。

## 1. 交付物

- `apps/desktop-rune`：rune + rune-kit 桌面壳（Windows 优先）。
- 43 个工具全部注册、可进入、可执行；文件类工具走文件通道，图片/二维码结果可预览与另存。
- 壳层：标题栏、侧栏（224/56、分类展开、收藏、底部导航）、欢迎页、历史页、扩展页。
- 浮层：设置 5 分区、关于 4 分区、命令面板、全局搜索、Toast、剪贴板建议条。
- 数据：`%APPDATA%\cn.wait.qraft.rune\prefs.json` + `history.jsonl`，与 Tauri/GPUI 隔离。
- 文档：`README.md`、本验收记录、实施计划。

## 2. 质量门禁（本地实测）

```text
cargo fmt --check                    通过
cargo clippy --all-targets -D warnings 通过
cargo test                           174 passed / 0 failed
node scripts/gen-icons.mjs           114 icons
```

测试覆盖：

- `tools::tests`：每个工具至少一条真实输入 → 输出断言（含证书/公钥 PEM、文件哈希、文件 Base64、图片转码/压缩/色盲模拟、文件夹分析、XSD、HMAC 已知向量、AES 往返、OTP 6 位码）。
- `app_tests::every_tool_opens_and_renders`：43/43 工具 headless 渲染无 panic。
- `app_tests::overlays_render`：设置/关于/命令面板/全局搜索均渲染。
- `theme/prefs/catalog/fields`：7 套调色板、默认值、43/43 目录一致性、双语字段。

## 3. 视觉与交互验收（headless 截图）

| 场景 | 证据（本地） | 结论 |
| --- | --- | --- |
| 欢迎页（zh） | `rune-welcome3.png` | 43 卡、4 KPI、最近使用、分类网格、224px 侧栏 |
| 欢迎页（en） | `rune-en.png` | 全英文覆盖，无中文残留 |
| Base64 工具 | `rune-base64.png`、`base64-run.png` | 配置栏 + 双栏编辑器 + 执行链路 |
| 二维码 | `qr-run.png` | 输入 URL → PNG 预览 + 保存按钮 |
| 图片元数据 | `image-meta.png` | 文件选择 → 执行 → 元数据输出 |
| 设置（主题） | `rune-settings.png` | 7 套主题卡、选中态、遮罩、模态 |
| 设置（工具） | `rune-settings-tools3.png` | 收藏 + 全部工具 + 最近使用（滚动裁剪正确） |
| 关于 | `rune-about.png` | 信息页 4 页签、版本/引擎/数据目录 |
| 命令面板 | `rune-palette.png` | 输入框、结果、键帽说明、初始无选中 |
| 全局搜索 | `rune-search.png` | 功能/文本模式、命中列表 |
| 历史 | `rune-history.png` | 真实 `history.jsonl` 回读、清空确认 |
| 侧栏展开 | `sidebar-expand.png` | 分类展开、工具缩进、选中态 |

截图按仓库规则留在本地（`prd/rune-migration/evidence/` 的 `*.png` 已忽略）。

## 4. 性能（release 最终读数）

| 指标 | 目标 | 实测 |
| --- | --- | --- |
| 首帧 | ≤ 550 ms | **32–45 ms**（headless 三轮；GPU 初始化 370–397 ms） |
| RSS | ≤ 128 MB（Argus 同机） | **127.8 MB**（同机 Argus 128.3 MB，99.6%） |
| 空闲 CPU | ≤ 1% | **0%**（10 s 采样；同机 Argus 3.59%） |
| 43 工具 headless 冒烟 | FAIL 0 ×2 | `app_tests::every_tool_opens_and_renders` 43/43；全量 174 tests |

## 5. 差异登记（与 GPUI 版）

已实现但形态不同：

- 文本编辑器为单文件编辑 + 打开/保存；未做多标签工作区、Monaco 级高亮/多光标/大文件只读视图。
- 命令面板/搜索为平铺结果，无分组标题、无命中内联高亮、无键盘自动滚动。
- 设置/关于浮层固定居中，未做拖动与四角缩放；窗口尺寸/位置未持久化。
- 更新检查未接入（本地优先，不主动出网）。
- 视频转 GIF 依赖 Windows Media Foundation；未在本次环境内用真实视频回归。
- 图片结果以 PNG 预览 + 另存；不做文件关联预览。
- 窗口为不透明底色，未启用 Windows 11 Mica/材质（GPUI 版启用）。
- QR 使用联合 PNG 输出，不做 SVG 导出。

上述差异均有明确错误/空态或书面边界，不保留假按钮与占位符。

## 6. 复现命令

```bash
cd apps/desktop-rune
bash scripts/check.sh
cargo run --release
# 无头
cargo run -- --snap out.png --scene welcome
```
