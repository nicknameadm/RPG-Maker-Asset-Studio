use std::path::PathBuf;

use walkdir::WalkDir;

use crate::{
    model::{FileScope, Mode, Task, TaskState},
    processing::{detect_key_from_path, discover_key, supported_for_mode, transform_supported},
};

pub(crate) struct SourceGroup {
    pub(crate) name: String,
    pub(crate) source_paths: Vec<PathBuf>,
    pub(crate) tasks: Vec<Task>,
    pub(crate) key: String,
    pub(crate) has_key: bool,
    pub(crate) key_provided: bool,
}

pub(crate) fn collect_source_groups(
    paths: Vec<String>,
    mode: &Mode,
    key: &str,
    file_scope: &FileScope,
) -> Vec<SourceGroup> {
    let mut groups = Vec::new();
    let mut direct = Vec::new();
    for raw in paths {
        let path = PathBuf::from(raw);
        if path.is_dir() {
            let mut tasks = Vec::new();
            let root_name = path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("游戏目录");
            let queue_key = if *mode == Mode::Decrypt && key.trim().is_empty() {
                discover_key(&path).unwrap_or_default()
            } else {
                key.to_string()
            };
            for entry in WalkDir::new(&path)
                .into_iter()
                .filter_map(Result::ok)
                .filter(|entry| entry.file_type().is_file())
            {
                let copy_only = !transform_supported(entry.path(), mode);
                if (matches!(file_scope, FileScope::All) && entry.file_type().is_file())
                    || supported_for_mode(entry.path(), mode)
                {
                    let nested = entry
                        .path()
                        .strip_prefix(&path)
                        .unwrap_or(entry.path())
                        .to_string_lossy()
                        .replace('\\', "/");
                    let relative = format!("{root_name}/{nested}");
                    tasks.push(Task {
                        path: entry.path().to_path_buf(),
                        relative,
                        copy_only,
                        state: TaskState::Pending,
                    });
                }
            }
            if !tasks.is_empty() {
                groups.push(SourceGroup {
                    name: root_name.to_string(),
                    source_paths: vec![path.clone()],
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
            direct.push(Task {
                relative: path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or("resource")
                    .to_string(),
                path,
                copy_only,
                state: TaskState::Pending,
            });
        }
    }
    if !direct.is_empty() {
        let direct_key = if *mode == Mode::Decrypt && key.trim().is_empty() {
            direct
                .iter()
                .find_map(|task| detect_key_from_path(&task.path).ok().flatten())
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
            source_paths: direct.iter().map(|task| task.path.clone()).collect(),
            tasks: direct,
            has_key: !direct_key.trim().is_empty(),
            key_provided: !key.trim().is_empty(),
            key: direct_key,
        });
    }
    groups
}
