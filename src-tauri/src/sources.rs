use std::{path::Path, sync::Arc};

use walkdir::WalkDir;

use crate::{
    model::{FileScope, Mode, Task, TaskState},
    processing::{detect_key_from_path, discover_key, supported_for_mode, transform_supported},
};

/// 流式扫描时每批追加的任务数量：既摊薄加锁与通知开销，又避免一次性物化整棵目录树。
pub(crate) const SCAN_BATCH_SIZE: usize = 256;

pub(crate) struct SourceGroup {
    pub(crate) name: String,
    pub(crate) source_paths: Vec<std::path::PathBuf>,
    pub(crate) tasks: Vec<Task>,
    pub(crate) key: String,
    pub(crate) has_key: bool,
    pub(crate) key_provided: bool,
}

pub(crate) fn directory_name(path: &Path) -> String {
    path.file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("游戏目录")
        .to_string()
}

/// 目录队列的密钥：解密且未显式提供时自动探测，其余情况沿用用户输入。
pub(crate) fn resolve_directory_key(path: &Path, mode: &Mode, key: &str) -> String {
    if *mode == Mode::Decrypt && key.trim().is_empty() {
        discover_key(path).unwrap_or_default()
    } else {
        key.to_string()
    }
}

/// 惰性遍历目录并按批回调；回调返回 false 时立即中止（例如队列已被用户删除）。
pub(crate) fn scan_directory(
    path: &Path,
    root_name: &str,
    mode: &Mode,
    file_scope: &FileScope,
    batch_size: usize,
    mut on_batch: impl FnMut(Vec<Task>) -> bool,
) {
    let batch_size = batch_size.max(1);
    let mut batch = Vec::with_capacity(batch_size.min(SCAN_BATCH_SIZE));
    for entry in WalkDir::new(path)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
    {
        if !(matches!(file_scope, FileScope::All) || supported_for_mode(entry.path(), mode)) {
            continue;
        }
        let copy_only = !transform_supported(entry.path(), mode);
        let nested = entry
            .path()
            .strip_prefix(path)
            .unwrap_or(entry.path())
            .to_string_lossy()
            .replace('\\', "/");
        let relative: Arc<str> = Arc::from(format!("{root_name}/{nested}"));
        let file_path = entry.into_path();
        batch.push(Task {
            path: Arc::new(file_path),
            relative,
            copy_only,
            state: TaskState::Pending,
        });
        if batch.len() >= batch_size {
            let ready = std::mem::replace(&mut batch, Vec::with_capacity(batch_size));
            if !on_batch(ready) {
                return;
            }
        }
    }
    if !batch.is_empty() {
        on_batch(batch);
    }
}

/// 一次性构建来源分组（保留给直接选中的文件、设置重扫与既有测试）。
pub(crate) fn collect_source_groups(
    paths: Vec<String>,
    mode: &Mode,
    key: &str,
    file_scope: &FileScope,
) -> Vec<SourceGroup> {
    let mut groups = Vec::new();
    let mut direct = Vec::new();
    for raw in paths {
        let path = std::path::PathBuf::from(raw);
        if path.is_dir() {
            let root_name = directory_name(&path);
            let queue_key = resolve_directory_key(&path, mode, key);
            let mut tasks = Vec::new();
            scan_directory(&path, &root_name, mode, file_scope, SCAN_BATCH_SIZE, |batch| {
                tasks.extend(batch);
                true
            });
            if !tasks.is_empty() {
                groups.push(SourceGroup {
                    name: root_name,
                    source_paths: vec![path],
                    tasks,
                    has_key: !queue_key.trim().is_empty(),
                    key_provided: !key.trim().is_empty(),
                    key: queue_key,
                });
            }
        } else if path.is_file()
            && (matches!(file_scope, FileScope::All) || supported_for_mode(&path, mode))
        {
            let copy_only = !transform_supported(&path, mode);
            let relative: Arc<str> = Arc::from(
                path.file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or("resource"),
            );
            direct.push(Task {
                relative,
                path: Arc::new(path),
                copy_only,
                state: TaskState::Pending,
            });
        }
    }
    if !direct.is_empty() {
        let direct_key = if *mode == Mode::Decrypt && key.trim().is_empty() {
            direct
                .iter()
                .find_map(|task| detect_key_from_path(task.path.as_ref()).ok().flatten())
                .or_else(|| {
                    direct
                        .first()
                        .and_then(|task| task.path.parent())
                        .and_then(discover_key)
                })
                .unwrap_or_default()
        } else {
            key.to_string()
        };
        groups.push(SourceGroup {
            name: "选中的文件".to_string(),
            source_paths: direct.iter().map(|task| (*task.path).clone()).collect(),
            tasks: direct,
            has_key: !direct_key.trim().is_empty(),
            key_provided: !key.trim().is_empty(),
            key: direct_key,
        });
    }
    groups
}
