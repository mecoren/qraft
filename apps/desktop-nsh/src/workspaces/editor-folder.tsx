//! 编辑器左栏「文件夹」树：懒加载目录、展开状态持久化与新建/重命名/删除/定位/复制路径。

import { Text, View, effect, signal } from "nsh";
import { ContextMenu, MenuItem, MenuSeparator } from "nsh/base";

import * as api from "../api";
import { pick, t } from "../i18n";
import { copyText } from "../tool-session";
import { Btn, Icon, SmallField } from "../ui";

interface DirEntry {
  name: string;
  path: string;
  isDir: boolean;
}

interface TreeRow extends DirEntry {
  depth: number;
  root: boolean;
  expanded: boolean;
}

interface FolderPrompt {
  kind: "newFile" | "newDir" | "rename";
  parent: string;
  target?: string;
  value: string;
}

const dirCache = signal<Record<string, DirEntry[]>>({});
const folderPrompt = signal<FolderPrompt | null>(null);
const deleteConfirm = signal<{ path: string; name: string } | null>(null);
const folderError = signal<string | null>(null);
const folderCollapsed = signal(false);

function errText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

function dirname(path: string): string {
  const index = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return index <= 0 ? path : path.slice(0, index);
}

function joinPath(parent: string, name: string): string {
  return `${parent.replace(/[\\/]+$/, "")}/${name}`;
}

function basename(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}

async function refreshDir(path: string): Promise<void> {
  try {
    const entries = await api.request<DirEntry[]>("files.read_dir", { path });
    dirCache.set({ ...dirCache(), [path]: entries });
    folderError.set(null);
  } catch (error) {
    folderError.set(errText(error));
  }
}

function flattenTree(
  folders: string[],
  expandedDirs: string[],
  cache: Record<string, DirEntry[]>,
): TreeRow[] {
  const out: TreeRow[] = [];
  const walk = (entry: DirEntry, depth: number, root: boolean): void => {
    const expanded = entry.isDir && expandedDirs.includes(entry.path);
    out.push({ ...entry, depth, root, expanded });
    if (isExpanded(entry)) {
      for (const child of cache[entry.path] ?? []) {
        walk(child, depth + 1, false);
      }
    }
  };
  const isExpanded = (entry: DirEntry) => entry.isDir && expandedDirs.includes(entry.path);
  for (const rootPath of folders) {
    walk({ path: rootPath, name: basename(rootPath), isDir: true }, 0, true);
  }
  return out;
}

/** 左栏文件夹树分组：根列表 + 懒加载子项 + 右键文件操作。 */
export function FolderTreeSection(props: {
  folders: string[];
  expandedDirs: string[];
  onAddFolder: (path: string) => void;
  onRemoveFolder: (path: string) => void;
  onToggleDir: (path: string, expanded: boolean) => void;
  onOpenFile: (path: string) => void;
  onPathRenamed: (oldPath: string, newPath: string) => void;
  onPathDeleted: (path: string) => void;
}) {
  effect(() => {
    const roots = props.folders;
    const expanded = props.expandedDirs;
    const cache = dirCache();
    for (const root of roots) {
      if (!(root in cache)) void refreshDir(root);
    }
    for (const dir of expanded) {
      if (!(dir in cache)) void refreshDir(dir);
    }
  });
  const rows = () => flattenTree(props.folders, props.expandedDirs, dirCache());
  const pickFolder = async (): Promise<void> => {
    try {
      const path = await api.request<string | null>("files.pick_folder", {
        title: pick("选择文件夹", "Choose folder"),
      });
      if (path) props.onAddFolder(path);
    } catch (error) {
      folderError.set(errText(error));
    }
  };
  const beginPrompt = (
    kind: FolderPrompt["kind"],
    parent: string,
    target?: string,
    value = "",
  ): void => {
    deleteConfirm.set(null);
    folderPrompt.set({ kind, parent, target, value });
    folderError.set(null);
  };
  const confirmPrompt = async (): Promise<void> => {
    const prompt = folderPrompt();
    if (!prompt) return;
    const value = prompt.value.trim();
    if (value === "") return;
    try {
      if (prompt.kind === "rename" && prompt.target) {
        const oldPath = prompt.target;
        const newPath = await api.request<string>("files.rename_entry", {
          path: oldPath,
          newName: value,
        });
        folderPrompt.set(null);
        folderError.set(null);
        props.onPathRenamed(oldPath, newPath);
        dirCache.set({});
      } else {
        const fullPath = joinPath(prompt.parent, value);
        await api.request("files.create_entry", {
          path: fullPath,
          kind: prompt.kind === "newDir" ? "dir" : "file",
        });
        folderPrompt.set(null);
        folderError.set(null);
        await refreshDir(prompt.parent);
      }
    } catch (error) {
      folderError.set(errText(error));
    }
  };
  const confirmDelete = async (): Promise<void> => {
    const target = deleteConfirm();
    if (!target) return;
    try {
      await api.request("files.delete_entry", { path: target.path });
      deleteConfirm.set(null);
      folderError.set(null);
      props.onPathDeleted(target.path);
      const cache: Record<string, DirEntry[]> = {};
      for (const key of Object.keys(dirCache())) {
        if (
          key !== target.path &&
          !key.startsWith(`${target.path}/`) &&
          !key.startsWith(`${target.path}\\`)
        ) {
          cache[key] = dirCache()[key] ?? [];
        }
      }
      dirCache.set(cache);
      await refreshDir(dirname(target.path));
    } catch (error) {
      folderError.set(errText(error));
    }
  };
  return (
    <View class="w-full flex-col" testID="editor-folder-section">
      <View class="w-full h-7 flex-row items-center gap-1 px-1.5 border-b border-input">
        <Btn
          variant="action"
          onPress={() => folderCollapsed.set(!folderCollapsed())}
          class="h-[22px] px-1"
          testID="editor-folder-toggle"
          accessibilityLabel={
            folderCollapsed()
              ? pick("展开文件夹", "Expand folders")
              : pick("折叠文件夹", "Collapse folders")
          }
        >
          <Icon name={folderCollapsed() ? "chevron-right" : "chevron-down"} size={11} />
        </Btn>
        <Icon name="folder" size={12} color="muted-foreground" />
        <Text class="flex-1 text-[12px] font-medium text-muted-foreground">
          {pick("文件夹", "Folders")}
        </Text>
        <Btn
          variant="action"
          onPress={() => void pickFolder()}
          class="h-[22px] px-1.5"
          testID="editor-folder-open"
        >
          <Icon name="folder-plus" size={11} />
          <Text class="text-[11px] text-muted-foreground">{pick("打开", "Open")}</Text>
        </Btn>
      </View>
      <If when={!folderCollapsed()}>
      <If when={folderError() !== null}>
        <View class="w-full px-2 py-1" testID="editor-folder-error">
          <Text class="text-[11px] text-destructive">{folderError() ?? ""}</Text>
        </View>
      </If>
      <If when={folderPrompt() !== null}>
        <View class="w-full flex-row items-center gap-1 px-1.5 py-1">
          <SmallField
            value={folderPrompt()?.value ?? ""}
            onChange={(value) => {
              const current = folderPrompt();
              if (current) folderPrompt.set({ ...current, value });
            }}
            onSubmit={() => void confirmPrompt()}
            placeholder={
              folderPrompt()?.kind === "rename"
                ? pick("新名称", "New name")
                : folderPrompt()?.kind === "newDir"
                  ? pick("文件夹名称", "Folder name")
                  : pick("文件名", "File name")
            }
            class="flex-1"
            testID="editor-folder-prompt"
          />
          <Btn
            variant="primary"
            onPress={() => void confirmPrompt()}
            class="h-7 px-2"
            testID="editor-folder-prompt-confirm"
          >
            <Text class="text-[11px] text-primary-foreground">{t("确定")}</Text>
          </Btn>
          <Btn
            variant="ghost"
            onPress={() => folderPrompt.set(null)}
            class="h-7 px-2"
            testID="editor-folder-prompt-cancel"
          >
            <Text class="text-[11px] text-foreground">{t("取消")}</Text>
          </Btn>
        </View>
      </If>
      <If when={deleteConfirm() !== null}>
        <View class="w-full flex-row items-center gap-1 px-1.5 py-1" testID="editor-folder-delete-bar">
          <Text class="flex-1 min-w-0 text-[11px] text-destructive truncate">
            {pick(
              `确认删除 ${deleteConfirm()?.name ?? ""}？`,
              `Delete ${deleteConfirm()?.name ?? ""}?`,
            )}
          </Text>
          <Btn
            variant="danger"
            onPress={() => void confirmDelete()}
            class="h-7 px-2"
            testID="editor-folder-delete-confirm"
          >
            <Text class="text-[11px] text-destructive">{pick("删除", "Delete")}</Text>
          </Btn>
          <Btn
            variant="ghost"
            onPress={() => deleteConfirm.set(null)}
            class="h-7 px-2"
            testID="editor-folder-delete-cancel"
          >
            <Text class="text-[11px] text-foreground">{t("取消")}</Text>
          </Btn>
        </View>
      </If>
      <If
        when={rows().length > 0}
        else={
          <Text class="text-[11px] text-muted-foreground px-2 py-1.5">
            {pick("尚未打开文件夹", "No folder opened")}
          </Text>
        }
      >
        <View class="w-full flex-col gap-px p-1">
          <Each of={rows()} key={(row) => row.path}>
            {(row) => {
              const current = row();
              return (
                <ContextMenu
                  trigger={
                    <View
                      class="w-full h-7 flex-row items-center gap-1 rounded-[5px] hover:bg-accent"
                      style={{ paddingLeft: 4 + current.depth * 12, paddingRight: 4 }}
                      onPress={() => {
                        if (current.isDir) props.onToggleDir(current.path, !current.expanded);
                        else props.onOpenFile(current.path);
                      }}
                      testID={`editor-folder-node-${current.name}`}
                      accessibilityLabel={current.name}
                    >
                      <If when={current.isDir}>
                        <Icon
                          name={current.expanded ? "chevron-down" : "chevron-right"}
                          size={11}
                          color="muted-foreground"
                        />
                      </If>
                      <If when={!current.isDir}>
                        <View class="w-[11px]" />
                      </If>
                      <Icon
                        name={current.isDir ? (current.expanded ? "folder-open" : "folder") : "file"}
                        size={12}
                        color="muted-foreground"
                      />
                      <Text class="flex-1 min-w-0 text-[12px] text-foreground truncate">
                        {current.name}
                      </Text>
                      <If when={current.root}>
                        <Btn
                          variant="action"
                          onPress={() => props.onRemoveFolder(current.path)}
                          class="h-[20px] px-1"
                          testID={`editor-folder-remove-${current.name}`}
                          accessibilityLabel={pick("关闭文件夹", "Close folder")}
                        >
                          <Icon name="x" size={10} />
                        </Btn>
                      </If>
                    </View>
                  }
                  popupClass="rounded-[10px] border border-border bg-popover p-1 shadow-md min-w-[170px]"
                >
                  <View class="flex-col">
                    <If when={current.isDir}>
                      <MenuItem
                        onSelect={() => beginPrompt("newFile", current.path)}
                        class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                        testID="editor-folder-ctx-new-file"
                      >
                        <Text class="text-[12px] text-popover-foreground">
                          {pick("新建文件", "New file")}
                        </Text>
                      </MenuItem>
                      <MenuItem
                        onSelect={() => beginPrompt("newDir", current.path)}
                        class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                        testID="editor-folder-ctx-new-dir"
                      >
                        <Text class="text-[12px] text-popover-foreground">
                          {pick("新建文件夹", "New folder")}
                        </Text>
                      </MenuItem>
                      <MenuSeparator class="my-1 h-px w-full bg-border" />
                    </If>
                    <If when={!current.root}>
                      <MenuItem
                        onSelect={() =>
                          beginPrompt("rename", dirname(current.path), current.path, current.name)
                        }
                        class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                        testID="editor-folder-ctx-rename"
                      >
                        <Text class="text-[12px] text-popover-foreground">
                          {pick("重命名", "Rename")}
                        </Text>
                      </MenuItem>
                      <MenuItem
                        onSelect={() => {
                          folderPrompt.set(null);
                          deleteConfirm.set({ path: current.path, name: current.name });
                        }}
                        class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                        testID="editor-folder-ctx-delete"
                      >
                        <Text class="text-[12px] text-popover-foreground">
                          {pick("删除", "Delete")}
                        </Text>
                      </MenuItem>
                      <MenuItem
                        onSelect={() => {
                          void api
                            .request("files.reveal_entry", { path: current.path })
                            .catch((error) => folderError.set(errText(error)));
                        }}
                        class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                        testID="editor-folder-ctx-reveal"
                      >
                        <Text class="text-[12px] text-popover-foreground">
                          {pick("在资源管理器中显示", "Reveal in Explorer")}
                        </Text>
                      </MenuItem>
                    </If>
                    <MenuItem
                      onSelect={() => void copyText(current.path)}
                      class="h-7 px-2 flex-row items-center rounded-[6px] hover:bg-accent focus:bg-accent"
                      testID="editor-folder-ctx-copy-path"
                    >
                      <Text class="text-[12px] text-popover-foreground">
                        {pick("复制路径", "Copy path")}
                      </Text>
                    </MenuItem>
                  </View>
                </ContextMenu>
              );
            }}
          </Each>
        </View>
      </If>
      </If>
    </View>
  );
}
