//! 剪贴板智能检测提示条（Smart Detection 被动呈现层）。
//!
//! 壳层在启动 / 窗口聚焦时读取剪贴板并探测（设置开启时）；命中后在工作区顶部
//! 渲染建议工具 chip，点击即预填剪贴板文本并跳转工具。

import { Text, View } from "nsh";

import { displayName, find } from "./catalog";
import { t } from "./i18n";
import { requestHandoff } from "./handoff";
import { dismissDetect, openTool, shell } from "./state";
import { Btn, Icon } from "./ui";

export function ClipboardDetectBar() {
  const entries = () =>
    shell()
      .detectedTools.map((detection) => ({ detection, entry: find(detection.toolId) }))
      .filter((item) => item.entry !== undefined)
      .slice(0, 3);
  return (
    <If when={!shell().detectDismissed && entries().length > 0}>
      <View
        class="h-9 shrink-0 w-full flex-row items-center gap-2 px-3 border-b border-border bg-card"
        testID="clipboard-detect-bar"
      >
        <Icon name="sparkles" size={14} color="primary" />
        <Text class="text-[12px] text-muted-foreground shrink-0">
          {t("chrome.detect.bar_label")}
        </Text>
        <View class="flex-1 min-w-0 flex-row items-center flex-wrap gap-1.5">
          <Each of={entries()} key={(item) => item.detection.toolId}>
            {(item) => {
              const current = item();
              const entry = current.entry;
              if (!entry) return <View />;
              return (
                <View
                  class="h-6 shrink-0 flex-row items-center gap-1 px-2 rounded-[6px] border border-border bg-background hover:bg-accent"
                  onPress={() => {
                    requestHandoff(entry.id, shell().detectedText);
                    openTool(entry.id);
                  }}
                  accessibilityLabel={t(current.detection.reason)}
                  testID={`detect-chip-${entry.id}`}
                >
                  <Text class="text-[12px] text-muted-foreground">
                    {t(current.detection.reason)}
                  </Text>
                  <Text class="text-[12px] font-medium text-foreground">
                    {`· ${displayName(entry)}`}
                  </Text>
                </View>
              );
            }}
          </Each>
        </View>
        <Btn
          variant="icon"
          onPress={dismissDetect}
          accessibilityLabel={t("chrome.detect.bar_dismiss")}
          testID="detect-bar-close"
          class="size-6 h-6 w-6"
        >
          <Icon name="x" size={14} />
        </Btn>
      </View>
    </If>
  );
}
