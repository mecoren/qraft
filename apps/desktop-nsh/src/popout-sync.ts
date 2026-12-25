//! popout 窗口关闭回写：弹窗关闭前冲刷防抖文档，主窗收到关闭事件后按持久化快照重新水合。
//! 快照式语义（与 Tauri 同口径）：不做打开期间的实时双向同步，最后写入者胜出。

import { flushJsonFormatterWorkspace, reloadJsonFormatterWorkspace } from "./views/json-formatter";
import { flushTextCompareWorkspace, reloadTextCompareWorkspace } from "./views/text-compare";
import { flushEditorWorkspace, reloadEditorWorkspace } from "./workspaces/editor";
import { flushMarkdownWorkspace, reloadMarkdownWorkspace } from "./workspaces/markdown";

/** 弹窗关闭前冲刷该工具尚未落盘的防抖状态。 */
export async function flushToolWorkspace(toolId: string): Promise<void> {
  switch (toolId) {
    case "text_compare":
      await flushTextCompareWorkspace();
      return;
    case "json_formatter":
      await flushJsonFormatterWorkspace();
      return;
    case "markdown_editor":
      await flushMarkdownWorkspace();
      return;
    case "text_editor":
      await flushEditorWorkspace();
      return;
    default:
      return;
  }
}

/** 主窗在弹窗关闭后重新读取该工具持久化状态，使弹窗中的编辑回写可见。 */
export async function rehydrateToolWorkspace(toolId: string): Promise<void> {
  switch (toolId) {
    case "text_compare":
      await reloadTextCompareWorkspace();
      return;
    case "json_formatter":
      await reloadJsonFormatterWorkspace();
      return;
    case "markdown_editor":
      await reloadMarkdownWorkspace();
      return;
    case "text_editor":
      await reloadEditorWorkspace();
      return;
    default:
      return;
  }
}
