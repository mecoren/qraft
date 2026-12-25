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

## 4. 执行与验证结果（2026-12-26）

### 4.1 提交记录

| 阶段 | 提交 | 合并 | 说明 |
| --- | --- | --- | --- |
| 阶段一功能对齐 | `ce577f14` | `b04e1a93` | 7 个折叠命令 + `bracket_guide_column` + 本计划；同分支含并发工作流的 `819c4026` 共享语法 token 缓存 |
| 阶段二 UI 优化 | `6ab70931` | `8c44f17d` | 括号对跨行引导、匹配括号描边、滚动条悬停加宽与轨道反馈、吸顶标题层次与投影 |
| 阶段二 UI 修正 | `368ea0a6` | `57c5a6ae` | 实机走查发现颜色色块遮挡字面量首字符，改为行底色条 |
| 阶段三性能优化 | `15c07783` | `7ae032d2` | 光标闪烁任务聚焦门控：失焦不创建/停止后台定时器与周期 `cx.notify()`，聚焦恢复 |
| 门禁修复 | `556f1509` | `d055605c` | 内联 `jwt_parser.rs` 格式参数解除根 clippy 既有阻断；格式化光标测试 |

> 工作区并发执行流追加的问题标记模型、诊断行标记、折叠控件模型/修饰键与查找匹配多光标命令已随 `main` 落盘并纳入回归测试。

### 4.2 门禁与测试

- 根 / GPUI `cargo fmt --all -- --check`：通过。
- 根 `cargo clippy --workspace --all-targets --locked -- -D warnings`：通过（含 `jwt_parser.rs` 修复）。
- `apps/desktop-gpui` `cargo clippy --all-targets --locked -- -D warnings`：通过。
- `cargo test -p qraft-editor --locked`：**250 passed / 0 failed**（1 个 ignored 性能探针）。
- `cargo test -p qraft-editor-gpui --locked`：**43 passed / 0 failed**（1 个 ignored）。
- `apps/desktop-gpui` `cargo test --locked`：**714 passed / 0 failed**（复跑 ×2 通过）。
- 根 `cargo test --workspace --locked`：**709 passed / 2 ignored**（core 262 + editor 250 + runtime 83 + tauri 85 + integration 29；ignored 为 perf probe 与桌面 smoke）。
- 静态门禁：`check-gpui-parity.mjs` **20/20**；`check-gpui-i18n.mjs` 通过（zh/en 2354 键一致、0 违规）；`check-gpui-capability-ledger.mjs` 通过（46/46，108 行，104/4/0 = 3.7%）；`check-gpui-tools.mjs` 46/46。

### 4.3 性能与视觉验证

- `cargo test --release -p qraft-editor --test perf_probe -- --ignored --nocapture`（最新读数）：缩进 100k 行 `1.818ms → 0.14ns`（约 1.30×10⁷×）；吸顶回退 `2.1101ms → 3.42ns`（约 6.17×10⁵×）；2000 行括号匹配 `344.6µs → 0.14ns`（约 2.40×10⁶×）。
- 调试构建：`cargo build --locked --bin qraft-gpui` 成功。
- 实机走查：隔离环境 `QRAFT_APP_IDENTIFIER=cn.wait.qraft.visual` 以调试构建采集视觉矩阵 6/6（welcome/editor/pdf × 1200×800 / 960×640）非空；并以 `visual-sample.rs` 打开文本编辑器实拍，发现颜色装饰器色块遮挡 `#3b82f6` 前两个字符，修复后复拍确认 `"#3b82f6"` 完整可见且行底显示蓝色色条。截图保存在本地 `dist/visual/round68-three-stage/`（`dist/` 已忽略，不入库）。
- 版本栈复核：crates.io 最新 `gpui-kit 1.1.0`（2026-12-21 发布）与 `gpui 0.3.0`，本壳锁定未变。

### 4.4 遗留与边界

- rscode 完整 exthost / LSP / 多窗口与 diff / merge 编辑器族仍属架构边界，未在本轮扩张。
- 本机为 Windows 11 x64 验证；Linux / macOS 由 CI 三平台矩阵覆盖，本机无真机证据。
- 截图、性能探针与运行数据仅留本地隔离目录，不入库。
