//! 输出区「发送到」菜单：把当前输出交接给其它工具（与 Tauri SendToMenu 目标一致）。

import { Text, View } from "nsh";
import { Menu, MenuItem } from "nsh/base";

import { displayName, find } from "./catalog";
import { pick } from "./i18n";
import { requestHandoff } from "./handoff";
import { openTool, toast } from "./state";
import { Icon } from "./ui";
import { openEditorText } from "./workspaces/editor";

const TARGETS = [
  "text_editor",
  "json_formatter",
  "json_minifier",
  "base64_codec",
  "hash_calculator",
  "text_compare",
];

export function SendToMenu(props: { text: () => string; id: string }) {
  const send = (toolId: string) => {
    const text = props.text();
    if (!text) return;
    if (toolId === props.id) return;
    if (toolId === "text_editor") {
      openTool("text_editor");
      openEditorText(text);
      toast("success", pick("已发送到文本编辑器", "Sent to Text Editor"));
      return;
    }
    requestHandoff(toolId, text);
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
        <Each of={TARGETS} key={(toolId) => toolId}>
          {(toolId) => {
            const id = toolId();
            const entry = find(id);
            if (!entry) return <View />;
            return (
              <MenuItem
                onSelect={() => send(id)}
                class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                testID={`send-to-${id}`}
                disabled={id === props.id}
              >
                <Text class="text-[12px] text-popover-foreground">{displayName(entry)}</Text>
              </MenuItem>
            );
          }}
        </Each>
      </View>
    </Menu>
  );
}
