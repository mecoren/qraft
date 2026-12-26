# 第 71 轮验收记录：撤销体验优化（2026-12-26）

> 上一轮：[89-round70-verification.md](89-round70-verification.md)
> 基线：`main` @ `291f01b4`；提交 `a2a13de4` → 合并 `37c8cee5`

> 后续提交：`836694a2`（文件撤销与短 IME 合并）

## 本轮改进

- **连续输入合并**：`SharedEditStack::push` 对同一编辑器、文本首尾相接、750ms 内的单字符输入/退格合并为一条 typing session；换行、单次多字符替换（粘贴/删除词等）与跨字段编辑自动断开。
- **选区快照恢复**：撤销/重做条目保存 `before_selection` / `after_selection`；工作区 `EditorTab` 维护 `last_undo_selection`，在每次 `Change` 时记录前后选区；共享撤销回写时恢复对应选区并夹取到文档范围，不再重置到文首。
- **撤销栈回写兼容**：跨 Tab 回写仍按编辑器版本通过 `after_model_changed` 同步全部视图；共享栈 `applying` 标记避免把撤销产生的 `Change` 再记录为新编辑，并同步更新工作区快照。
- **短 IME 提交合并**：单字符/短 IME 提交（新增非空、≤8 字节、不含换行）与连续退格在 750ms 窗口内合并；长粘贴/多行输入不合并。
- **文件操作级撤销**：`tree::FileOp` 覆盖新建文件/目录、重命名、删除文件（≤10MB 字节快照）/空目录的 undo/redo；`SharedEditStack` 统一存放文本条目与宿主文件动作（同一撤销顺序）；工作区在新建/重命名/删除成功后登记，重命名撤销/重做同步迁移已打开 Tab 路径并刷新文件树；测试 `file_ops_undo_and_redo_roundtrip`。
- **测试**：`typing_steps_coalesce_but_word_edits_and_newlines_do_not`、`shared_edit_stack_undoes_and_redoes_another_editor`（跨编辑器撤销/重做 + 选区恢复 + 连续输入合并为单步）、`file_ops_undo_and_redo_roundtrip`。

## 验证

- 根 workspace：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` 全绿。
- 桌面壳：fmt/clippy 全绿；`qraft-editor-gpui` 58 passed + 1 ignored；`qraft-gpui` 716 passed。
- 本地 `stable` 工具链目录缺少 cargo 可执行文件，以上门禁使用已安装的 `RUSTUP_TOOLCHAIN=1.100.0-x86_64-pc-windows-msvc` 执行（与项目此前 clippy 使用的 rustc 1.100.0 一致）。

## 仍未纳入

- 删除非空目录（当前树删除本身只允许空目录）、>10MB 文件的删除撤销（不生成快照，仍可删除）、删除后重新打开被关闭 Tab；
- 多字符 IME 仅按 8 字节窗口合并，未做语言/组合会话级区分；
- 非整行列内 `before` 装饰推动列宽映射（整行 `before` 已支持）；
- 大文档分析去抖的定时器级自动化测试与 release 帧耗时基准。
