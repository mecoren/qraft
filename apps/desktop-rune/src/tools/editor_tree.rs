//! 编辑器左栏「文件夹」树：多根、懒加载目录缓存。
//!
//! 移植自 `apps/desktop-gpui/src/ui/tools/text_editor/tree.rs` 的模型语义，
//! 保持相同行为（目录在展开时读一次并缓存、目录在前名称升序、单层最多 500 项、
//! 所有路径必须位于已打开的根目录内）。视图与文件操作不放在这里。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// 单个目录条目（文件或目录）。
#[derive(Debug, Clone)]
pub struct FsEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
}

/// 渲染用的一行（已展开目录的扁平投影）。
#[derive(Debug, Clone)]
pub struct TreeRow {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
    pub expanded: bool,
    pub is_root: bool,
}

/// 多根文件夹树。
#[derive(Debug, Default)]
pub struct FolderTree {
    roots: Vec<PathBuf>,
    expanded: HashSet<PathBuf>,
    cache: HashMap<PathBuf, Vec<FsEntry>>,
}

impl FolderTree {
    /// 已打开的根目录。
    #[must_use]
    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// 展开状态集合（持久化用）。
    pub fn expanded_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = self.expanded.iter().cloned().collect();
        dirs.sort();
        dirs
    }

    /// 恢复持久化的展开状态（不存在的目录忽略）。
    pub fn restore_expanded(&mut self, dirs: impl IntoIterator<Item = PathBuf>) {
        for dir in dirs {
            if dir.is_dir() {
                self.expanded.insert(dir);
            }
        }
    }

    /// 添加根目录（去重、展开并预读一层）。
    pub fn add_root(&mut self, path: &Path) {
        if !path.is_dir() {
            return;
        }
        if !self.roots.iter().any(|root| root == path) {
            self.roots.push(path.to_path_buf());
        }
        self.expanded.insert(path.to_path_buf());
        self.load_dir(path);
    }

    /// 关闭根目录（已打开的 Tab 不受影响）；同时清理该子树下的展开与缓存。
    pub fn remove_root(&mut self, path: &Path) {
        self.roots.retain(|root| root != path);
        self.expanded.retain(|dir| !is_under_dir(dir, path));
        self.cache.retain(|dir, _| !is_under_dir(dir, path));
    }

    /// 根目录是否处于子路径关系（沙箱判定）。
    #[must_use]
    pub fn contains(&self, path: &Path) -> bool {
        self.roots.iter().any(|root| is_under_dir(path, root))
    }

    /// 展开/收起目录；展开时首次读取子项。
    pub fn toggle(&mut self, path: &Path) {
        if self.expanded.contains(path) {
            self.expanded.remove(path);
        } else {
            self.expanded.insert(path.to_path_buf());
            self.load_dir(path);
        }
    }

    /// 强制展开目录并读取子项（新建条目后让父目录立即可见）。
    pub fn expand(&mut self, path: &Path) {
        if path.is_dir() {
            self.expanded.insert(path.to_path_buf());
            self.load_dir(path);
        }
    }

    /// 清空目录缓存并重读所有已展开目录（树刷新）。
    pub fn refresh(&mut self) {
        self.cache.clear();
        let expanded: Vec<PathBuf> = self.expanded.iter().cloned().collect();
        for dir in expanded {
            self.load_dir(&dir);
        }
    }

    /// 清理已不存在的展开目录与缓存（删除/重命名后）。
    pub fn prune(&mut self) {
        self.expanded.retain(|dir| dir.is_dir());
        self.cache.retain(|dir, _| dir.is_dir());
    }

    /// 重命名后把根、展开集合与缓存里的路径从旧前缀迁到新前缀。
    pub fn retarget(&mut self, old: &Path, new: &Path) {
        let rebase = |path: &Path| -> Option<PathBuf> {
            if path == old {
                Some(new.to_path_buf())
            } else {
                path.strip_prefix(old)
                    .ok()
                    .map(|relative| new.join(relative))
            }
        };
        for root in &mut self.roots {
            if let Some(next) = rebase(root) {
                *root = next;
            }
        }
        let expanded: Vec<PathBuf> = self
            .expanded
            .drain()
            .map(|path| rebase(&path).unwrap_or(path))
            .collect();
        self.expanded.extend(expanded);
        let cache = std::mem::take(&mut self.cache);
        for (dir, entries) in cache {
            let next_dir = rebase(&dir).unwrap_or(dir);
            let next_entries = entries
                .into_iter()
                .map(|mut entry| {
                    if let Some(path) = rebase(&entry.path) {
                        entry.path = path;
                    }
                    entry
                })
                .collect();
            self.cache.insert(next_dir, next_entries);
        }
    }

    /// 目录内条目数（测试与空态展示用）。
    #[cfg(test)]
    #[must_use]
    pub fn entry_count(&self, dir: &Path) -> usize {
        self.cache.get(dir).map_or(0, Vec::len)
    }

    /// 读目录（目录在前、名称升序、单层最多 500 项）。
    fn load_dir(&mut self, dir: &Path) {
        let Ok(read_dir) = std::fs::read_dir(dir) else {
            self.cache.insert(dir.to_path_buf(), Vec::new());
            return;
        };
        let mut entries: Vec<FsEntry> = read_dir
            .filter_map(Result::ok)
            .take(500)
            .map(|entry| {
                let path = entry.path();
                let is_dir = path.is_dir();
                FsEntry {
                    name: entry.file_name().to_string_lossy().into_owned(),
                    path,
                    is_dir,
                }
            })
            .collect();
        entries.sort_by(|left, right| {
            right
                .is_dir
                .cmp(&left.is_dir)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });
        self.cache.insert(dir.to_path_buf(), entries);
    }

    /// 扁平投影当前可见的行（根目录 + 已展开子树）。
    #[must_use]
    pub fn visible_rows(&self) -> Vec<TreeRow> {
        let mut rows = Vec::new();
        for root in &self.roots {
            let name = root.file_name().map_or_else(
                || root.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            rows.push(TreeRow {
                path: root.clone(),
                name,
                depth: 0,
                is_dir: true,
                expanded: self.expanded.contains(root),
                is_root: true,
            });
            if self.expanded.contains(root) {
                self.collect_rows(root, 1, &mut rows);
            }
        }
        rows
    }

    fn collect_rows(&self, dir: &Path, depth: usize, rows: &mut Vec<TreeRow>) {
        let Some(entries) = self.cache.get(dir) else {
            return;
        };
        for entry in entries {
            let expanded = entry.is_dir && self.expanded.contains(&entry.path);
            rows.push(TreeRow {
                path: entry.path.clone(),
                name: entry.name.clone(),
                depth,
                is_dir: entry.is_dir,
                expanded,
                is_root: false,
            });
            if expanded {
                self.collect_rows(&entry.path, depth + 1, rows);
            }
        }
    }
}

/// 路径是否位于目录子树内（含自身）。
#[must_use]
pub fn is_under_dir(path: &Path, dir: &Path) -> bool {
    path == dir || path.starts_with(dir)
}

/// 校验单个文件名 / 目录名：拒绝空名、路径分隔符与 `.` / `..`，防止逃出根目录。
fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("ERR_EMPTY_NAME".to_string());
    }
    if name.contains(['/', '\\']) || name == "." || name == ".." || name.contains('\0') {
        return Err("ERR_INVALID_NAME".to_string());
    }
    Ok(())
}

/// 创建文件或目录；返回新路径。父目录必须在某个已打开根目录内。
pub fn create_entry(
    tree: &FolderTree,
    parent: &Path,
    name: &str,
    is_dir: bool,
) -> Result<PathBuf, String> {
    let name = name.trim();
    validate_name(name)?;
    if !tree.contains(parent) {
        return Err("ERR_OUTSIDE_ROOT".to_string());
    }
    let target = parent.join(name);
    if target.exists() {
        return Err("ERR_ALREADY_EXISTS".to_string());
    }
    let result = if is_dir {
        std::fs::create_dir(&target)
    } else {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map(|_| ())
    };
    result.map_err(|error| error.to_string())?;
    Ok(target)
}

/// 重命名文件或目录；返回新路径。
pub fn rename_entry(tree: &FolderTree, old: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    validate_name(name)?;
    let Some(parent) = old.parent() else {
        return Err("ERR_NO_PARENT".to_string());
    };
    if !tree.contains(old) {
        return Err("ERR_OUTSIDE_ROOT".to_string());
    }
    let target = parent.join(name);
    if target == old {
        return Ok(target);
    }
    if target.exists() {
        return Err("ERR_ALREADY_EXISTS".to_string());
    }
    std::fs::rename(old, &target).map_err(|error| error.to_string())?;
    Ok(target)
}

/// 删除文件或空目录；非空目录返回 `ERR_DIR_NOT_EMPTY`。
pub fn delete_entry(tree: &FolderTree, path: &Path, is_dir: bool) -> Result<(), String> {
    if !tree.contains(path) {
        return Err("ERR_OUTSIDE_ROOT".to_string());
    }
    if is_dir {
        std::fs::remove_dir(path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::DirectoryNotEmpty {
                "ERR_DIR_NOT_EMPTY".to_string()
            } else {
                error.to_string()
            }
        })
    } else {
        std::fs::remove_file(path).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("qraft-rune-tree-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("create temp root");
        root
    }

    #[test]
    fn visible_rows_sort_dirs_first() {
        let root = temp_root("sort");
        std::fs::write(root.join("b.txt"), "b").unwrap();
        std::fs::create_dir(root.join("a-dir")).unwrap();
        std::fs::write(root.join("A.txt"), "a").unwrap();

        let mut tree = FolderTree::default();
        tree.add_root(&root);
        let rows = tree.visible_rows();
        let names: Vec<&str> = rows.iter().skip(1).map(|row| row.name.as_str()).collect();
        assert_eq!(names, vec!["a-dir", "A.txt", "b.txt"]);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn toggle_loads_children_lazily() {
        let root = temp_root("toggle");
        std::fs::create_dir(root.join("sub")).unwrap();
        std::fs::write(root.join("sub").join("inner.txt"), "x").unwrap();

        let mut tree = FolderTree::default();
        tree.add_root(&root);
        assert_eq!(tree.visible_rows().len(), 2, "root + one child dir");
        assert_eq!(tree.entry_count(&root.join("sub")), 0, "not loaded yet");

        tree.toggle(&root.join("sub"));
        let rows = tree.visible_rows();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].name, "inner.txt");
        assert_eq!(rows[2].depth, 2);
        assert_eq!(tree.entry_count(&root.join("sub")), 1);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn remove_root_prunes_its_subtree_state() {
        let root = temp_root("remove");
        let sub = root.join("sub");
        std::fs::create_dir(&sub).unwrap();
        let mut tree = FolderTree::default();
        tree.add_root(&root);
        tree.expand(&sub);
        assert!(tree.contains(&sub));

        tree.remove_root(&root);
        assert_eq!(tree.roots(), Vec::<PathBuf>::new());
        assert_eq!(tree.expanded_dirs(), Vec::<PathBuf>::new());
        assert!(!tree.contains(&sub));
        assert!(tree.visible_rows().is_empty());

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn under_dir_matches_self_and_subtree() {
        let root = Path::new("C:/work");
        assert!(is_under_dir(Path::new("C:/work"), root));
        assert!(is_under_dir(Path::new("C:/work/a/b.txt"), root));
        assert!(!is_under_dir(Path::new("C:/workshop/a.txt"), root));
    }

    #[test]
    fn refresh_drops_removed_entries() {
        let root = temp_root("refresh");
        std::fs::write(root.join("gone.txt"), "x").unwrap();
        let mut tree = FolderTree::default();
        tree.add_root(&root);
        assert_eq!(tree.entry_count(&root), 1);
        std::fs::remove_file(root.join("gone.txt")).unwrap();
        tree.refresh();
        assert_eq!(tree.entry_count(&root), 0);

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn create_rename_delete_roundtrip() {
        let root = temp_root("ops");
        let mut tree = FolderTree::default();
        tree.add_root(&root);

        let file = create_entry(&tree, &root, "note.txt", false).unwrap();
        assert!(file.is_file());
        assert_eq!(
            create_entry(&tree, &root, "note.txt", false).unwrap_err(),
            "ERR_ALREADY_EXISTS"
        );

        let renamed = rename_entry(&tree, &file, "renamed.txt").unwrap();
        assert!(renamed.is_file());
        assert!(!file.exists());

        let dir = create_entry(&tree, &root, "sub", true).unwrap();
        std::fs::write(dir.join("inner.txt"), "x").unwrap();
        assert_eq!(
            delete_entry(&tree, &dir, true).unwrap_err(),
            "ERR_DIR_NOT_EMPTY"
        );
        std::fs::remove_file(dir.join("inner.txt")).unwrap();
        delete_entry(&tree, &dir, true).unwrap();
        delete_entry(&tree, &renamed, false).unwrap();

        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn names_with_path_separators_are_rejected() {
        let root = temp_root("names");
        let mut tree = FolderTree::default();
        tree.add_root(&root);
        for name in [
            "../escape.txt",
            "sub/child.txt",
            r"sub\child.txt",
            "..",
            ".",
        ] {
            assert_eq!(
                create_entry(&tree, &root, name, false).unwrap_err(),
                "ERR_INVALID_NAME",
                "{name} must be rejected"
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn operations_outside_root_are_rejected() {
        let tree = FolderTree::default();
        let outside = std::env::temp_dir();
        assert_eq!(
            create_entry(&tree, &outside, "x.txt", false).unwrap_err(),
            "ERR_OUTSIDE_ROOT"
        );
        assert_eq!(
            delete_entry(&tree, &outside.join("x.txt"), false).unwrap_err(),
            "ERR_OUTSIDE_ROOT"
        );
    }

    #[test]
    fn retarget_rebases_roots_expanded_state_and_cache() {
        let root = temp_root("retarget");
        let sub = root.join("sub");
        std::fs::create_dir(&sub).unwrap();
        std::fs::write(sub.join("inner.txt"), "x").unwrap();
        let mut tree = FolderTree::default();
        tree.add_root(&root);
        tree.expand(&sub);

        let renamed = root.with_file_name(format!(
            "{}-renamed",
            root.file_name().unwrap().to_string_lossy()
        ));
        std::fs::rename(&root, &renamed).unwrap();
        tree.retarget(&root, &renamed);

        assert_eq!(tree.roots(), std::slice::from_ref(&renamed));
        assert_eq!(
            tree.expanded_dirs(),
            vec![renamed.clone(), renamed.join("sub")]
        );
        let rows = tree.visible_rows();
        assert!(
            rows.iter()
                .any(|row| row.path == renamed.join("sub").join("inner.txt")),
            "cached child path was not rebased"
        );

        let _ = std::fs::remove_dir_all(renamed);
    }
}
