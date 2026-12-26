use std::{collections::HashMap, path::PathBuf};

use crate::{
    model::{
        EngineData, FileScope, Mode, OutputMode, Queue, QueueDelta, QueueSnapshot, QueueStatus,
        Task, TaskState, mask_key,
    },
    processing::{extension, output_name, relative_output},
    sources::{self, SourceGroup},
};

/// 输出相对路径决定 ZIP 条目名/文件夹目标路径。多个源文件映射到同一输出时，
/// 保留更符合当前模式的来源：变换任务优先于原样复制；解密冲突优先保留目标版本的原生加密资源；
/// 其余并列情况按源路径排序，保证扫描顺序变化时结果稳定。
fn task_output_key(task: &Task, mode: &Mode, mz: bool) -> String {
    let output = if task.copy_only {
        task.relative.to_string()
    } else {
        let generated = output_name(task.path.as_ref(), mode, mz);
        relative_output(task.relative.as_ref(), &generated)
    };
    output.replace('\\', "/").to_lowercase()
}

fn task_output_rank(task: &Task, mode: &Mode, mz: bool) -> u8 {
    if task.copy_only {
        return 2;
    }
    match mode {
        Mode::Encrypt => 0,
        Mode::Decrypt => {
            let source_extension = extension(task.path.as_ref());
            let native = if mz {
                matches!(source_extension.as_str(), "png_" | "ogg_" | "m4a_")
            } else {
                matches!(
                    source_extension.as_str(),
                    "rpgmvp" | "rpgmvo" | "rpgmvm"
                )
            };
            if native { 0 } else { 1 }
        }
    }
}

fn prefer_output_candidate(candidate: &Task, current: &Task, mode: &Mode, mz: bool) -> bool {
    let candidate_rank = task_output_rank(candidate, mode, mz);
    let current_rank = task_output_rank(current, mode, mz);
    if candidate_rank != current_rank {
        return candidate_rank < current_rank;
    }
    candidate.path.as_os_str() < current.path.as_os_str()
}

pub(crate) fn deduplicate_tasks(tasks: &mut Vec<Task>, mode: &Mode, target_version: &str) {
    let mz = target_version == "mz";
    let mut kept: Vec<Task> = Vec::with_capacity(tasks.len());
    let mut slots: HashMap<String, usize> = HashMap::with_capacity(tasks.len());
    for task in tasks.drain(..) {
        let key = task_output_key(&task, mode, mz);
        if let Some(&slot) = slots.get(&key) {
            if prefer_output_candidate(&task, &kept[slot], mode, mz) {
                kept[slot] = task;
            }
        } else {
            slots.insert(key, kept.len());
            kept.push(task);
        }
    }
    *tasks = kept;
}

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

fn find_queue_index(data: &EngineData, queue_id: &str) -> Option<usize> {
    data.queues
        .iter()
        .position(|queue| queue.view.id == queue_id)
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
            mut tasks,
            key,
            has_key,
            key_provided,
        } = group;
        deduplicate_tasks(&mut tasks, mode, target_version);
        let output_path = default_queue_output(data, &name, output_mode);
        let output_path_text = output_path
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned());
        data.queues.push(Queue {
            view: QueueSnapshot {
                id,
                name: name.clone(),
                source: name,
                mode: mode.clone(),
                target_version: target_version.to_string(),
                output_mode: output_mode.clone(),
                file_scope: file_scope.clone(),
                key_masked: mask_key(&key),
                has_key,
                key_provided,
                output_path: output_path_text,
                uses_default_output: true,
                status: QueueStatus::Ready,
                total: tasks.len(),
                processed: 0,
                failed: 0,
                errors: Vec::new(),
                revision: 0,
                scanning: false,
            },
            tasks,
            key,
            target_version: target_version.to_string(),
            output_path,
            custom_output_path: false,
            file_scope: file_scope.clone(),
            source_paths,
            written_outputs: Default::default(),
            scanning: false,
        });
        let index = data.queues.len() - 1;
        data.touch_queue(index);
    }
}

/// 流式扫描开始前先创建空队列，使前端能立即看到任务并让 worker 提前开始消费。
#[allow(clippy::too_many_arguments)]
pub(crate) fn create_directory_queue(
    data: &mut EngineData,
    name: &str,
    source_path: PathBuf,
    mode: &Mode,
    output_mode: &OutputMode,
    target_version: &str,
    file_scope: &FileScope,
    key: String,
    has_key: bool,
    key_provided: bool,
) -> String {
    data.next_id += 1;
    let id = format!("queue-{}", data.next_id);
    let output_path = default_queue_output(data, name, output_mode);
    let output_path_text = output_path
        .as_ref()
        .map(|path| path.to_string_lossy().into_owned());
    data.queues.push(Queue {
        view: QueueSnapshot {
            id: id.clone(),
            name: name.to_string(),
            source: name.to_string(),
            mode: mode.clone(),
            target_version: target_version.to_string(),
            output_mode: output_mode.clone(),
            file_scope: file_scope.clone(),
            key_masked: mask_key(&key),
            has_key,
            key_provided,
            output_path: output_path_text,
            uses_default_output: true,
            status: QueueStatus::Ready,
            total: 0,
            processed: 0,
            failed: 0,
            errors: Vec::new(),
            revision: 0,
            scanning: true,
        },
        tasks: Vec::new(),
        key,
        target_version: target_version.to_string(),
        output_path,
        custom_output_path: false,
        file_scope: file_scope.clone(),
        source_paths: vec![source_path],
        written_outputs: Default::default(),
        scanning: true,
    });
    let index = data.queues.len() - 1;
    data.touch_queue(index);
    id
}

/// 追加一批流式扫描出的任务；队列已被删除或扫描已结束时返回 false，调用方停止扫描。
pub(crate) fn append_queue_tasks(data: &mut EngineData, queue_id: &str, tasks: Vec<Task>) -> bool {
    let Some(index) = find_queue_index(data, queue_id) else {
        return false;
    };
    if !data.queues[index].scanning {
        return false;
    }
    if tasks.is_empty() {
        return true;
    }
    let queue = &mut data.queues[index];
    queue.tasks.extend(tasks);
    queue.view.total = queue.tasks.len();
    data.touch_queue(index);
    true
}

pub(crate) enum ScanFinish {
    Removed,
    Delta(QueueDelta),
    Missing,
}

/// 目录扫描结束。空目录对应的占位队列会被移除；否则返回一条 total 增量。
pub(crate) fn finish_queue_scan(data: &mut EngineData, queue_id: &str) -> ScanFinish {
    let Some(index) = find_queue_index(data, queue_id) else {
        return ScanFinish::Missing;
    };
    let queue = &mut data.queues[index];
    let mode = queue.view.mode.clone();
    deduplicate_tasks(&mut queue.tasks, &mode, &queue.target_version);
    queue.view.total = queue.tasks.len();
    if queue.tasks.is_empty() {
        data.queues.remove(index);
        data.bump_revision();
        return ScanFinish::Removed;
    }
    data.queues[index].scanning = false;
    data.queues[index].view.scanning = false;
    data.touch_queue(index);
    ScanFinish::Delta(data.queues[index].delta(false))
}

/// 设置更新的第一步（持锁）：只读取扫描所需配置，不在锁内遍历目录。
pub(crate) enum SettingsPlan {
    Invalid,
    Apply,
    Rescan(SettingsRescan),
}

pub(crate) struct SettingsRescan {
    queue_id: String,
    expected_revision: u64,
    mode: Mode,
    key: String,
    file_scope: FileScope,
    source_paths: Vec<String>,
}

pub(crate) fn plan_settings_update(
    data: &EngineData,
    queue_id: &str,
    file_scope: &FileScope,
) -> SettingsPlan {
    let Some(queue) = data.queues.iter().find(|queue| queue.view.id == queue_id) else {
        return SettingsPlan::Invalid;
    };
    if queue.scanning
        || matches!(
            queue.view.status,
            QueueStatus::Running | QueueStatus::Paused
        )
    {
        return SettingsPlan::Invalid;
    }
    if queue.file_scope == *file_scope {
        return SettingsPlan::Apply;
    }
    SettingsPlan::Rescan(SettingsRescan {
        queue_id: queue_id.to_string(),
        expected_revision: queue.view.revision,
        mode: queue.view.mode.clone(),
        key: queue.key.clone(),
        file_scope: file_scope.clone(),
        source_paths: queue
            .source_paths
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect(),
    })
}

/// 扫描阶段（锁外执行）。返回带版本令牌的任务列表，供落盘时校验结果是否过期。
pub(crate) fn execute_settings_scan(plan: SettingsRescan) -> (String, u64, Vec<Task>) {
    let groups = sources::collect_source_groups(
        plan.source_paths,
        &plan.mode,
        &plan.key,
        &plan.file_scope,
    );
    let tasks = groups.into_iter().flat_map(|group| group.tasks).collect();
    (plan.queue_id, plan.expected_revision, tasks)
}

/// 设置更新的第二步（重新持锁）：校验版本令牌后一次性落盘。
pub(crate) fn apply_queue_settings(
    data: &mut EngineData,
    queue_id: &str,
    output_mode: OutputMode,
    file_scope: FileScope,
    target_version: String,
    scanned: Option<(u64, Vec<Task>)>,
) {
    let default_path = data.default_output_path.clone();
    let Some(index) = find_queue_index(data, queue_id) else {
        return;
    };
    let queue = &mut data.queues[index];
    if queue.scanning
        || matches!(
            queue.view.status,
            QueueStatus::Running | QueueStatus::Paused
        )
    {
        return;
    }
    let scope_changed = queue.file_scope != file_scope;
    if scope_changed {
        let Some((expected_revision, tasks)) = scanned else {
            // 需要重扫但没有扫描结果时不静默丢任务，保持原设置。
            return;
        };
        // 扫描期间队列已发生其他设置变更时丢弃过期结果，由后续调用落盘最新设置。
        if queue.view.revision != expected_revision {
            return;
        }
        queue.tasks = tasks;
        queue.view.total = queue.tasks.len();
        queue.view.processed = 0;
        queue.view.failed = 0;
        queue.view.errors.clear();
        queue.view.status = QueueStatus::Ready;
    }
    let output_changed = queue.view.output_mode != output_mode;
    let target_changed = queue.target_version != target_version;
    queue.view.output_mode = output_mode;
    queue.view.file_scope = file_scope.clone();
    queue.file_scope = file_scope;
    queue.view.target_version = target_version.clone();
    queue.target_version = target_version;
    if scope_changed || target_changed {
        let mode = queue.view.mode.clone();
        deduplicate_tasks(&mut queue.tasks, &mode, &queue.target_version);
        queue.view.total = queue.tasks.len();
        queue.view.processed = queue.view.processed.min(queue.view.total);
        queue.view.failed = queue.view.failed.min(queue.view.processed);
    }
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
    data.touch_queue(index);
}

pub(crate) fn update_queue_key(data: &mut EngineData, queue_id: &str, key: &str) {
    let Some(index) = find_queue_index(data, queue_id) else {
        return;
    };
    {
        let queue = &mut data.queues[index];
        if matches!(
            queue.view.status,
            QueueStatus::Running | QueueStatus::Paused
        ) {
            return;
        }
        queue.key = key.to_string();
        queue.view.key_masked = mask_key(key);
        queue.view.has_key = !key.trim().is_empty();
        queue.view.key_provided = !key.trim().is_empty();
    }
    data.touch_queue(index);
}

/// 点对点读取明文密钥，仅用于打开密钥编辑器；不进入事件与快照广播。
pub(crate) fn queue_key(data: &EngineData, queue_id: &str) -> Result<String, String> {
    data.queues
        .iter()
        .find(|queue| queue.view.id == queue_id)
        .map(|queue| queue.key.clone())
        .ok_or_else(|| "队列不存在".to_string())
}

pub(crate) fn pause_queue(data: &mut EngineData, queue_id: &str) {
    if let Some(index) = find_queue_index(data, queue_id)
        && data.queues[index].view.status == QueueStatus::Running
    {
        data.queues[index].view.status = QueueStatus::Paused;
        data.touch_queue(index);
    }
}

pub(crate) fn resume_queue(data: &mut EngineData, queue_id: &str) {
    if let Some(index) = find_queue_index(data, queue_id)
        && data.queues[index].view.status == QueueStatus::Paused
    {
        data.queues[index].view.status = QueueStatus::Running;
        data.touch_queue(index);
    }
}

pub(crate) fn cancel_queue(data: &mut EngineData, queue_id: &str) {
    if let Some(index) = find_queue_index(data, queue_id)
        && matches!(
            data.queues[index].view.status,
            QueueStatus::Running | QueueStatus::Paused
        )
    {
        data.queues[index].view.status = QueueStatus::Cancelled;
        data.touch_queue(index);
    }
}

pub(crate) fn retry_failed(data: &mut EngineData, queue_id: &str, key: &str) {
    let Some(index) = find_queue_index(data, queue_id) else {
        return;
    };
    let queue = &mut data.queues[index];
    if !key.trim().is_empty() {
        queue.key = key.to_string();
        queue.view.key_masked = mask_key(key);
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
    data.touch_queue(index);
}

pub(crate) fn remove_queue(data: &mut EngineData, queue_id: &str) {
    let before = data.queues.len();
    data.queues
        .retain(|queue| queue.view.id != queue_id || queue.view.status == QueueStatus::Running);
    if data.queues.len() != before {
        data.bump_revision();
    }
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
    data.bump_revision();
}

pub(crate) fn pause_all(data: &mut EngineData) {
    let changed = !data.global_paused
        || data.queues.iter().any(|queue| queue.view.status == QueueStatus::Running);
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
    if changed {
        data.touch_all();
    }
}

pub(crate) fn resume_all(data: &mut EngineData) {
    let ids = std::mem::take(&mut data.globally_paused_ids);
    let changed = data.global_paused || !ids.is_empty();
    for id in ids {
        if let Some(queue) = find_queue_mut(data, &id)
            && queue.view.status == QueueStatus::Paused
        {
            queue.view.status = QueueStatus::Running;
        }
    }
    data.global_paused = false;
    if changed {
        data.touch_all();
    }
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
    let Some(index) = find_queue_index(data, queue_id) else {
        return Err("队列不存在".to_string());
    };
    let queue = &mut data.queues[index];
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
    data.touch_queue(index);
    Ok(StartOutcome::SpawnWorker)
}

pub(crate) fn set_default_output_path(data: &mut EngineData, output_path: &str) {
    let root = output_path.trim();
    let new_default = if root.is_empty() {
        None
    } else {
        Some(PathBuf::from(root))
    };
    let changed = data.default_output_path != new_default;
    data.default_output_path = new_default;
    let mut queue_changed = false;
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
            queue_changed = true;
        }
    }
    if changed || queue_changed {
        data.touch_all();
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
    let Some(index) = find_queue_index(data, queue_id) else {
        return;
    };
    let queue = &mut data.queues[index];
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
    data.touch_queue(index);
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
    data.bump_revision();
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
        data.bump_revision();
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
