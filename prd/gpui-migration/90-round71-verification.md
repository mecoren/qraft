# 第 71 轮验收记录：撤销体验优化（2026-12-26）

> 上一轮：[89-round70-verification.md](89-round70-verification.md)
> 基线：`main` @ `291f01b4`；提交 `a2a13de4` → 合并 `37c8cee5`

## 本轮改进

- **连续输入合并**：`SharedEditStack::push` 对同一编辑器、文本首尾相接、750ms 内的单字符输入/退格合并为一条 typing session；换行、单次多字符替换（粘贴/删除词等）与跨字段编辑自动断开。
- **选区快照恢复**：撤销/重做条目保存 `before_selection` / `after_selection`；工作区 `EditorTab` 维护 `last_undo_selection`，在每次 `Change` 时记录前后选区；共享撤销回写时恢复对应选区并夹取到文档范围，不再重置到文首。
- **撤销栈回写兼容**：跨 Tab 回写仍按编辑器版本通过 `after_model_changed` 同步全部视图；共享栈 `applying` 标记避免把撤销产生的 `Change` 再记录为新编辑，并同步更新工作区快照。
- **测试**：`typing_steps_coalesce_but_word_edits_and_newlines_do_not`、`shared_edit_stack_undoes_and_redoes_another_editor`（跨编辑器撤销/重做 + 选区恢复 + 连续输入合并为单步）。

## 验证

- 根 workspace：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` 全绿。
- 桌面壳：fmt/clippy 全绿；`qraft-editor-gpui` 58 passed + 1 ignored；`qraft-gpui` 715 passed。
- 本地 `stable` 工具链目录缺少 cargo 可执行文件，以上门禁使用已安装的 `RUSTUP_TOOLCHAIN=1.100.0-x86_64-pc-windows-msvc` 执行（与项目此前 clippy 使用的 rustc 1.100.0 一致）。

## 仍未纳入

- 文件重命名/删除等文件操作撤销；
- 粘贴/多字符 IME 输入按 rscode 粒度分组的进一步细化（当前多字符编辑各自成条，不误合并）；
- 非整行列内 `before` 装饰推动列宽映射（整行 `before` 已支持）；
- 大文档分析去抖的定时器级自动化测试与 release 帧耗时基准。
