# 第 72 轮验收记录：文件撤销、IME 合并与字形 minimap 基准（2026-12-26）

> 基线：`main` @ `60ba7112`
> 提交：`836694a2`（文件撤销与短 IME 合并，合并 `690b5440`）、`9f7d3204`（release 基准，合并见 main 日志）

## 1. 已完成

- **文件操作级撤销**：`tree::FileOp` 支持新建文件/目录、重命名、删除文件（≤10MB 字节快照）/空目录的 undo/redo；`SharedEditStack` 统一混合文本编辑与宿主文件动作；重命名撤销/重做会同步迁移已打开的 Tab 路径；新建/重命名/删除成功后自动记录。
- **短 IME 输入合并**：`is_typing_step` 接受 ≤8 字节、不含换行的短提交以及单字符输入/退格；750ms 窗口内连续合并，长粘贴与多行输入断开。
- **字形 minimap release 基准**：新增忽略测试 `minimap_glyph_runs_benchmark`：
  ```text
  cargo test --release -p qraft-editor-gpui minimap_glyph_runs_benchmark -- --ignored --nocapture
  ```
  本机结果：120 行 × 100 轮 = **28.4125 ms**，即单次生成 120 行字形 run ≈ **0.284 ms**（缓存前，按文档版本只执行一次）。

## 2. 验证

- `qraft-editor-gpui`：59 tests（58 passed + 1 ignored，含新增 release 基准）；
- `qraft-gpui`：716 passed；
- `tree::tests::file_ops_undo_and_redo_roundtrip`、`edit_stack::tests::typing_steps_coalesce_but_word_edits_and_newlines_do_not` 通过；fmt/clippy 通过（使用本机已安装的 rustc 1.100.0 工具链）。

## 3. 仍未完成

- 大文档 `schedule_analysis` 的定时器级自动化测试（需要可控时钟驱动 120ms 去抖与版本丢弃）；
- 完整的 GPUI release **帧**耗时基准（当前只覆盖字形 run 生成，不含整帧布局/绘制）；
- 非整行列内 `before` 装饰的列宽/选区/命中映射；
- 删除非空目录、>10MB 文件不生成撤销快照、删除后不自动重开 Tab；
- 多字符 IME 的语言/词边界分组细化与长粘贴区分。
