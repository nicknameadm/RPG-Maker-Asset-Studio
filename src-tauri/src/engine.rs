use std::path::PathBuf;

use crate::{
    model::{
        EngineData, FileScope, Mode, OutputMode, Queue, QueueSnapshot, QueueStatus, TaskState,
    },
    sources::{self, SourceGroup},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StartOutcome {
    SpawnWorker,
    AlreadyRunning,
}

fn find_queue_mut<'a>(data: &'a mut EngineData, queue_id: &str) -> Option<&'a mut Queue> {
    data.queues
        .iter_mut()
        .find(|queue| queue.view.id == queue_id)
}

pub(crate) fn is_queue_cancelled(data: &EngineData, queue_id: &str) -> bool {
    data.queues
        .iter()
        .any(|queue| queue.view.id == queue_id && queue.view.status == QueueStatus::Cancelled)
}

pub(crate) fn reset_successful_zip_tasks(queue: &mut Queue) {
    if queue.view.output_mode != OutputMode::Zip {
        return;
    }
    for task in &mut queue.tasks {
        if task.state == TaskState::Success {
            task.state = TaskState::Pending;
        }
    }
    queue.view.processed = queue
        .tasks
        .iter()
        .filter(|task| task.state != TaskState::Pending)
        .count();
    queue.view.failed = queue
        .tasks
        .iter()
        .filter(|task| task.state == TaskState::Failed)
        .count();
}

pub(crate) fn reset_cancelled_zip_tasks(queue: &mut Queue) {
    if queue.view.output_mode != OutputMode::Zip || queue.view.status != QueueStatus::Cancelled {
        return;
    }
    for task in &mut queue.tasks {
        task.state = TaskState::Pending;
    }
    queue.view.processed = 0;
    queue.view.failed = 0;
    queue.view.errors.clear();
}

pub(crate) fn reset_cancelled_folder_tasks(queue: &mut Queue) {
    if queue.view.output_mode == OutputMode::Zip || queue.view.status != QueueStatus::Cancelled {
        return;
    }
    for task in &mut queue.tasks {
        if task.state == TaskState::Processing {
            task.state = TaskState::Pending;
        }
    }
}

pub(crate) fn push_source_groups(
    data: &mut EngineData,
    groups: Vec<SourceGroup>,
    mode: &Mode,
    output_mode: &OutputMode,
    target_version: &str,
    file_scope: &FileScope,
) {
    for group in groups {
        data.next_id += 1;
        let id = format!("queue-{}", data.next_id);
        let SourceGroup {
            name,
            source_paths,
            tasks,
            key,
            has_key,
            key_provided,
        } = group;
        data.queues.push(Queue {
            view: QueueSnapshot {
                id,
                name: name.clone(),
                source: name.clone(),
                mode: mode.clone(),
                target_version: target_version.to_string(),
                output_mode: output_mode.clone(),
                file_scope: file_scope.clone(),
                key: key.clone(),
                has_key,
                key_provided,
                output_path: default_queue_output(data, &name, output_mode)
                    .as_ref()
                    .map(|path| path.to_string_lossy().into_owned()),
                uses_default_output: true,
                status: QueueStatus::Ready,
                total: tasks.len(),
                processed: 0,
                failed: 0,
                errors: Vec::new(),
            },
            tasks,
            key,
            target_version: target_version.to_string(),
            output_path: default_queue_output(data, &name, output_mode),
            custom_output_path: false,
            file_scope: file_scope.clone(),
            source_paths,
            written_outputs: Default::default(),
        });
        if let Some(queue) = data.queues.last_mut() {
            queue.view.output_path = queue
                .output_path
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned());
        }
    }
}

pub(crate) fn update_queue_settings(
    data: &mut EngineData,
    queue_id: &str,
    output_mode: OutputMode,
    file_scope: FileScope,
    target_version: String,
) {
    let default_path = data.default_output_path.clone();
    let Some(queue) = find_queue_mut(data, queue_id) else {
        return;
    };
    if matches!(
        queue.view.status,
        QueueStatus::Running | QueueStatus::Paused
    ) {
        return;
    }
    let scope_changed = queue.file_scope != file_scope;
    if scope_changed {
        let paths = queue
            .source_paths
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        let groups =
            sources::collect_source_groups(paths, &queue.view.mode, &queue.key, &file_scope);
        queue.tasks = groups.into_iter().flat_map(|group| group.tasks).collect();
        queue.view.total = queue.tasks.len();
        queue.view.processed = 0;
        queue.view.failed = 0;
        queue.view.errors.clear();
        queue.view.status = QueueStatus::Ready;
    }
    let output_changed = queue.view.output_mode != output_mode;
    queue.view.output_mode = output_mode;
    queue.view.file_scope = file_scope.clone();
    queue.file_scope = file_scope;
    queue.view.target_version = target_version.clone();
    queue.target_version = target_version;
    if output_changed {
        queue.output_path = if queue.custom_output_path {
            queue
                .output_path
                .as_ref()
                .map(|path| match queue.view.output_mode {
                    OutputMode::Folder => path.parent().unwrap_or(path).to_path_buf(),
                    OutputMode::Zip => path.join(format!("{}.zip", queue.view.name)),
                })
        } else {
            default_path
                .as_ref()
                .map(|path| match queue.view.output_mode {
                    OutputMode::Folder => path.clone(),
                    OutputMode::Zip => path.join(format!("{}.zip", queue.view.name)),
                })
        };
        queue.view.output_path = queue
            .output_path
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned());
    }
}

pub(crate) fn update_queue_key(data: &mut EngineData, queue_id: &str, key: &str) {
    let Some(queue) = find_queue_mut(data, queue_id) else {
        return;
    };
    if matches!(
        queue.view.status,
        QueueStatus::Running | QueueStatus::Paused
    ) {
        return;
    }
    queue.key = key.to_string();
    queue.view.key = key.to_string();
    queue.view.has_key = !key.trim().is_empty();
    queue.view.key_provided = !key.trim().is_empty();
}

pub(crate) fn pause_queue(data: &mut EngineData, queue_id: &str) {
    if let Some(queue) = find_queue_mut(data, queue_id)
        && queue.view.status == QueueStatus::Running
    {
        queue.view.status = QueueStatus::Paused;
    }
}

pub(crate) fn resume_queue(data: &mut EngineData, queue_id: &str) {
    if let Some(queue) = find_queue_mut(data, queue_id)
        && queue.view.status == QueueStatus::Paused
    {
        queue.view.status = QueueStatus::Running;
    }
}

pub(crate) fn cancel_queue(data: &mut EngineData, queue_id: &str) {
    if let Some(queue) = find_queue_mut(data, queue_id)
        && matches!(
            queue.view.status,
            QueueStatus::Running | QueueStatus::Paused
        )
    {
        queue.view.status = QueueStatus::Cancelled;
    }
}

pub(crate) fn retry_failed(data: &mut EngineData, queue_id: &str, key: &str) {
    let Some(queue) = find_queue_mut(data, queue_id) else {
        return;
    };
    if !key.trim().is_empty() {
        queue.key = key.to_string();
        queue.view.key = key.to_string();
        queue.view.has_key = true;
        queue.view.key_provided = true;
    }
    reset_cancelled_zip_tasks(queue);
    reset_cancelled_folder_tasks(queue);
    for task in &mut queue.tasks {
        if task.state == TaskState::Failed {
            task.state = TaskState::Pending;
        }
    }
    queue.view.processed = queue.view.processed.saturating_sub(queue.view.failed);
    queue.view.failed = 0;
    queue.view.errors.clear();
    queue.view.status = QueueStatus::Ready;
}

pub(crate) fn remove_queue(data: &mut EngineData, queue_id: &str) {
    data.queues
        .retain(|queue| queue.view.id != queue_id || queue.view.status == QueueStatus::Running);
}

pub(crate) fn clear_queues(data: &mut EngineData) {
    data.queues.clear();
    data.active_workers.clear();
    data.global_paused = false;
    data.globally_paused_ids.clear();
    data.global_running = false;
    data.global_restart_ids.clear();
    // Invalidates any still-running scheduler so it cannot finish a newer batch.
    data.global_generation = data.global_generation.wrapping_add(1);
}

pub(crate) fn pause_all(data: &mut EngineData) {
    data.global_paused = true;
    data.globally_paused_ids.clear();
    let mut paused_ids = Vec::new();
    for queue in &mut data.queues {
        if queue.view.status == QueueStatus::Running {
            queue.view.status = QueueStatus::Paused;
            paused_ids.push(queue.view.id.clone());
        }
    }
    data.globally_paused_ids = paused_ids;
}

pub(crate) fn resume_all(data: &mut EngineData) {
    let ids = std::mem::take(&mut data.globally_paused_ids);
    for id in ids {
        if let Some(queue) = find_queue_mut(data, &id)
            && queue.view.status == QueueStatus::Paused
        {
            queue.view.status = QueueStatus::Running;
        }
    }
    data.global_paused = false;
}

pub(crate) fn prepare_queue_start(
    data: &mut EngineData,
    queue_id: &str,
) -> Result<StartOutcome, String> {
    if find_queue_mut(data, queue_id).is_some_and(|queue| queue.view.status == QueueStatus::Running)
    {
        return Ok(StartOutcome::AlreadyRunning);
    }
    if data.active_workers.contains(queue_id) {
        return Err("队列正在停止，请稍后重试".to_string());
    }
    let default_output_path = data.default_output_path.clone();
    let queue = find_queue_mut(data, queue_id).ok_or("队列不存在")?;
    if queue.view.status == QueueStatus::Running {
        return Ok(StartOutcome::AlreadyRunning);
    }
    if queue.view.status == QueueStatus::Completed {
        return Err("队列已经完成，请先重试失败项或重新添加来源".to_string());
    }
    reset_cancelled_zip_tasks(queue);
    let Some(output_path) = queue.output_path.clone().or_else(|| {
        default_output_path
            .as_ref()
            .map(|path| match queue.view.output_mode {
                OutputMode::Folder => path.clone(),
                OutputMode::Zip => path.join(format!("{}.zip", queue.view.name)),
            })
    }) else {
        queue.view.output_path = None;
        return Err("未选择输出位置".to_string());
    };
    queue.output_path = Some(output_path);
    queue.view.output_path = queue
        .output_path
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned());
    queue.view.status = QueueStatus::Running;
    data.active_workers.insert(queue_id.to_string());
    Ok(StartOutcome::SpawnWorker)
}

pub(crate) fn set_default_output_path(data: &mut EngineData, output_path: &str) {
    let root = output_path.trim();
    data.default_output_path = if root.is_empty() {
        None
    } else {
        Some(PathBuf::from(root))
    };
    for queue in &mut data.queues {
        if queue.view.status != QueueStatus::Running && queue.view.status != QueueStatus::Paused {
            queue.view.uses_default_output = !queue.custom_output_path;
            if !queue.custom_output_path {
                queue.output_path =
                    data.default_output_path
                        .as_ref()
                        .map(|path| match queue.view.output_mode {
                            OutputMode::Folder => path.clone(),
                            OutputMode::Zip => path.join(format!("{}.zip", queue.view.name)),
                        });
            }
            queue.view.output_path = queue
                .output_path
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned());
        }
    }
}

fn default_queue_output(data: &EngineData, name: &str, mode: &OutputMode) -> Option<PathBuf> {
    data.default_output_path.as_ref().map(|path| match mode {
        OutputMode::Folder => path.clone(),
        OutputMode::Zip => path.join(format!("{name}.zip")),
    })
}

pub(crate) fn set_output_path(data: &mut EngineData, queue_id: &str, output_path: &str) {
    let root = output_path.trim();
    let default_path = data.default_output_path.clone();
    let Some(queue) = find_queue_mut(data, queue_id) else {
        return;
    };
    if matches!(
        queue.view.status,
        QueueStatus::Running | QueueStatus::Paused
    ) {
        return;
    }
    queue.output_path = if root.is_empty() {
        None
    } else {
        Some(match queue.view.output_mode {
            OutputMode::Folder => PathBuf::from(root),
            OutputMode::Zip => PathBuf::from(root).join(format!("{}.zip", queue.view.name)),
        })
    };
    queue.custom_output_path = !root.is_empty();
    queue.view.uses_default_output = !queue.custom_output_path;
    if !queue.custom_output_path {
        queue.output_path = default_path
            .as_ref()
            .map(|path| match queue.view.output_mode {
                OutputMode::Folder => path.clone(),
                OutputMode::Zip => path.join(format!("{}.zip", queue.view.name)),
            });
    }
    queue.view.output_path = queue
        .output_path
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned());
}

pub(crate) fn begin_global_batch(data: &mut EngineData) -> Option<(u64, Vec<String>)> {
    if data.global_running {
        return None;
    }
    let ids: Vec<String> = data
        .queues
        .iter()
        .filter(|queue| {
            matches!(
                queue.view.status,
                QueueStatus::Ready | QueueStatus::Cancelled
            )
        })
        .map(|queue| queue.view.id.clone())
        .collect();
    if ids.is_empty() {
        return None;
    }
    data.global_restart_ids = data
        .queues
        .iter()
        .filter(|queue| queue.view.status == QueueStatus::Cancelled)
        .map(|queue| queue.view.id.clone())
        .collect();
    data.global_generation = data.global_generation.wrapping_add(1);
    let generation = data.global_generation;
    data.global_running = true;
    data.global_paused = false;
    Some((generation, ids))
}

pub(crate) fn queue_ready_for_global_start(data: &EngineData, queue_id: &str) -> bool {
    data.queues.iter().any(|queue| {
        queue.view.id == queue_id
            && (queue.view.status == QueueStatus::Ready
                || (queue.view.status == QueueStatus::Cancelled
                    && data.global_restart_ids.contains(queue_id)))
    })
}

pub(crate) fn finish_global_batch(data: &mut EngineData, generation: u64) {
    if data.global_generation == generation {
        data.global_running = false;
        data.global_restart_ids.clear();
    }
}

pub(crate) fn queue_finished(data: &EngineData, queue_id: &str) -> bool {
    data.queues
        .iter()
        .find(|queue| queue.view.id == queue_id)
        .map(|queue| {
            matches!(
                queue.view.status,
                QueueStatus::Completed | QueueStatus::Cancelled
            )
        })
        .unwrap_or(true)
}
