import { useEffect, useState, type JSX } from 'react';
import { toast, Toaster } from 'sonner';
import { I18nextProvider } from 'react-i18next';
import { getI18nInstance, t as translate } from '@/i18n';
import { ErrorBoundary } from '@/components/ErrorBoundary';
import { Sidebar } from '@/components/layout/Sidebar';
import { Titlebar } from '@/components/layout/Titlebar';
import { CommandPalette } from '@/components/CommandPalette';
import { SearchDialog } from '@/components/SearchDialog';
import { ToolPanel } from '@/components/ToolPanel';
import { ClipboardDetectBar } from '@/components/ClipboardDetectBar';
import { HistoryPanel } from '@/components/HistoryPanel';
import { SettingsDialog } from '@/components/SettingsDialog';
import { AboutDialog } from '@/components/AboutDialog';
import { WelcomePage } from '@/pages/WelcomePage';
import { ExtensionsPage } from '@/pages/ExtensionsPage';
import { useConfigStore } from '@/store/configStore';
import { useToolStateStore } from '@/store/toolStateStore';
import { useHistoryStore, type BackendHistoryEntry } from '@/store/historyStore';
import { useUiStore } from '@/store/uiStore';
import { useShortcut } from '@/hooks/useShortcut';
import { useSearchJump } from '@/hooks/useSearchJump';
import { clearInputAction, copyOutputAction, executeToolAction } from '@/lib/tool-actions';
import { readClipboardText } from '@/lib/clipboard';
import { detectClipboardTools } from '@/lib/clipboard-detect';
import { listen, CommandError } from '@/lib/ipc';
import { formatBytes } from '@/lib/file-utils';
import { startShellPrefsSync } from '@/lib/shell-prefs-sync';
import { cn } from '@/lib/utils';
import {
  isMarkdownPath,
  isPdfPath,
  isOfficePath,
  isDropInsideEditorBox,
  isDropInsideToolBox,
  MEDIA_DROP_TOOL_IDS,
} from '@/lib/open-file-routing';
import {
  forceOpenFile,
  pullPendingOpenFiles,
  type OpenFileEventPayload,
  type OpenFileResult,
  type OpenFileUnsupportedPayload,
} from '@/tools/code-editor-workspace/fileOps';
import { fileNameFromPath } from '@/tools/code-editor-workspace/languageMap';
import { useEditorWorkspaceStore } from '@/tools/code-editor-workspace/useEditorWorkspaceStore';
import { useMdEditorDocsStore } from '@/tools/markdownEditorDocsStore';
import { migrateMarkdownToolId } from '@/tools/markdown-editor/migrate-tool-id';
import { usePdfDocsStore } from '@/tools/pdf/pdfDocsStore';
import { readPdfFile } from '@/tools/pdf/pdfOps';
import { useOfficeDocsStore } from '@/tools/office/officeDocsStore';
import { readOfficeFile } from '@/tools/office/officeOps';
import { getPopoutToolIdFromLabel, rehydrateToolStateFromPopout } from '@/lib/popout-sync';
import {
  cycleNamingCaseShortcutHandler,
  toggleCaseShortcutHandler,
} from '@/tools/code-editor-workspace/namingCaseCommand';
import { DEFAULT_TOOL_ID } from '@/lib/tool-catalog';

import type {
  ConfigChangedPayload,
  ToolProgressPayload,
  ToolChunkPayload,
  ToolCompletedPayload,
  ToolFailedPayload,
} from '@/types/ipc';
import type { HistoryEntry } from '@/types/history';

/**
 * 在代码编辑器工作区中打开一个本地文件:先切到编辑器工具,再打开文件 Tab。
 *
 * 这里的调用一律来自系统侧(文件关联双击 / 命令行参数 / 「用 Qraft 打开」),
 * 因此必须走 `openLocalFileFromSystem`:该入口不置位 `userTouched`,
 * 让随后挂载的编辑器 hydrate 把上次的 Tab 列表合并回来而不是整体丢弃。
 * `encoding` 为 Rust 端探测到的编码标识,打开 Tab 时一并记录(状态栏展示)。
 */
function openFileInEditor(
  path: string,
  content: string,
  encoding?: string,
  mtimeMs?: number,
): void {
  useUiStore.getState().openTool(DEFAULT_TOOL_ID);
  useEditorWorkspaceStore.getState().openLocalFileFromSystem(path, content, encoding, mtimeMs);
}
/**
 * 以 Markdown 编辑器打开 .md 文档:切换到 markdown_editor 工具,
 * 并把内容作为新文档注入其工作区(经 openDocFromSystem:追加并激活、
 * 不置位 userTouched,hydrate 未完成时由 mergeInjectedDocs 合并保留)。
 * 所见编辑器单窗格即排版,无需旧分栏的 viewMode 切换。
 * 路径授权由 Rust 侧在读取前完成(authorize),前端无需在编辑器工作区
 * 额外建 Tab。
 * file 为磁盘载荷(拖放/文件关联/强制打开):传入时文档直接绑定路径,
 * Ctrl+S 按打开时编码写回而非被迫「另存为」。
 */
function openFileInMarkdownEditor(content: string, file?: OpenFileResult): void {
  migrateMarkdownToolId();
  useUiStore.getState().openTool('markdown_editor');
  useMdEditorDocsStore.getState().openDocFromSystem(content, file);
}

/**
 * 以大文件只读模式在编辑器工作区打开本地文件(超过整读上限的文件):
 * 切到编辑器工具后创建 largeFile Tab;行索引扫描由 EditorWorkbench 的
 * useLargeFileScan 在 Tab 激活时触发。同样不置位 userTouched(hydrate 合并)。
 */
function openLargeFileInEditor(path: string): void {
  useUiStore.getState().openTool(DEFAULT_TOOL_ID);
  useEditorWorkspaceStore.getState().openLargeFileFromSystem(path);
}

/**
 * 以 PDF 工具打开本地 .pdf 文件:切换到 pdf_editor 工具,读取字节后
 * 注入其工作区(路径授权由 Rust 侧在分流时完成)。读取失败(超限/IO)
 * 经 toast 提示,不回退编辑器(PDF 无法以文本编辑)。
 */
function openFileInPdfEditor(path: string): void {
  useUiStore.getState().openTool('pdf_editor');
  void readPdfFile(path)
    .then((file) => {
      usePdfDocsStore.getState().openPdfFromSystem({
        path: file.path,
        base64: file.base64,
        size: file.size,
      });
    })
    .catch((e: unknown) => {
      // 超出 PDF 大小上限(fs_read_pdf 的 FileTooLarge,details 形如 {size, max}):
      // 本地化提示具体大小与上限;details 缺失或其余失败时展示后端原始消息
      if (e instanceof CommandError && e.code === 'ERR_FILE_TOO_LARGE') {
        const detail = e.details as { size?: number; max?: number } | undefined;
        if (typeof detail?.size === 'number' && typeof detail?.max === 'number') {
          toast.error(
            translate('tools.pdf_editor.err_file_too_large', {
              size: formatBytes(detail.size),
              max: formatBytes(detail.max),
            }),
          );
          return;
        }
      }
      toast.error(
        translate('tools.pdf_editor.open_failed', {
          message: e instanceof Error ? e.message : String(e),
        }),
      );
    });
}

/**
 * 以 Office 工具打开本地 Office 文档(docx/xlsx/pptx 及 WPS 旧格式
 * doc/xls/ppt):切换到 office_editor 工具,读取字节后注入其工作区
 * (路径授权由 Rust 侧在分流时完成)。读取失败(超限/IO)经 toast 提示,
 * 不回退编辑器(Office 文档无法以文本编辑)。
 */
function openFileInOfficeEditor(path: string): void {
  useUiStore.getState().openTool('office_editor');
  void readOfficeFile(path)
    .then((file) => {
      useOfficeDocsStore.getState().openOfficeFromSystem({
        path: file.path,
        base64: file.base64,
        size: file.size,
      });
    })
    .catch((e: unknown) => {
      // 超出 Office 大小上限(fs_read_office 的 FileTooLarge,details 形如
      // {size, max}):本地化提示具体大小与上限;其余失败展示原始消息
      if (e instanceof CommandError && e.code === 'ERR_FILE_TOO_LARGE') {
        const detail = e.details as { size?: number; max?: number } | undefined;
        if (typeof detail?.size === 'number' && typeof detail?.max === 'number') {
          toast.error(
            translate('tools.office_editor.err_file_too_large', {
              size: formatBytes(detail.size),
              max: formatBytes(detail.max),
            }),
          );
          return;
        }
      }
      toast.error(
        translate('tools.office_editor.open_failed', {
          message: e instanceof Error ? e.message : String(e),
        }),
      );
    });
}

/**
 * 二进制文件编辑器提示路径(「无法在编辑器中打开」toast + 「仍要打开」动作)。
 * 供 `unsupported` 载荷与「拖 PDF 落入 Monaco 编辑框」的例外回退共用:
 * 点击「仍要打开」经 fs_read_text_file_encoded 的 force 参数按探测编码
 * 有损解码打开(Open Anyway),成功后按扩展名二次分流(md/pdf/编辑器)。
 */
function showBinaryUnsupportedToast(path: string): void {
  toast.warning(
    translate('chrome.toast.open_binary_unsupported', { name: fileNameFromPath(path) }),
    {
      duration: 10_000,
      action: {
        label: translate('tools.text_editor.open_anyway'),
        onClick: () => {
          void forceOpenFile(path)
            .then((r) => {
              // 强制打开成功后与正常打开同一分流:.md 进 Markdown 编辑器,
              // .pdf 进 PDF 工具,.docx/.xlsx/.pptx 等 Office 文档进 Office 工具,
              // 其余进编辑器
              if (isMarkdownPath(r.path)) openFileInMarkdownEditor(r.content, r);
              else if (isPdfPath(r.path)) openFileInPdfEditor(r.path);
              else if (isOfficePath(r.path)) openFileInOfficeEditor(r.path);
              else openFileInEditor(r.path, r.content, r.encoding, r.mtimeMs);
            })
            .catch(() => {
              // 强制打开失败(读取错误/超大):静默,后端已有对应提示渠道
            });
        },
      },
    },
  );
}

/**
 * 拖放落点元素查询(从 Rust 传来的 CSS 像素坐标换 DOM 命中)。
 * jsdom 等无坐标命中能力的环境返回 null → 视为落点不在编辑框内。
 */
function resolveDropElement(x: number, y: number): Element | null {
  return typeof document !== 'undefined' && typeof document.elementFromPoint === 'function'
    ? document.elementFromPoint(x, y)
    : null;
}

export function App(): JSX.Element {
  const view = useUiStore((s) => s.view);
  const setView = useUiStore((s) => s.setView);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);

  const loadConfig = useConfigStore((s) => s.loadConfig);
  const config = useConfigStore((s) => s.config);
  const shellPrefsReady = config !== null;
  const applyConfigChanged = useConfigStore((s) => s.applyConfigChanged);
  const loadTools = useToolStateStore((s) => s.loadTools);
  const currentToolId = useToolStateStore((s) => s.currentToolId);
  const applyToolProgress = useToolStateStore((s) => s.applyToolProgress);
  const applyToolChunk = useToolStateStore((s) => s.applyToolChunk);
  const applyToolCompleted = useToolStateStore((s) => s.applyToolCompleted);
  const applyToolFailed = useToolStateStore((s) => s.applyToolFailed);
  const loadHistory = useHistoryStore((s) => s.loadHistory);
  const applyHistoryAdded = useHistoryStore((s) => s.applyHistoryAdded);

  // 启动一次性加载
  useEffect(() => {
    void loadConfig();
    void loadTools();
    void loadHistory();
  }, [loadConfig, loadTools, loadHistory]);

  // config 就绪后启动双壳偏好双向同步；只在「未就绪 → 就绪」时启动，
  // 避免每次 config 字段更新都重建订阅。
  useEffect(() => {
    if (!shellPrefsReady) return;
    return startShellPrefsSync();
  }, [shellPrefsReady]);

  // 订阅全局事件:配置变更、历史新增、流式工具事件、文件打开
  useEffect(() => {
    const unlisteners: Array<() => void> = [];
    void (async () => {
      unlisteners.push(
        await listen<ConfigChangedPayload>('config_changed', (p) => applyConfigChanged(p)),
      );
      // 后端在历史落库成功后广播 history_added;payload 为 snake_case 简化结构,
      // 由 store 内 normalizeHistoryEntry 统一适配(lib/ipc 的 listen 已解包事件对象)
      unlisteners.push(
        await listen<HistoryEntry | BackendHistoryEntry>('history_added', (payload) =>
          applyHistoryAdded(payload),
        ),
      );
      unlisteners.push(
        await listen<ToolProgressPayload>('tool_progress', (p) => applyToolProgress(p)),
      );
      unlisteners.push(await listen<ToolChunkPayload>('tool_chunk', (p) => applyToolChunk(p)));
      unlisteners.push(
        await listen<ToolCompletedPayload>('tool_completed', (p) => applyToolCompleted(p)),
      );
      unlisteners.push(
        await listen<ToolFailedPayload>('tool_failed', (p) => {
          applyToolFailed(p);
          // 事件回调内即时取词(全局 translate),不随组件渲染生命周期固化
          toast.error(translate('chrome.toast.tool_failed', { message: p.error.message }));
        }),
      );
      // 通过文件关联/命令行/拖放「用 Qraft 打开」的文件:实时在编辑器工作区打开。
      // .md 文件例外:自动切到 Markdown 编辑器打开(目标体验对齐 Typora);
      // .pdf 文件同理:自动切到 PDF 工具打开(渲染 + 表单 + 叠加编辑);
      // .docx/.xlsx/.pptx 等 Office 文档(含 WPS 旧格式 doc/xls/ppt)同理:
      // 自动切到 Office 工具打开(渲染 + 表格编辑;旧格式展示转换指引)。
      // 拖放且落点在文本编辑器的编辑框(Monaco)内时不分流 —— 用户意图是
      // 直接编辑该文件,维持原有的编辑器 Tab 打开路径(.pdf / Office 为二进制,
      // 编辑框内的例外不适用 —— 仍走专用工具,二进制无法以文本打开)。
      unlisteners.push(
        await listen<OpenFileEventPayload>('app:open-file', (p) => {
          if (!p?.path) return;
          // 落点在媒体摄入工具工作区内:不抢跳编辑器/Markdown,由工具自身的
          // HTML5 拖放摄入接管(同源触发;类型不符时工具内 toast 反馈)
          if (isDropInsideToolBox(p.dropPosition, resolveDropElement, ...MEDIA_DROP_TOOL_IDS)) {
            return;
          }
          const dropInsideEditor = isDropInsideEditorBox(p.dropPosition, resolveDropElement);
          if (isMarkdownPath(p.path) && !dropInsideEditor) {
            openFileInMarkdownEditor(p.content, p);
            return;
          }
          openFileInEditor(p.path, p.content, p.encoding, p.mtimeMs);
        }),
      );
      // 拖放/打开的文件无法直接作为文本打开:按载荷分流提示(参考 VS Code)
      // - unsupported(二进制):提示 + 「仍要打开」动作(见模块级
      //   showBinaryUnsupportedToast;点击经 fs_read_text_file_encoded 的
      //   force 参数按探测编码有损解码打开,Open Anyway)
      // - too-large:超过编辑器整读上限 → 切换大文件只读查看模式
      //   (fs_large_file_info 流式打开,非错误)
      // - pdf:切到 PDF 工具打开(渲染 + 表单 + 叠加编辑;Rust 侧已授权路径);
      //   例外——拖放落点命中 Monaco 编辑框时豁免分流(isDropInsideEditorBox,
      //   与 .md 同口径),回退到编辑器的二进制提示路径(toast + 「仍要打开」)
      // - office:切到 Office 工具打开(docx/xlsx/pptx 渲染 + 编辑,旧格式
      //   doc/xls/ppt 展示转换指引;Rust 侧已授权路径);例外同 pdf 口径
      // - error:路径非法等其他原因,展示消息
      unlisteners.push(
        await listen<OpenFileUnsupportedPayload>('app:open-file-unsupported', (p) => {
          if (!p) return;
          if (p.kind === 'unsupported' && p.path) {
            // 落点在媒体摄入工具工作区内:静默,摄入由工具自身的 HTML5 拖放
            // 处理完成(同源触发);二进制提示的「仍要打开」在此无意义
            if (isDropInsideToolBox(p.dropPosition, resolveDropElement, ...MEDIA_DROP_TOOL_IDS)) {
              return;
            }
            showBinaryUnsupportedToast(p.path);
          } else if (p.kind === 'pdf' && p.path) {
            // 「直接拖入文本编辑器编辑框」例外:落点命中 Monaco 编辑区时不进
            // PDF 工具,回退编辑器对二进制文件的既有提示路径(toast + 仍要打开)
            if (isDropInsideEditorBox(p.dropPosition, resolveDropElement)) {
              showBinaryUnsupportedToast(p.path);
            } else {
              openFileInPdfEditor(p.path);
            }
          } else if (p.kind === 'office' && p.path) {
            // Office 分流同 PDF 例外口径:落点命中 Monaco 编辑区时不进
            // Office 工具,回退编辑器的二进制提示路径(Office 文档同为二进制)
            if (isDropInsideEditorBox(p.dropPosition, resolveDropElement)) {
              showBinaryUnsupportedToast(p.path);
            } else {
              openFileInOfficeEditor(p.path);
            }
          } else if (p.kind === 'too-large' && p.path) {
            // 大文件:切换编辑器工具并以只读模式打开(索引扫描由 Workbench 触发)
            openLargeFileInEditor(p.path);
          } else if (p.message) {
            toast.warning(translate('chrome.toast.open_binary_unsupported', { name: p.message }));
          }
        }),
      );
      // 弹窗关闭后回写:主窗口把弹窗写入的持久化状态重新水合进内存 store,
      // 快照式模型下让弹窗中的最后编辑在主窗口可见(Rust 在 popout 销毁时广播该事件)
      unlisteners.push(
        await listen<string>('app:popout-closed', (label) => {
          const toolId = getPopoutToolIdFromLabel(label);
          if (toolId) void rehydrateToolStateFromPopout(toolId);
        }),
      );
    })();
    return () => {
      for (const u of unlisteners) u();
    };
  }, [
    applyConfigChanged,
    applyHistoryAdded,
    applyToolProgress,
    applyToolChunk,
    applyToolCompleted,
    applyToolFailed,
  ]);

  // 初始化兜底:拉取「打开文件」待处理队列。
  // 若应用在 webview 就绪前就收到打开文件请求,`app:open-file` /
  // `app:open-file-unsupported` 事件可能丢失,这里从 Rust 端队列补齐:
  // - File 项 → 常规打开(.md 走 Markdown 编辑器,同事件路径的分流规则)
  // - TooLarge 项 → 大文件只读查看模式
  // - Pdf 项 → PDF 工具打开(同事件路径分流)
  // - Office 项 → Office 工具打开(同事件路径分流)
  useEffect(() => {
    if (!('__TAURI_INTERNALS__' in window)) return;
    let cancelled = false;
    void (async () => {
      try {
        const items = await pullPendingOpenFiles();
        if (cancelled) return;
        for (const item of items) {
          if (item?.kind === 'file' && item.path) {
            if (isMarkdownPath(item.path)) {
              openFileInMarkdownEditor(item.content, {
                path: item.path,
                content: item.content,
                encoding: item.encoding,
                mtimeMs: item.mtimeMs,
              });
            } else {
              openFileInEditor(item.path, item.content, item.encoding, item.mtimeMs);
            }
          } else if (item?.kind === 'tooLarge' && item.path) {
            openLargeFileInEditor(item.path);
          } else if (item?.kind === 'pdf' && item.path) {
            // 与事件路径同一例外口径:落点命中 Monaco 编辑框 → 编辑器二进制提示
            // (启动兜底阶段界面多未挂载,elementFromPoint 通常命中不了,自然走 PDF 分流)
            if (isDropInsideEditorBox(item.dropPosition, resolveDropElement)) {
              showBinaryUnsupportedToast(item.path);
            } else {
              openFileInPdfEditor(item.path);
            }
          } else if (item?.kind === 'office' && item.path) {
            // Office 文档与 PDF 同一例外口径(启动兜底阶段同上,自然走 Office 分流)
            if (isDropInsideEditorBox(item.dropPosition, resolveDropElement)) {
              showBinaryUnsupportedToast(item.path);
            } else {
              openFileInOfficeEditor(item.path);
            }
          }
        }
      } catch {
        // 拉取失败静默处理:事件通道仍可能已送达,避免启动阻塞
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  // —— Smart Detection(opt-in):窗口聚焦时本地探测剪贴板,结果进命令面板与提示条 ——
  // 安全不变量:smartDetectionEnabled 默认 false,关闭态全链路零剪贴板读取;
  // 仅桌面壳内生效(web 预览无 __TAURI_INTERNALS__ 时短路),探测纯本地、零网络。
  const smartDetectionEnabled = useUiStore((s) => s.smartDetectionEnabled);
  useEffect(() => {
    if (!smartDetectionEnabled || !('__TAURI_INTERNALS__' in window)) return;
    let cancelled = false;
    const detect = (): void => {
      void readClipboardText().then((raw) => {
        if (cancelled) return;
        // 原文一并存入:提示条一键跳转时预填目标工具
        useUiStore.getState().setDetectedTools(detectClipboardTools(raw ?? ''), raw ?? '');
      });
    };
    detect();
    window.addEventListener('focus', detect);
    return () => {
      cancelled = true;
      window.removeEventListener('focus', detect);
    };
  }, [smartDetectionEnabled]);

  // —— 全局快捷键(导航类) ——
  // 工具操作类(execute/clear/copy)经 lib/tool-actions 注册表触达当前激活工具,
  // 由各工具经 useToolShortcutActions 注册(search 仍待与 Monaco 冲突方案,保持 pending)。
  // 切换字符命名风格:作用于当前激活的编辑器实例(编辑器工具打开时生效)。
  useShortcut('cycle_naming_case', () => cycleNamingCaseShortcutHandler(), []);
  useShortcut('toggle_case', () => toggleCaseShortcutHandler(), []);
  useShortcut('execute_tool', () => executeToolAction(), []);
  useShortcut('clear_input', () => clearInputAction(), []);
  useShortcut('copy_output', () => copyOutputAction(), []);
  useShortcut('open_command_palette', () => setPaletteOpen((v) => !v), []);
  useShortcut('toggle_sidebar', () => useUiStore.getState().toggleSidebar(), []);
  useShortcut('toggle_settings', () => setView('settings'), [setView]);
  useShortcut('switch_tool', () => setPaletteOpen(true), []);
  useShortcut('open_history', () => setView('history'), [setView]);
  // 全局搜索:Ctrl+Shift+F 打开搜索面板
  useShortcut('global_search', () => setSearchOpen(true), []);
  // 搜索跳转:订阅 searchStore 的目标,切换视图/打开工具并定位高亮
  useSearchJump();
  // Esc 关闭当前打开的面板:全局搜索 > 命令面板 > 设置/关于弹窗 > 历史/扩展页 > 回到工具/欢迎页。
  // 无面板可关且焦点在 Monaco(编辑器/查找部件)内时返回 false 放行事件,
  // 让编辑器原生行为生效(如 Esc 关闭 Ctrl+F 查找部件)。
  useShortcut(
    'close_panel',
    (e) => {
      if (searchOpen) {
        setSearchOpen(false);
      } else if (paletteOpen) {
        setPaletteOpen(false);
      } else if (view === 'settings' || view === 'about') {
        setView(currentToolId ? 'tool' : 'welcome');
      } else if (view === 'history' || view === 'extensions') {
        setView(currentToolId ? 'tool' : 'welcome');
      } else if (e.target instanceof Element && e.target.closest('.monaco-editor')) {
        return false;
      }
    },
    [searchOpen, paletteOpen, view, currentToolId, setView],
  );

  const handleSelectHistory = (entry: HistoryEntry) => {
    useUiStore.getState().openTool(entry.toolId);
  };

  return (
    <I18nextProvider i18n={getI18nInstance()}>
      <ErrorBoundary>
        {/* 顶层:flex-col 让 Titlebar 固定顶部,下方为侧栏 + 主区水平布局
         * h-screen 撑满视口;overflow-hidden 防止 Mica 透明时溢出滚动 */}
        <div className="flex h-screen w-screen flex-col overflow-hidden">
          <Titlebar />
          <div className="flex min-h-0 flex-1">
            <Sidebar />
            <main className="flex min-w-0 flex-1 flex-col bg-background-layer">
              {/* Smart Detection 提示条:命中时占据主区顶部一行(所有视图共用),
               * 关闭按钮置 detectDismissed,下次窗口聚焦重新探测时重置 */}
              <ClipboardDetectBar />
              {/* settings 以弹窗形式悬浮展示,底层仍显示当前页。
               * 各页面常驻挂载,用 display:none 切换显隐:组件不卸载,DOM 与本地 state 保留,
               * 因此切换页面再回来时,工具输入/输出数据与滚动位置均不丢失。
               * 欢迎页激活条件:view=welcome,或 tool 视图下尚未选中工具 */}
              <div
                className={cn(
                  'min-h-0 flex-1',
                  !(view === 'welcome' || (view === 'tool' && !currentToolId)) && 'hidden',
                )}
              >
                <WelcomePage />
              </div>
              <div
                className={cn('min-h-0 flex-1', !(view === 'tool' && currentToolId) && 'hidden')}
              >
                <ToolPanel toolId={currentToolId ?? ''} />
              </div>
              <div className={cn('min-h-0 flex-1', view !== 'extensions' && 'hidden')}>
                <ExtensionsPage />
              </div>
              <div className={cn('min-h-0 flex-1', view !== 'history' && 'hidden')}>
                <HistoryPanel onSelect={handleSelectHistory} />
              </div>
            </main>
          </div>
        </div>

        <CommandPalette
          open={paletteOpen}
          onOpenChange={setPaletteOpen}
          onOpenSettings={() => setView('settings')}
          onOpenHistory={() => setView('history')}
        />

        {/* 全局搜索弹窗:由 Ctrl+Shift+F 唤起。
         * key 让每次打开时重挂载,查询输入自动清空(避免上次输入残留) */}
        <SearchDialog key={`search-${searchOpen}`} open={searchOpen} onOpenChange={setSearchOpen} />

        {/* key 让每次打开时弹窗重挂载,initialRect() 重新按当前视口尺寸居中
         * 避免小屏→大屏窗口变化后,弹窗停留在原位置(被 resize clamp 在边缘)造成不居中。
         * 前缀避免两个弹窗的 key 在同时为 false 时冲突。 */}
        <SettingsDialog
          key={`settings-${view === 'settings'}`}
          open={view === 'settings'}
          onOpenChange={(open) => {
            if (!open) setView(currentToolId ? 'tool' : 'welcome');
          }}
        />

        {/* 关于弹窗:独立于设置,由侧边栏「关于」入口打开 */}
        <AboutDialog
          key={`about-${view === 'about'}`}
          open={view === 'about'}
          onOpenChange={(open) => {
            if (!open) setView(currentToolId ? 'tool' : 'welcome');
          }}
        />

        <Toaster position="bottom-right" />
      </ErrorBoundary>
    </I18nextProvider>
  );
}

export default App;
