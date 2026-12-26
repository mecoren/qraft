# 第 70 轮验收记录：补齐第 69 轮遗留缺口（2026-12-26）

> 上一轮：[88-round69-verification.md](88-round69-verification.md)
> 基线：`main` @ `c31b006f`；每步独立分支提交并 `--no-ff` 合并回 `main`，未推送远端

## 1. 本轮解决的第 69 轮遗留项

| 遗留项 | 本轮处理 | 状态 |
| --- | --- | --- |
| 预烘焙字形 minimap | `qraft-editor::minimap` 新增 `MinimapImage`、`CharRenderer`、`LineStyle`、`render_line`：3×5 点阵字形图集（1/2 倍缩放、RGBA 混合、越界裁剪、Tab 展开、语法颜色 run、`blockRenderChar`）；GPUI minimap 用 `MinimapImage` 生成每行字形横向 run 并缓存到采样行，替换原先单条向量色块，保留色条 fallback | 已完成（点阵轮廓为自建 3×5 字体，不是 rscode 预烘焙大表，视觉轮廓会有差异） |
| `ViewStates` LRU 迁移 | `WorkspaceFile` 新增可选 `viewStates`（`ViewStates::to_memento()`）；保存时按资源 key（文件路径 / `untitled:标题`）写入最近 100 份状态；恢复时优先读 memento，再回退旧 `tabs[].viewState`；旧 `viewState` 仍同时写出，兼容旧文件 | 已完成（模型层 LRU + 工作区读写接线） |
| `edit_stack` 跨标签统一撤销 | 新增 `SharedEditStack`（`qraft-editor-gpui::edit_stack`），工作区所有 Tab 编辑器共享；每次 `Change` 事件比较 `last_undo_content` 推入 `(编辑器, 旧文本, 新文本)`；`Ctrl+Z/Y` 优先从共享栈弹出并回写目标编辑器（可跨 Tab），栈空时回退模型本地撤销；新编辑清空重做栈；上限 200 条 | 已完成文本编辑跨标签撤销；文件操作撤销未纳入；回写时光标重置到文首（未保存选区快照） |
| 富装饰 `before` 不推动布局 | 整行 `before` 按 `ContentBox` 宽度计算 `before_shift`，`render_row` 的文本/选区/光标/括号/装饰/幽灵文本/IME 等 x 坐标统一偏移，`input::position_for_point` 命中同样扣除偏移；非整行 `before` 仍按起始列叠加（不推动后续文本） | 部分完成（整行已推动并修正命中；非整行列内 `before` 未改列宽映射） |
| 跨行 `hidden_text` 未覆盖 | `hidden_text` 覆盖层按起止行裁剪，支持跨行与整行范围 | 已完成（背景色遮挡实现，未做字形级透明；换行段按可视行裁剪） |
| markers 未接 overview/minimap | 概览标尺与 minimap 边缘新增 marker severity 色条/标记；行号槽圆点与行内弱背景保留 | 已完成 |
| 工作区编辑后诊断/括号着色同步阻塞 | 文档 > 64KB 时 `on_change` 走 `schedule_analysis`：120ms 去抖后在后台计算诊断/语义/Unicode/括号着色，回主线程前校验编辑器版本与语言；≤64KB 仍同步（低延迟） | 已完成（大文档后台化；小文档保持同步） |

## 2. 分阶段交付

| 阶段 | 提交 | 合并 | 内容 |
| --- | --- | --- | --- |
| P1 富装饰与标记 | `7928b2e3` | `3308510a` | before 整行占位/命中偏移、跨行 hidden、marker overview/minimap、测试 |
| P2 大文档后台分析 | `1f459fa4` | `7a10befd` | 64KB 阈值 + 120ms 去抖 + 后台计算 + 版本校验回写 |
| P3 字形 minimap | `4d424804` | `ebfb33f9` | `MinimapImage`/`CharRenderer`/`render_line` + GPUI 字形 run 缓存与绘制 |
| P4 ViewStates LRU | `09ea6fb9` | `50556054` | 工作区 `viewStates` memento 读写与旧格式回退 |
| P5 跨标签撤销 | `7ef80d94` | `468fe14d` | `SharedEditStack` + Tab 编辑器共享 + 变更录制 + 跨 Tab undo/redo 测试 |

## 3. 验证

- 根 workspace：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` 全部通过（`qraft-editor` 253 passed + 1 ignored）。
- 桌面壳：`cargo fmt --all -- --check`、`cargo clippy -p qraft-gpui -p qraft-editor-gpui --all-targets -- -D warnings`、`cargo test -p qraft-editor-gpui`（57 passed + 1 ignored）、`cargo test -p qraft-gpui`（715 passed）全部通过。
- 静态门禁：parity 20/20、i18n、tools 46/46、capability ledger、budgets、i18n/theme/catalog 生成物 `--check` 全部通过。
- 真实进程冒烟：debug 构建以 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.test`、隔离 prefs、`QRAFT_GPUI_TOOL=text_editor` 启动，主窗口创建成功。
- 本轮未重新跑 release 性能探针；第 69 轮 10 万行数据仍作为基准参考（`wrap_line` ≈48×、`indent_guides` ≈18.8×、`section_headers` ≈7.35×）。字形 minimap 的 run 生成只在版本/尺寸/折叠变化时执行并随 `minimap_cache` 缓存，尚未单独采集帧耗时。

## 4. 仍未纳入（架构边界或后续风险项）

- 扩展宿主、完整 LSP/rename/peek、diff/merge 编辑器族、TextMate/tree-sitter 引擎替换保持边界。
- `SharedEditStack` 只覆盖文本编辑，不含文件重命名/删除等文件操作；撤销时光标重置到文首，后续可保存选区快照提升体验。
- 字形 minimap 用 3×5 自建点阵字库，非 rscode 预烘焙字体；`use_lighter_font` 通过降低对比近似。
- 非整行 `before` 仍未进入列宽/命中映射，只按起点叠加绘制。
- 大文档分析去抖回写时 `tab.analysis` 缓存与旧格式 `viewState` 仍同时存在（双重写入用于向后兼容）。
