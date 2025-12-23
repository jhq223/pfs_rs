use anyhow::Result;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub struct FileEntry {
    pub vfs_path: String,
    pub local_path: PathBuf,
    pub size: u64,
}

pub fn scan_directory(root: &Path) -> Result<Vec<FileEntry>> {
    let mut files = Vec::new();
    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            let local_path = entry.path().to_path_buf();
            let size = entry.metadata()?.len();

            let relative = local_path.strip_prefix(root)?;

            // --- 修改 1: 必须使用反斜杠 \ ---
            let vfs_path = relative.to_string_lossy().replace('/', "\\");

            files.push(FileEntry {
                vfs_path,
                local_path,
                size,
            });
        }
    }

    // --- 修改 2: 模拟原始排序逻辑 ---
    // Artemis 往往优先排列根目录文件，或者使用不区分大小写的排序
    files.sort_by(|a, b| {
        let a_is_root = !a.vfs_path.contains('\\');
        let b_is_root = !b.vfs_path.contains('\\');

        if a_is_root && !b_is_root {
            std::cmp::Ordering::Less // a (根文件) 排在 b (文件夹文件) 前面
        } else if !a_is_root && b_is_root {
            std::cmp::Ordering::Greater
        } else {
            // 同层级使用不区分大小写的排序
            a.vfs_path.to_lowercase().cmp(&b.vfs_path.to_lowercase())
        }
    });

    Ok(files)
}
