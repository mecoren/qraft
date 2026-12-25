//! 编辑器原生右键菜单：编辑动作走系统 role，查找/导航/命名风格走应用回调。

import { Menu, type MenuItem } from "nsh/desktop";

import { pick } from "./i18n";

export interface EditorContextMenuOptions {
  x: number;
  y: number;
  onFind: () => void;
  onFindSelection?: () => void;
  onGoToDefinition?: () => void;
  onShowCompletions?: () => void;
  onCycleNamingCase?: () => void;
  onToggleCase?: () => void;
}

/** 在编辑器右键位置弹出原生菜单；关闭后 Promise 自会兑现，失败静默不阻塞编辑。 */
export function showEditorContextMenu(options: EditorContextMenuOptions): void {
  const items: MenuItem[] = [
    { label: pick("撤销", "Undo"), role: "undo" },
    { label: pick("重做", "Redo"), role: "redo" },
    { type: "separator" },
    { label: pick("剪切", "Cut"), role: "cut" },
    { label: pick("复制", "Copy"), role: "copy" },
    { label: pick("粘贴", "Paste"), role: "paste" },
    { label: pick("全选", "Select All"), role: "selectAll" },
    { type: "separator" },
    { label: pick("查找替换", "Find and replace"), shortcut: "mod+f", onSelect: options.onFind },
  ];
  if (options.onFindSelection) {
    items.push({
      label: pick("使用选区查找", "Find with selection"),
      onSelect: options.onFindSelection,
    });
  }
  if (options.onGoToDefinition || options.onShowCompletions) {
    items.push({ type: "separator" });
    if (options.onGoToDefinition) {
      items.push({
        label: pick("转到定义", "Go to Definition"),
        shortcut: "f12",
        onSelect: options.onGoToDefinition,
      });
    }
    if (options.onShowCompletions) {
      items.push({
        label: pick("显示补全", "Trigger Suggest"),
        shortcut: "mod+space",
        onSelect: options.onShowCompletions,
      });
    }
  }
  if (options.onCycleNamingCase || options.onToggleCase) {
    items.push({ type: "separator" });
    if (options.onCycleNamingCase) {
      items.push({
        label: pick("循环命名风格", "Cycle naming style"),
        shortcut: "mod+shift+u",
        onSelect: options.onCycleNamingCase,
      });
    }
    if (options.onToggleCase) {
      items.push({
        label: pick("切换大小写", "Toggle case"),
        shortcut: "mod+shift+l",
        onSelect: options.onToggleCase,
      });
    }
  }
  void Menu.popup(items, { x: options.x, y: options.y }).catch(() => {});
}
