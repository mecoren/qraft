//! 输出区「发送到」菜单：把当前输出交接给其它工具（与 Tauri SendToMenu 目标一致）。

import { Text, View } from "nsh";
import { Menu, MenuItem } from "nsh/base";

import { displayName, find } from "./catalog";
import { pick } from "./i18n";
import { requestHandoff, type HandoffSide } from "./handoff";
import { openTool, toast } from "./state";
import { Icon } from "./ui";
import { openEditorText } from "./workspaces/editor";

interface SendTarget {
  key: string;
  toolId: string;
  side?: HandoffSide;
}

// 文本比较是双栏目标：扁平列出原始 A / 修改 B 两个入口（与 Tauri 一致）。
const TARGETS: SendTarget[] = [
  { key: "text_editor", toolId: "text_editor" },
  { key: "json_formatter", toolId: "json_formatter" },
  { key: "json_minifier", toolId: "json_minifier" },
  { key: "base64_codec", toolId: "base64_codec" },
  { key: "hash_calculator", toolId: "hash_calculator" },
  { key: "text_compare-left", toolId: "text_compare", side: "left" },
  { key: "text_compare-right", toolId: "text_compare", side: "right" },
];

export function SendToMenu(props: { text: () => string; id: string }) {
  const send = (toolId: string, side?: HandoffSide) => {
    const text = props.text();
    if (!text) return;
    if (toolId === props.id) return;
    if (toolId === "text_editor") {
      openTool("text_editor");
      openEditorText(text);
      toast("success", pick("已发送到文本编辑器", "Sent to Text Editor"));
      return;
    }
    requestHandoff(toolId, text, side);
    openTool(toolId);
    toast("success", pick("已发送到目标工具", "Sent to tool"));
  };
  return (
    <Menu
      trigger={
        <View
          class="h-[22px] px-1.5 flex-row items-center gap-1 rounded-[6px] hover:bg-accent"
          testID="tool-send-to"
          accessibilityLabel={pick("发送到", "Send to")}
        >
          <Icon name="send" size={12} />
          <Text class="text-[12px] text-muted-foreground">{pick("发送到", "Send to")}</Text>
        </View>
      }
      popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md min-w-[180px]"
      offset={4}
    >
      <View class="flex-col">
        <Each of={TARGETS} key={(target) => target.key}>
          {(target) => {
            const item = target();
            const entry = find(item.toolId);
            if (!entry) return <View />;
            const label = item.side
              ? `${displayName(entry)} · ${
                  item.side === "left" ? pick("原始 A", "Original A") : pick("修改 B", "Modified B")
                }`
              : displayName(entry);
            return (
              <MenuItem
                onSelect={() => send(item.toolId, item.side)}
                class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                testID={`send-to-${item.key}`}
                disabled={item.toolId === props.id}
              >
                <Text class="text-[12px] text-popover-foreground">{label}</Text>
              </MenuItem>
            );
          }}
        </Each>
      </View>
    </Menu>
  );
}
