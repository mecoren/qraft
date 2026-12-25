//! 壳层：32 px 标题栏 + 侧栏 + 主区 + 浮层 / Toast + 快捷键 + 窗口与文件事件。

import { Clipboard, ErrorBoundary, Text, View, effect, keymap, signal } from "nsh";
import { Menu, MenuItem, MenuSeparator } from "nsh/base";
import { Application, Window, currentWindow } from "nsh/desktop";

import * as api from "./api";
import { displayName, find, popoutSize } from "./catalog";
import { ClipboardDetectBar } from "./clipboard-bar";
import { pick, t } from "./i18n";
import { OverlayLayer } from "./overlays";
import { ExtensionsPage, HistoryPage } from "./pages";
import { flushToolWorkspace, rehydrateToolWorkspace } from "./popout-sync";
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
  refreshClipboardDetection,
  setupCrossWindowSync,
  shell,
  shortcutsSignal,
  showHistory,
  titlebarMenu,
  toastError,
  toggleOverlay,
  toggleSidebar,
  type Toast,
} from "./state";
import { ToolView } from "./tool-view";
import { Btn, Icon, motionMs } from "./ui";
import { WelcomePage } from "./welcome";
import {
  newEditorTab,
  editorMenuState,
  flushEditorWorkspace,
  openEditorDialog,
  openEditorFolderDialog,
  reopenClosedEditorTab,
  saveEditorActive,
  shortcutEditorCloseActive,
  shortcutEditorCloseAll,
  shortcutEditorCycleNamingCase,
  shortcutEditorCycleTab,
  shortcutEditorDiffNext,
  shortcutEditorDiffPrev,
  shortcutEditorNavigateBack,
  shortcutEditorNavigateForward,
  shortcutEditorSaveAll,
  shortcutEditorSelectIndex,
  shortcutEditorToggleCase,
  shortcutEditorToggleFind,
  shortcutEditorToggleSidebar,
} from "./workspaces/editor";
import {
  closeMarkdownActive,
  flushMarkdownWorkspace,
  markdownMenuState,
  newMarkdownTab,
  openMarkdownDialog,
  saveMarkdownActive,
  saveMarkdownAsActive,
  shortcutMarkdownToggleFind,
} from "./workspaces/markdown";

/** 把配置里的 "Ctrl+Shift+K" 形式绑定转为 nsh keymap 的 keystroke 名称。 */
function toKeystroke(binding: string): string | null {
  const parts = binding
    .split("+")
    .map((part) => part.trim())
    .filter((part) => part.length > 0);
  if (parts.length === 0) return null;
  const names: Record<string, string> = {
    esc: "escape",
    escape: "escape",
    space: "space",
    tab: "tab",
    enter: "enter",
    backspace: "backspace",
    delete: "delete",
    insert: "insert",
    up: "up",
    down: "down",
    left: "left",
    right: "right",
    home: "home",
    end: "end",
    pageup: "pageup",
    pagedown: "pagedown",
  };
  const out: string[] = [];
  for (const part of parts) {
    const lower = part.toLowerCase();
    if (lower === "ctrl" || lower === "control") out.push("ctrl");
    else if (lower === "shift") out.push("shift");
    else if (lower === "alt") out.push("alt");
    else if (lower === "meta" || lower === "cmd" || lower === "win" || lower === "platform") {
      out.push("cmd");
    } else {
      out.push(names[lower] ?? lower);
    }
  }
  return out.join("+");
}

/** 当前可用的快捷键动作表（键名与 Tauri config.shortcuts 一致）。 */
function shortcutHandlers(): Record<string, () => void> {
  const inEditor = () =>
    shell().view === "tool" && shell().currentTool === "text_editor";
  const inMarkdown = () =>
    shell().view === "tool" && shell().currentTool === "markdown_editor";
  return {
    open_command_palette: () => toggleOverlay("palette"),
    toggle_sidebar: () => toggleSidebar(),
    execute_tool: () => shortcutExecute(),
    clear_input: () => shortcutClearInput(),
    copy_output: () => shortcutCopyOutput(),
    toggle_settings: () => toggleOverlay("settings"),
    switch_tool: () => toggleOverlay("palette"),
    open_history: () => showHistory(),
    close_panel: () => shortcutEscape(),
    save_file: () => shortcutSave(),
    open_file: () => shortcutOpenFile(),
    global_search: () => toggleOverlay("search"),
    search: () => {
      if (inEditor()) shortcutEditorToggleFind();
      else if (inMarkdown()) shortcutMarkdownToggleFind();
    },
    new_file: () => {
      if (inEditor()) newEditorTab();
      else if (inMarkdown()) newMarkdownTab();
    },
    save_all: () => {
      if (inEditor()) shortcutEditorSaveAll();
      else if (inMarkdown()) saveMarkdownActive();
    },
    close_editor: () => {
      if (inEditor()) shortcutEditorCloseActive();
      else if (inMarkdown()) closeMarkdownActive();
    },
    close_all_editors: () => {
      if (inEditor()) shortcutEditorCloseAll();
    },
    toggle_editor_sidebar: () => {
      if (inEditor()) shortcutEditorToggleSidebar();
    },
    next_tab: () => {
      if (inEditor()) shortcutEditorCycleTab(1);
    },
    previous_tab: () => {
      if (inEditor()) shortcutEditorCycleTab(-1);
    },
    reopen_closed_tab: () => {
      if (inEditor()) reopenClosedEditorTab();
    },
    navigate_edit_back: () => {
      if (inEditor()) shortcutEditorNavigateBack();
    },
    navigate_edit_forward: () => {
      if (inEditor()) shortcutEditorNavigateForward();
    },
    diff_prev_change: () => {
      if (inEditor()) shortcutEditorDiffPrev();
    },
    diff_next_change: () => {
      if (inEditor()) shortcutEditorDiffNext();
    },
    cycle_naming_case: () => {
      if (inEditor()) shortcutEditorCycleNamingCase();
    },
    toggle_case: () => {
      if (inEditor()) shortcutEditorToggleCase();
    },
  };
}

/** 注册全局快捷键（按窗口绑定，随快捷键配置变化自动重绑）。 */
export function registerShortcuts(): void {
  effect(() => {
    const shortcuts = shortcutsSignal();
    const handlers = shortcutHandlers();
    const disposers: Array<() => void> = [];
    for (const [name, handler] of Object.entries(handlers)) {
      const raw = shortcuts[name] ?? "";
      const keystroke = raw.trim() === "" ? null : toKeystroke(raw);
      if (!keystroke) continue;
      try {
        disposers.push(keymap.bind(keystroke, () => handler()));
      } catch {
        /* 非法或平台保留的快捷键忽略绑定 */
      }
    }
    // 编辑器固定映射：Alt+1..9 直达第 N 个标签（与 Tauri 一致，不进可配置表）。
    for (let index = 0; index < 9; index += 1) {
      try {
        disposers.push(
          keymap.bind(`alt+${index + 1}`, () => {
            const state = shell();
            if (state.view === "tool" && state.currentTool === "text_editor") {
              shortcutEditorSelectIndex(index);
            }
          }),
        );
      } catch {
        /* 平台保留组合忽略 */
      }
    }
    // 菜单键盘操作：Alt+F / Alt+V 打开标题栏 File / View 菜单（随后方向键 + Enter 可选）。
    try {
      disposers.push(
        keymap.bind("alt+f", () => {
          const state = shell();
          if (
            state.overlay === null &&
            state.view === "tool" &&
            (state.currentTool === "text_editor" || state.currentTool === "markdown_editor")
          ) {
            titlebarMenu.set(titlebarMenu() === "file" ? null : "file");
          }
        }),
      );
    } catch {
      /* 平台保留组合忽略 */
    }
    try {
      disposers.push(
        keymap.bind("alt+v", () => {
          const state = shell();
          if (
            state.overlay === null &&
            state.view === "tool" &&
            state.currentTool === "text_editor"
          ) {
            titlebarMenu.set(titlebarMenu() === "view" ? null : "view");
          }
        }),
      );
    } catch {
      /* 平台保留组合忽略 */
    }
    return () => {
      for (const dispose of disposers) dispose();
    };
  });
}

const popoutCloseBound = new Set<string>();

function openPopoutWindow(toolId: string): void {
  const entry = find(toolId);
  if (!entry || entry.special) return;
  const id = `tool:${toolId}`;
  const [width, height] = popoutSize(entry);
  try {
    const win = Window.open(() => <PopoutRoot toolId={toolId} />, {
      id,
      title: `${displayName(entry)} · Qraft`,
      defaultSize: { width, height },
      minSize: { width: 420, height: 320 },
      closeOnPress: false,
    });
    if (win && !popoutCloseBound.has(id)) {
      popoutCloseBound.add(id);
      win.on("close", () => {
        popoutCloseBound.delete(id);
        void rehydrateToolWorkspace(toolId).catch(() => {});
      });
    }
    win?.focus();
  } catch (error) {
    toastError(error);
  }
}

/** 视图渲染异常兜底：显示错误并可重试 / 复制，避免单个工具渲染错误拖垮整窗。 */
function ErrorFallback(props: { error: unknown; reset: () => void }) {
  const message = () => (props.error instanceof Error ? props.error.message : String(props.error));
  return (
    <View
      class="flex-1 w-full h-full items-center justify-center gap-3 p-6 bg-background"
      role="alert"
      testID="app-error-boundary"
    >
      <Icon name="alert" size={28} color="destructive" />
      <Text class="text-[15px] font-medium text-foreground">
        {pick("界面发生异常", "Something went wrong")}
      </Text>
      <Text class="max-w-[520px] text-[12px] font-mono text-muted-foreground" testID="app-error-message">
        {message()}
      </Text>
      <View class="flex-row items-center gap-2">
        <Btn variant="primary" onPress={props.reset} testID="app-error-retry">
          <Text class="text-[12px] text-primary-foreground">{pick("重试", "Retry")}</Text>
        </Btn>
        <Btn
          variant="ghost"
          onPress={() => void Clipboard.writeText(message())}
          testID="app-error-copy"
        >
          <Text class="text-[12px] text-foreground">{pick("复制错误", "Copy error")}</Text>
        </Btn>
      </View>
    </View>
  );
}

function PopoutRoot(props: { toolId: string }) {
  registerShortcuts();
  setupCrossWindowSync();
  effect(() => {
    const win = currentWindow();
    let closing = false;
    const offClose = win.on("closePress", () => {
      if (closing) return;
      closing = true;
      void (async () => {
        try {
          await flushToolWorkspace(props.toolId);
        } catch {
          /* 冲刷失败不阻塞窗口关闭 */
        }
        win.close();
      })();
    });
    const offQuit = Application.on("quit", async () => {
      await flushToolWorkspace(props.toolId).catch(() => {});
    });
    return () => {
      offClose();
      offQuit();
    };
  });
  return (
    <ErrorBoundary fallback={(error, reset) => <ErrorFallback error={error} reset={reset} />}>
      <View
        class="flex-1 w-full h-full flex-col overflow-hidden bg-background text-foreground font-sans"
        style={{ paddingLeft: 12, paddingTop: 8, paddingRight: 12, paddingBottom: 12 }}
      >
        <ToolView toolId={props.toolId} />
      </View>
    </ErrorBoundary>
  );
}

/** 字重档位 → 根视图 Tailwind 字重类（文本样式沿视图树继承，显式字重类覆盖）。 */
const FONT_WEIGHT_CLASS: Record<string, string> = {
  light: "font-[300]",
  regular: "font-[400]",
  medium: "font-[500]",
  semibold: "font-[600]",
  bold: "font-[700]",
};

/** 壳层根组件（主窗口内容）。 */
export function App() {
  registerShortcuts();
  setupCrossWindowSync();
  setupWindowState();
  setupPopoutHandling();
  setupLaunchHandling();
  setupClipboardDetection();

  return (
    <ErrorBoundary fallback={(error, reset) => <ErrorFallback error={error} reset={reset} />}>
      <View
        class={`flex-1 w-full h-full relative overflow-hidden flex-col bg-background text-foreground font-sans ${
          FONT_WEIGHT_CLASS[shell().fontWeight] ?? "font-[400]"
        }`}
        onFileDrop={({ uris }) => {
          void handleDrop(uris ?? []);
        }}
        testID="app-root"
      >
        <Titlebar />
        <View class="flex-1 min-h-0 min-w-0 w-full flex-row overflow-hidden">
          <Sidebar />
          <View class="flex-1 min-w-0 min-h-0 flex-col bg-background">
            <ClipboardDetectBar />
            <MainContent />
          </View>
        </View>
        <OverlayLayer />
        <ToastLayer />
      </View>
    </ErrorBoundary>
  );
}

let clipboardSetupDone = false;

/** 启动 / 窗口重新聚焦时探测剪贴板（设置开启时）。 */
function setupClipboardDetection(): void {
  if (clipboardSetupDone) return;
  clipboardSetupDone = true;
  const win = currentWindow();
  win.on("focusChange", ({ focused }) => {
    if (focused) void refreshClipboardDetection();
  });
  setTimeout(() => void refreshClipboardDetection(), 0);
}

function setupPopoutHandling(): void {
  effect(() => {
    const request = popoutRequest();
    if (!request) return;
    // 窗口打开会写窗口列表信号，放到 effect 外执行避免在追踪阶段写信号。
    const timer = setTimeout(() => {
      if (popoutRequest() === request) popoutRequest.set(null);
      openPopoutWindow(request);
    }, 0);
    return () => clearTimeout(timer);
  });
}

let launchHandled = false;

function setupLaunchHandling(): void {
  Application.on("secondInstance", (launch) => {
    // 第二实例 / 再次打开：把主窗口带到前台，再载入参数中的文件。
    const win = currentWindow();
    win.show();
    win.focus();
    void handleLaunch(launch);
  });
  Application.on("reopen", () => {
    const win = currentWindow();
    win.show();
    win.focus();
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

  const flushWorkspaces = async (): Promise<void> => {
    await Promise.all([
      flushEditorWorkspace().catch(() => {}),
      flushMarkdownWorkspace().catch(() => {}),
    ]);
  };
  let closing = false;

  const saveNow = (): Promise<void> => {
    const state = win.state();
    if (!state) return Promise.resolve();
    const scale = state.scaleFactor || 1;
    return api
      .request("platform.save_window_state", {
        width: state.contentBounds.size.width * scale,
        height: state.contentBounds.size.height * scale,
        x: state.bounds.origin.x * scale,
        y: state.bounds.origin.y * scale,
        maximized: state.mode === "maximized",
        fullscreen: state.mode === "fullScreen",
      })
      .then(() => {})
      .catch(() => {});
  };
  const scheduleSave = (): void => {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => {
      saveTimer = null;
      void saveNow();
    }, 250);
  };

  effect(() => {
    const state = win.state();
    if (!state || restored) return;
    restored = true;
    const sizeEnv = /^(\d+)x(\d+)$/i.exec(api.env("QRAFT_NSH_WINDOW_SIZE").trim());
    if (sizeEnv) {
      // 视觉矩阵 / 截图脚本固定窗口尺寸：跳过持久化窗口态，保证宽窄两档可复现。
      win.setBounds({
        size: { width: Number(sizeEnv[1]), height: Number(sizeEnv[2]) },
        animated: false,
      });
      return;
    }
    const saved = api.boot().windowState;
    if (!saved) return;
    const scale = state.scaleFactor || 1;
    const savedWidth = Number.isFinite(saved.width) ? saved.width : 1200;
    const savedHeight = Number.isFinite(saved.height) ? saved.height : 800;
    const width = Math.max(720, savedWidth / scale);
    const height = Math.max(480, savedHeight / scale);
    const rawX = saved.prev_x ?? saved.x;
    const rawY = saved.prev_y ?? saved.y;
    const frame: {
      origin?: { x?: number; y?: number };
      size: { width: number; height: number };
      animated: boolean;
    } = { size: { width, height }, animated: false };
    if (rawX !== null || rawY !== null) {
      // 保留负坐标（多显示器在主屏左/上方）；仅过滤明显离屏的极大值。
      const x = Number.isFinite(rawX) ? (rawX as number) / scale : 0;
      const y = Number.isFinite(rawY) ? (rawY as number) / scale : 0;
      frame.origin = {
        x: Math.max(-100_000, Math.min(100_000, x)),
        y: Math.max(-100_000, Math.min(100_000, y)),
      };
    }
    setTimeout(() => {
      win.setBounds(frame);
      if (saved.fullscreen) win.setMode("fullScreen");
      else if (saved.maximized) win.setMode("maximized");
    }, 0);
  });

  win.on("boundsChange", scheduleSave);
  win.on("modeChange", scheduleSave);
  win.on("closePress", () => {
    if (closing) return;
    closing = true;
    void (async () => {
      await flushWorkspaces();
      await saveNow();
      win.close();
    })();
  });
  Application.on("quit", async () => {
    await flushWorkspaces();
    await saveNow();
  });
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
          <Text class="text-[12px] font-medium text-muted-foreground truncate">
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

function TitlebarToolMenus() {
  const tool = () =>
    shell().view === "tool" && shell().overlay === null ? shell().currentTool : null;
  const trigger = (
    label: string,
    testID: string,
    expanded: boolean,
    onPress: () => void,
  ) => (
    <View
      focusable
      role="button"
      class="h-6 px-2 flex-row items-center rounded-[5px] hover:bg-accent transition-colors focus-visible:ring-2 focus-visible:ring-ring"
      style={{ transitionDuration: motionMs(120) }}
      testID={testID}
      accessibilityLabel={label}
      accessibilityState={{ expanded }}
      accessibilityHint={pick("按 Enter 或方向键打开菜单", "Press Enter or arrow keys to open the menu")}
      onPress={onPress}
    >
      <Text class="text-[12px] text-sidebar-foreground">{label}</Text>
    </View>
  );
  const entry = (
    testID: string,
    label: string,
    onSelect: () => void,
    options?: { shortcutKey?: string; disabled?: boolean },
  ) => (
    <MenuItem
      onSelect={onSelect}
      disabled={options?.disabled ?? false}
      class="h-7 px-2 flex-row items-center gap-3 rounded-[6px] hover:bg-accent focus:bg-accent transition-colors disabled:opacity-40"
      testID={testID}
    >
      <Text class="flex-1 text-[12px] text-popover-foreground">{label}</Text>
      <If when={Boolean(options?.shortcutKey)}>
        <Text class="text-[11px] font-mono text-muted-foreground">
          {options?.shortcutKey ? (shortcutsSignal()[options.shortcutKey] ?? "") : ""}
        </Text>
      </If>
    </MenuItem>
  );
  const menuState = () => ({
    editor: editorMenuState(),
    markdown: markdownMenuState(),
  });
  const fileCanSave = () =>
    tool() === "markdown_editor"
      ? menuState().markdown.hasDoc
      : menuState().editor.canSave;
  const fileCanClose = () =>
    tool() === "markdown_editor"
      ? menuState().markdown.hasDoc
      : menuState().editor.hasDoc;
  return (
    <View
      class="h-full shrink-0 flex-row items-center gap-0.5"
      role="menubar"
      accessibilityLabel={pick("应用菜单", "Application menu")}
    >
      <If when={tool() === "text_editor" || tool() === "markdown_editor"}>
        <Menu
          open={titlebarMenu() === "file"}
          onOpenChange={({ open }) => titlebarMenu.set(open ? "file" : null)}
          trigger={trigger(
            pick("文件", "File"),
            "titlebar-menu-file",
            titlebarMenu() === "file",
            () => titlebarMenu.set(titlebarMenu() === "file" ? null : "file"),
          )}
          popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md min-w-[180px]"
          offset={4}
        >
          <View class="flex-col">
            {entry(
              "titlebar-file-new",
              pick("新建", "New"),
              () => {
                if (shell().currentTool === "markdown_editor") newMarkdownTab();
                else newEditorTab();
              },
              { shortcutKey: "new_file" },
            )}
            {entry(
              "titlebar-file-open",
              t("打开"),
              () => {
                if (shell().currentTool === "markdown_editor") void openMarkdownDialog();
                else void openEditorDialog();
              },
              { shortcutKey: "open_file" },
            )}
            {entry(
              "titlebar-file-save",
              t("保存"),
              () => {
                if (shell().currentTool === "markdown_editor") saveMarkdownActive();
                else saveEditorActive();
              },
              { shortcutKey: "save_file", disabled: !fileCanSave() },
            )}
            <If when={tool() === "markdown_editor"}>
              {entry("titlebar-file-save-as", t("另存为"), saveMarkdownAsActive, {
                shortcutKey: "save_file",
                disabled: !fileCanSave(),
              })}
            </If>
            <If when={tool() === "text_editor"}>
              {entry("titlebar-file-save-all", pick("全部保存", "Save all"), shortcutEditorSaveAll, {
                shortcutKey: "save_all",
                disabled: !menuState().editor.canSaveAll,
              })}
            </If>
            <If when={tool() === "text_editor"}>
              {entry("titlebar-file-open-folder", pick("打开文件夹", "Open folder"), () =>
                void openEditorFolderDialog(),
              )}
            </If>
            <MenuSeparator class="my-1 h-px w-full bg-border" />
            {entry(
              "titlebar-file-close",
              t("关闭"),
              () => {
                if (shell().currentTool === "markdown_editor") closeMarkdownActive();
                else shortcutEditorCloseActive();
              },
              { shortcutKey: "close_editor", disabled: !fileCanClose() },
            )}
            <If when={tool() === "text_editor"}>
              {entry("titlebar-file-close-all", pick("全部关闭", "Close all"), shortcutEditorCloseAll, {
                shortcutKey: "close_all_editors",
                disabled: !menuState().editor.hasDoc,
              })}
            </If>
          </View>
        </Menu>
      </If>
      <If when={tool() === "text_editor"}>
        <Menu
          open={titlebarMenu() === "view"}
          onOpenChange={({ open }) => titlebarMenu.set(open ? "view" : null)}
          trigger={trigger(
            pick("视图", "View"),
            "titlebar-menu-view",
            titlebarMenu() === "view",
            () => titlebarMenu.set(titlebarMenu() === "view" ? null : "view"),
          )}
          popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md min-w-[180px]"
          offset={4}
        >
          <View class="flex-col">
            {entry("titlebar-view-sidebar", pick("切换侧栏", "Toggle sidebar"), shortcutEditorToggleSidebar, {
              shortcutKey: "toggle_editor_sidebar",
            })}
          </View>
        </Menu>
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
      <TitlebarToolMenus />
      <View class="flex-1 min-w-0 h-full flex-row items-center justify-center overflow-hidden">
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
      accessibilityLiveRegion="polite"
      testID="toast-layer"
    >
      <Each of={shell().toasts} key={(item) => item.id}>
        {(item) => (
          <View
            class="min-h-11 max-w-[380px] px-4 py-2 flex-row items-center gap-2 rounded-[14px] border border-border bg-popover shadow-lg"
            onPress={() => dismissToast(item().id)}
            role="status"
            accessibilityLabel={item().message}
          >
            <Icon name={toastVisual(item().kind).icon} size={16} color={toastVisual(item().kind).color} />
            <Text class="flex-1 min-w-0 text-[12px] text-foreground">{item().message}</Text>
            <Icon name="x" size={14} />
          </View>
        )}
      </Each>
    </View>
  );
}
