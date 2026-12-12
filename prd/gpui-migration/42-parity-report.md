# 双壳对齐度报告（2026-12-13）

> 生成方式：`node scripts/check-gpui-parity.mjs`（CI `gpui-windows` job 同步执行）
> 基线：`main` @ `21c97b1` + 第二十二轮改动
> 环境：Windows 11 x64 · Rust 1.100 · Node 24 · pnpm 9

## 1. 自动校验结果

| # | 校验项 | 结果 |
| - | ------ | ---- |
| 1 | 版本单一来源（package.json / tauri.conf.json / 4 个 Cargo.toml） | ✓ 0.3.8，6 处一致 |
| 2 | 工具注册表（Tauri 目录 ↔ GPUI `tool_views!`） | ✓ 46 registered / 46 expected，0 cut |
| 3 | 生成物 theme / i18n / catalog | ✓ 与源一致（7 palettes / 2312 keys / 48 entries） |
| 4 | 能力台账 `01-ui-parity-inventory.md` | ✓ 46/46 覆盖，1267 行 ID 唯一 |
| 5 | CI 三平台 GPUI job | ✓ Windows / Linux / macOS 均跑 fmt + clippy + test |
| 6 | 便携版文档口径 | ✓ PORTABLE-README 写 46 个工具 |

结论：**6/6 通过**。

## 2. 本轮功能对齐（Tauri → GPUI）

| 能力 | Tauri 现状 | GPUI 本轮结果 |
| ---- | ---------- | ------------- |
| 收藏 / 最近使用 / 主题 / 字体偏好 | `localStorage` | Tauri 启动导出 `config.json.tool_prefs.shell_ui`；GPUI 首次无 `prefs.json` 时导入，之后以 `prefs.json` 为准 |
| 工具内代码编辑器字号 | 设置页 `editor.display.fontSize` 实时生效 | `config::editor` 统一读取全局字号，22 处工具编辑框全部接入（含 PDF 阅读器） |
| 缩进参考线 | 设置开关实时生效 | `EditorState::set_indent_guides` 运行时切换，设置项由「暂未生效」转为可用 |
| 关闭窗口保留编辑 | 卸载前冲刷 | `close_flush_hook` 在关闭前同步落盘编辑器工作区 |
| Markdown 文件菜单 | 新建 / 打开 / 保存 / 另存为 / 导出 HTML / 关闭 | 标题栏「文件」菜单同构；未保存关闭给出提示；HTML 导出纯 Rust（转义 + 内联样式） |
| 全局搜索命中设置字段 | 打开分区并滚动到字段 | 按生成索引估算偏移滚动 + 1.2s 卡片高亮 + 标题栏字段徽标 |
| 设置数值校验 | 非法值内联报错 | 最大历史数 / JSON 缩进非法值显示内联错误，不再静默丢弃 |
| 命令面板特殊页 | 键盘确认打开设置/扩展 | 修复为 `open_entry`，不再误建 Empty 工具视图 |
| 更新包类型 | NSIS 自动安装 | 识别 NSIS / MSI / dmg / deb / AppImage；仅 Windows + NSIS 自动安装，其余回退下载页 |

## 3. 运行验收

| 项 | 结果 |
| -- | ---- |
| `cargo build --release` | 通过（42m51s，宿主满载），`qraft-gpui.exe` 72MB |
| 46 工具真实进程冒烟 ×2 | `TOTAL 46 FAIL 0` ×2 |
| 首帧 / RSS / 空闲 CPU | 359–394 ms / 77.3–78.5 MB / 后两轮 0.31%、0%（首轮 7.03% 为构建后首次运行扫描） |
| `cargo test`（GPUI） | 543 passed / 0 failed |
| `pnpm test`（Tauri 前端全量） | 190/190 文件、2217/2217 用例通过（157.65s） |
| 便携包 | `dist/gpui-portable-v0.3.8.zip` 24.8MB |

## 4. 未覆盖 / 已知边界

- macOS / Linux 仅由 CI 真编验证，本机无真机运行证据。
- GPUI 侧偏好修改不回写 Tauri `localStorage`（单向导出，已写入 PORTABLE-README）。
- GPUI 独立安装包 / 签名 / 公证仍未进入 release workflow；当前更新安装复用 Tauri 的 `latest.json` 与 NSIS 验签链路。
- PDF 页面渲染、Office 版式、Markdown WYSIWYG、编辑器 LSP 等按 CAP 决策保留为不做 / 降级。
