//! 编辑器左栏「文件夹」树：多根、懒加载目录缓存、新建/重命名/删除。
//!
//! 目录只在展开时读一次并缓存；刷新由文件树操作或外部变更触发。
//! 所有路径必须是已打开根目录的子路径（沙箱），拒绝越界操作。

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

    /// 关闭根目录（已打开的 Tab 不受影响）。
    pub fn remove_root(&mut self, path: &Path) {
        self.roots.retain(|root| root != path);
        for root in self.roots.clone() {
            if is_under_dir(path, &root) {
                self.expanded.remove(&root);
                self.cache.remove(&root);
            }
        }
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

/// 路径是否位于目录子树内（含自身；兼容 `\` 与 `/`）。
#[must_use]
pub fn is_under_dir(path: &Path, dir: &Path) -> bool {
    path == dir || path.starts_with(dir)
}

/// 创建文件或目录；返回新路径。父目录必须在某个已打开根目录内。
pub fn create_entry(
    tree: &FolderTree,
    parent: &Path,
    name: &str,
    is_dir: bool,
) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("ERR_EMPTY_NAME".to_string());
    }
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
    if name.is_empty() {
        return Err("ERR_EMPTY_NAME".to_string());
    }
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

/// 可由统一撤销栈回放的文件操作；删除文件的字节快照上限 10MB。
#[derive(Clone, Debug)]
pub enum FileOp {
    Rename { old: PathBuf, new: PathBuf },
    Create { path: PathBuf, is_dir: bool },
    DeleteFile { path: PathBuf, bytes: Vec<u8> },
    DeleteDir { path: PathBuf },
}

impl FileOp {
    /// 撤销该文件操作；失败返回可展示的错误文本。
    pub fn undo(&self) -> Result<(), String> {
        match self {
            Self::Rename { old, new } => std::fs::rename(new, old).map_err(|error| error.to_string()),
            Self::Create { path, is_dir } => {
                if *is_dir {
                    std::fs::remove_dir(path)
                } else {
                    std::fs::remove_file(path)
                }
                .map_err(|error| error.to_string())
            }
            Self::DeleteFile { path, bytes } => {
                std::fs::write(path, bytes).map_err(|error| error.to_string())
            }
            Self::DeleteDir { path } => {
                std::fs::create_dir(path).map_err(|error| error.to_string())
            }
        }
    }

    /// 重做该文件操作。
    pub fn redo(&self) -> Result<(), String> {
        match self {
            Self::Rename { old, new } => std::fs::rename(old, new).map_err(|error| error.to_string()),
            Self::Create { path, is_dir } => {
                if *is_dir {
                    std::fs::create_dir(path)
                } else {
                    std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(path)
                        .map(|_| ())
                }
                .map_err(|error| error.to_string())
            }
            Self::DeleteFile { path, .. } => {
                std::fs::remove_file(path).map_err(|error| error.to_string())
            }
            Self::DeleteDir { path } => {
                std::fs::remove_dir(path).map_err(|error| error.to_string())
            }
        }
    }
}

/// 删除前捕获可撤销快照；超大文件或读取失败返回 `None`（仍允许删除，只是不可撤销）。
#[must_use]
pub fn delete_snapshot(path: &Path, is_dir: bool) -> Option<FileOp> {
    if is_dir {
        return Some(FileOp::DeleteDir {
            path: path.to_path_buf(),
        });
    }
    let metadata = std::fs::metadata(path).ok()?;
    if metadata.len() > 10 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    Some(FileOp::DeleteFile {
        path: path.to_path_buf(),
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_rejects_paths_outside_roots() {
        let tree = FolderTree::default();
        let parent = std::env::temp_dir().join("qraft-editor-tree-test");
        assert!(!tree.contains(&parent));
        assert!(create_entry(&tree, &parent, "a.txt", false).is_err());
    }

    #[test]
    fn under_dir_matches_self_and_subtree() {
        let root = Path::new("C:/work");
        assert!(is_under_dir(Path::new("C:/work"), root));
        assert!(is_under_dir(Path::new("C:/work/a/b.txt"), root));
        assert!(!is_under_dir(Path::new("C:/workshop/a.txt"), root));
    }

    #[test]
    fn file_ops_undo_and_redo_roundtrip() {
        let root = std::env::temp_dir().join(format!(
            "qraft-editor-fileop-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let created = root.join("a.txt");
        let create = FileOp::Create {
            path: created.clone(),
            is_dir: false,
        };
        create.redo().unwrap();
        assert!(created.exists());
        std::fs::write(&created, b"hello").unwrap();

        let renamed = root.join("b.txt");
        let rename = FileOp::Rename {
            old: created.clone(),
            new: renamed.clone(),
        };
        rename.redo().unwrap();
        assert!(!created.exists() && renamed.exists());
        rename.undo().unwrap();
        assert!(created.exists() && !renamed.exists());

        let delete = delete_snapshot(&created, false).expect("snapshot");
        std::fs::remove_file(&created).unwrap();
        assert!(!created.exists());
        delete.undo().unwrap();
        assert_eq!(std::fs::read(&created).unwrap(), b"hello");
        delete.redo().unwrap();
        assert!(!created.exists());

        create.redo().unwrap();
        assert!(created.exists());
        create.undo().unwrap();
        assert!(!created.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn create_rename_delete_roundtrip() {
        let root = std::env::temp_dir().join(format!("qraft-editor-tree-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut tree = FolderTree::default();
        tree.add_root(&root);

        let file = create_entry(&tree, &root, "note.txt", false).unwrap();
        assert!(file.is_file());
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

        let _ = std::fs::remove_dir_all(&root);
    }
}
