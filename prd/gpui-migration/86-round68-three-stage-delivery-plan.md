# 第 68 轮三阶段收口计划：功能对齐 → UI 优化 → 性能优化（2026-12-26）

> 基线：`main` 已合并 `origin/main`（含 NSH / 移动端第 68 轮提交）与本地 rscode 编辑器对齐 P0–P5（提交 `46ca650a`、`5214a708`、`cff49096` 等）。
> 目标：在既有 Round 68 成果上补齐剩余编辑器折叠命令与括号引导模型，完成 UI 细节打磨与性能收口，按阶段独立提交、合并 `main` 并推送 `origin/main`。
> 技术栈核对：crates.io 最新 `gpui-kit 1.1.0`（2026-12-21 发布）与 `gpui 0.3.0`，本壳继续以 `gpui-fast` 后端锁定，无旧版或稳定版替代。

## 0. 阶段门禁（每阶段共用）

- 根 workspace：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo test --workspace --locked`。
- GPUI：`cargo fmt --all -- --check`、`cargo clippy --all-targets --locked -- -D warnings`、`cargo test --locked`（全量 ×2）。
- 静态门禁：`node scripts/check-gpui-parity.mjs`（20/20）、`check-gpui-i18n.mjs`、`check-gpui-capability-ledger.mjs`、`check-gpui-tools.mjs`。
- 每阶段提交后 `--no-ff` 合并 `main`，确认 `main` 可编译并推送 `origin/main`。

## 1. 阶段一 · 功能对齐（预计 35 分钟）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| F1.1 折叠命令补齐 | `EditorCommand` 增加 `FoldAllExcept` / `UnfoldAllExcept` / `FoldAllMarkerRegions` / `UnfoldAllMarkerRegions` / `FoldAllBlockComments` / `FoldLevel(u8)` / `CreateFoldingRangeFromSelection`；复用 `qraft-editor` 的 `set_collapse_state_for_rest`、`set_collapse_state_for_type`、`set_collapse_state_at_level`、`FoldingRegions::sanitize_and_merge`；块注释折叠按语言 `block_comment` 扫描并合并进折叠区间 | GPUI 测试覆盖：选区外折叠/展开、区域标记折叠/展开、层级折叠、块注释折叠、按选区创建手动折叠；`qraft-editor-gpui` 全量测试通过 | 20 min |
| F1.2 括号引导模型 | `qraft-editor::brackets::bracket_guide_column`：多行括号对按开/闭括号较小可视列返回 0 基引导列（全角/Tab 感知），单行或反序返回 `None`；公开导出并加单测 | `cargo test -p qraft-editor` 新增用例通过；fmt/clippy 无告警 | 10 min |
| F1.3 功能门禁核对 | 运行 Tauri 46 工具、GPUI 工具注册、parity、i18n、capability ledger 静态门禁，确认 Round 68 未引入功能缺口 | 工具 46/46、parity 20/20、i18n 0 违规、ledger 通过 | 5 min |

阶段一提交：`feat(gpui): 补齐编辑器折叠命令与括号引导模型`，合并 `main` 后推送。

## 2. 阶段二 · UI 优化（预计 30 分钟）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| U2.1 括号对引导与活动括号样式 | `render_row` 绘制当前匹配括号对的纵向引导线（按 `bracket_guide_column`，仅跨行对）；匹配括号高亮改为低透明填充 + 主题色 1px 描边，保持浅/深色主题一致 | 单测 + `cargo test -p qraft-editor-gpui` 通过；代码走查坐标与滚动/软换行裁剪正确 | 15 min |
| U2.2 滚动条与吸顶细节 | 垂直/水平滚动条滑块悬停加宽并提高对比度、轨道悬停轻底（参考 Arke/Windows 11 动态滚动条）；吸顶标题正文使用前景色、末行加强、保留底部分隔线；minimap 视口框保持既有主题色 | GPUI 全量测试通过；fmt/clippy 通过；无布局回归 | 10 min |
| U2.3 实机走查 | 开发构建启动隔离环境（`QRAFT_APP_IDENTIFIER=cn.wait.qraft.test`），如环境允许用现有捕获脚本复核编辑器首屏与查找浮层；记录真实观察，环境阻塞则明确说明 | 截图/运行观察或明确阻塞记录 | 5 min |

阶段二提交：`style(gpui): 增加括号引导与滚动条悬停细节`，合并 `main` 后推送。

## 3. 阶段三 · 性能优化与交付（预计 45 分钟）

| 节点 | 交付 | 验收条件 | 预估 |
| --- | --- | --- | --- |
| P3.1 光标闪烁聚焦态收口 | 光标闪烁定时任务仅在编辑器聚焦且需要绘制时唤醒；失焦/销毁停止 500ms 定时通知，避免空闲重绘；重新聚焦恢复闪烁 | 新增/既有单测通过；代码检查确认失焦不产生周期 `cx.notify()` | 15 min |
| P3.2 token 缓存与热路径复核 | 保留并验证工作区已有的 `SyntaxCache` 共享 `Rc<LineTokens>` 零拷贝改动（如已提交则复核）；release 性能探针 `perf_probe` 复跑 | `perf_probe` 输出缩进/吸顶/括号热路径倍率；`cargo test --release -p qraft-editor --test perf_probe -- --ignored --nocapture` 通过 | 10 min |
| P3.3 全量验证与交付 | 根/GPUI fmt、clippy、test（全量 ×2）、静态门禁；修复影响门禁的既有 lint（如 `jwt_parser.rs`）；落盘本轮验收记录与账本；合并推送 `origin/main` | 所有门禁通过并记录实际数字；`main == origin/main` | 20 min |

阶段三提交：`perf(gpui): 收口光标闪烁焦点调度与热路径验收`，合并 `main` 后推送。
