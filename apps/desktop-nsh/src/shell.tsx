//! 壳层：32 px 标题栏 + 侧栏 + 主区 + 浮层 / Toast + 快捷键 + 窗口与文件事件。

import { Text, View, effect, keymap } from "nsh";
import { Application, Window, currentWindow } from "nsh/desktop";

import * as api from "./api";
import { displayName, find, popoutSize } from "./catalog";
import { t } from "./i18n";
import { OverlayLayer } from "./overlays";
import { ExtensionsPage, HistoryPage } from "./pages";
import {
  applyEnvRoute,
  handleDrop,
  handleLaunch,
  shortcutClearInput,
  shortcutCopyOutput,
  shortcutEscape,
  shortcutExecute,
  shortcutOpenFile,
  shortcutSave,
} from "./routing";
import { Sidebar } from "./sidebar";
import {
  dismissToast,
  popoutRequest,
  shell,
  showHistory,
  toastError,
  toggleOverlay,
  toggleSidebar,
  type Toast,
} from "./state";
import { ToolView } from "./tool-view";
import { Icon } from "./ui";
import { WelcomePage } from "./welcome";

/** 注册全局快捷键（按窗口绑定，popout 独立窗口各自注册）。 */
export function registerShortcuts(): void {
  keymap.bind({
    "ctrl+b": () => toggleSidebar(),
    "ctrl+k": () => toggleOverlay("palette"),
    "ctrl+p": () => toggleOverlay("palette"),
    "ctrl+,": () => toggleOverlay("settings"),
    "ctrl+h": () => showHistory(),
    "ctrl+shift+f": () => toggleOverlay("search"),
    "ctrl+l": () => shortcutClearInput(),
    "ctrl+enter": () => shortcutExecute(),
    "ctrl+shift+c": () => shortcutCopyOutput(),
    "ctrl+s": () => shortcutSave(),
    "ctrl+o": () => shortcutOpenFile(),
    escape: () => shortcutEscape(),
  });
}

function openPopoutWindow(toolId: string): void {
  const entry = find(toolId);
  if (!entry) return;
  const [width, height] = popoutSize(entry);
  try {
    const win = Window.open(() => <PopoutRoot toolId={toolId} />, {
      id: `tool:${toolId}`,
      title: `${displayName(entry)} · Qraft`,
      defaultSize: { width, height },
      minSize: { width: 420, height: 320 },
    });
    win?.focus();
  } catch (error) {
    toastError(error);
  }
}

function PopoutRoot(props: { toolId: string }) {
  registerShortcuts();
  return (
    <View
      class="flex-1 w-full h-full flex-col overflow-hidden bg-background text-foreground font-sans"
      style={{ paddingLeft: 12, paddingTop: 8, paddingRight: 12, paddingBottom: 12 }}
    >
      <ToolView toolId={props.toolId} />
    </View>
  );
}

/** 壳层根组件（主窗口内容）。 */
export function App() {
  registerShortcuts();
  setupWindowState();
  setupPopoutHandling();
  setupLaunchHandling();

  return (
    <View
      class="flex-1 w-full h-full relative overflow-hidden flex-col bg-background text-foreground font-sans"
      onFileDrop={({ uris }) => {
        void handleDrop(uris ?? []);
      }}
      testID="app-root"
    >
      <Titlebar />
      <View class="flex-1 min-h-0 min-w-0 w-full flex-row overflow-hidden">
        <Sidebar />
        <View class="flex-1 min-w-0 min-h-0 flex-col bg-background">
          <MainContent />
        </View>
      </View>
      <OverlayLayer />
      <ToastLayer />
    </View>
  );
}

function setupPopoutHandling(): void {
  effect(() => {
    const request = popoutRequest();
    if (!request) return;
    popoutRequest.set(null);
    openPopoutWindow(request);
  });
}

let launchHandled = false;

function setupLaunchHandling(): void {
  Application.on("secondInstance", (launch) => {
    void handleLaunch(launch);
  });
  effect(() => {
    if (launchHandled) return;
    launchHandled = true;
    void (async () => {
      await applyEnvRoute();
      await handleLaunch(Application.launch());
    })();
  });
}

/* ------------------------------- 窗口状态 ------------------------------- */

let windowStateSetup = false;

function setupWindowState(): void {
  const win = currentWindow();
  if (windowStateSetup) return;
  windowStateSetup = true;
  let restored = false;
  let saveTimer: ReturnType<typeof setTimeout> | null = null;

  const saveNow = (): void => {
    const state = win.state();
    if (!state) return;
    const scale = state.scaleFactor || 1;
    void api
      .request("platform.save_window_state", {
        width: state.contentBounds.size.width * scale,
        height: state.contentBounds.size.height * scale,
        x: state.bounds.origin.x * scale,
        y: state.bounds.origin.y * scale,
        maximized: state.mode === "maximized",
        fullscreen: state.mode === "fullScreen",
      })
      .catch(() => {});
  };
  const scheduleSave = (): void => {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      saveTimer = null;
      saveNow();
    }, 250);
  };

  effect(() => {
    const state = win.state();
    if (!state || restored) return;
    restored = true;
    const saved = api.boot().windowState;
    if (!saved) return;
    const scale = state.scaleFactor || 1;
    const width = Math.min(2400, Math.max(720, saved.width / scale));
    const height = Math.min(1600, Math.max(480, saved.height / scale));
    const rawX = saved.prev_x ?? saved.x;
    const rawY = saved.prev_y ?? saved.y;
    const frame: {
      origin?: { x?: number; y?: number };
      size: { width: number; height: number };
      animated: boolean;
    } = { size: { width, height }, animated: false };
    if (rawX !== null || rawY !== null) {
      frame.origin = {
        x: Math.max(0, (rawX ?? 0) / scale),
        y: Math.max(0, (rawY ?? 0) / scale),
      };
    }
    setTimeout(() => {
      win.setBounds(frame);
      if (saved.maximized) win.setMode("maximized");
    }, 0);
  });

  win.on("boundsChange", scheduleSave);
  win.on("modeChange", scheduleSave);
  win.on("closePress", saveNow);
  Application.on("quit", saveNow);
}

/* ------------------------------- 标题栏 ------------------------------- */

function overlayTitle(): string {
  const overlay = shell().overlay;
  if (overlay === "palette") return t("命令面板");
  if (overlay === "search") return t("搜索工具、设置与页面");
  if (overlay === "settings") return t("设置");
  if (overlay === "about") return t("关于");
  return t("检查更新");
}

function currentToolEntry() {
  const state = shell();
  if (state.view !== "tool" || !state.currentTool) return undefined;
  return find(state.currentTool);
}

function TitlebarCenter() {
  return (
    <View class="h-full flex-row items-center justify-center">
      <If when={shell().overlay !== null}>
        <Text class="text-[12px] font-medium text-muted-foreground">{overlayTitle()}</Text>
      </If>
      <If when={shell().overlay === null && currentToolEntry() !== undefined}>
        <View class="flex-row items-center gap-2 h-full px-1">
          <Icon name={currentToolEntry()?.icon ?? "file"} size={16} />
          <Text class="text-[12px] font-medium text-muted-foreground whitespace-nowrap">
            {currentToolEntry() ? displayName(currentToolEntry()!) : ""}
          </Text>
        </View>
      </If>
      <If when={shell().overlay === null && shell().view === "extensions"}>
        <View class="flex-row items-center gap-2 h-full">
          <Icon name="puzzle" size={16} />
          <Text class="text-[12px] font-medium text-muted-foreground">{t("扩展")}</Text>
        </View>
      </If>
      <If when={shell().overlay === null && shell().view === "history"}>
        <View class="flex-row items-center gap-2 h-full">
          <Icon name="history" size={16} />
          <Text class="text-[12px] font-medium text-muted-foreground">{t("历史")}</Text>
        </View>
      </If>
    </View>
  );
}

function Titlebar() {
  const win = currentWindow();
  return (
    <View
      class="h-8 min-h-8 shrink-0 w-full flex-row items-center bg-sidebar border-b border-sidebar-border text-sidebar-foreground"
      style={{ height: 32, paddingLeft: win.titleBar().left }}
      desktop={{ windowDrag: true }}
      testID="titlebar"
    >
      <View class="h-full shrink-0 flex-row items-center gap-0.5 pl-3 pr-2">
        <Icon name="logo" size={16} color="sidebar-foreground" />
        <Text class="text-[12px] font-medium text-foreground">Qraft</Text>
      </View>
      <View class="flex-1 min-w-0 h-full flex-row items-center justify-center">
        <TitlebarCenter />
      </View>
    </View>
  );
}

/* ------------------------------- 主区 ------------------------------- */

function MainContent() {
  return (
    <>
      <If when={shell().view === "welcome"}>
        <WelcomePage />
      </If>
      <If when={shell().view === "extensions"}>
        <ExtensionsPage />
      </If>
      <If when={shell().view === "history"}>
        <HistoryPage />
      </If>
      <If when={shell().view === "tool" && shell().currentTool !== null}>
        <Each of={[shell().currentTool ?? ""]} key={(id) => id}>
          {(toolId) => (
            <View
              class="flex-1 min-h-0 min-w-0 flex-col"
              style={{ paddingLeft: 12, paddingTop: 8, paddingRight: 12, paddingBottom: 12 }}
            >
              <ToolView toolId={toolId()} />
            </View>
          )}
        </Each>
      </If>
      <If when={shell().view === "tool" && shell().currentTool === null}>
        <View class="flex-1 items-center justify-center">
          <Text class="text-[15px] text-foreground">{t("打开工具")}</Text>
        </View>
      </If>
    </>
  );
}

/* ------------------------------- Toast ------------------------------- */

function toastVisual(kind: Toast["kind"]): { icon: string; color: "primary" | "success" | "destructive" } {
  if (kind === "success") return { icon: "check", color: "success" };
  if (kind === "error") return { icon: "alert", color: "destructive" };
  return { icon: "info", color: "primary" };
}

function ToastLayer() {
  return (
    <View
      class="absolute flex-col items-end gap-2"
      style={{ right: 16, bottom: 16 }}
      testID="toast-layer"
    >
      <Each of={shell().toasts} key={(item) => item.id}>
        {(item) => (
          <View
            class="min-h-11 max-w-[380px] px-4 py-2 flex-row items-center gap-2 rounded-[14px] border border-border bg-popover shadow-lg"
            onPress={() => dismissToast(item().id)}
            accessibilityLabel={item().message}
          >
            <Icon name={toastVisual(item().kind).icon} size={16} color={toastVisual(item().kind).color} />
            <Text class="text-[12px] text-foreground">{item().message}</Text>
            <Icon name="x" size={14} />
          </View>
        )}
      </Each>
    </View>
  );
}
