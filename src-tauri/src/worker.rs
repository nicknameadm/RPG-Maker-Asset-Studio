use std::{
    collections::HashSet,
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
};

use crate::{
    engine::{reset_cancelled_folder_tasks, reset_successful_zip_tasks},
    model::{
        AppState, EngineSnapshot, Mode, OutputMode, QueueDelta, QueueStatus, Task, TaskState,
    },
    pools,
    processing::{
        STREAM_BUFFER_SIZE, copy_folder_file, copy_to_end, output_name, relative_output,
        stream_transform, write_folder_file,
    },
};

pub(crate) trait ProgressSink: Send + Sync {
    /// 只发送发生变化的队列字段；`file` 是本批次最后处理的文件（仅用于界面展示）。
    fn emit(&self, queue_id: &str, delta: QueueDelta, file: Option<String>);
    fn emit_engine_state(&self, snapshot: EngineSnapshot);
}

/// 单个队列同时提交到全局工作池的文件任务上限；与全局工作池的 8 线程上限对齐，
/// 单队列即可占满工作池，多队列之间再由工作池公平共享线程。
const QUEUE_FILE_CONCURRENCY: usize = 8;

struct WorkerRegistration {
    state: AppState,
    id: String,
}

impl Drop for WorkerRegistration {
    fn drop(&mut self) {
        {
            let mut data = self.state.lock();
            data.active_workers.remove(&self.id);
        }
        // 唤醒可能在 start_queue 中等待旧 worker 退出的调度线程。
        self.state.notify_changed();
    }
}

type ZipWriter = zip::ZipWriter<BufWriter<File>>;

fn discard_zip(zip_writer: &mut Option<ZipWriter>, temporary: &Option<PathBuf>) {
    drop(zip_writer.take());
    if let Some(path) = temporary {
        let _ = fs::remove_file(path);
    }
}

pub(crate) fn zip_compression(path: &str) -> zip::CompressionMethod {
    use zip::CompressionMethod;

    let extension = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let already_compressed = matches!(
        extension.as_str(),
        "png"
            | "png_"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "avif"
            | "bmp"
            | "ogg"
            | "ogg_"
            | "m4a"
            | "m4a_"
            | "mp3"
            | "mp4"
            | "webm"
            | "zip"
            | "gz"
            | "7z"
            | "rar"
            | "pdf"
            | "woff"
            | "woff2"
            | "rpgmvp"
            | "rpgmvm"
            | "rpgmvo"
    );
    if already_compressed {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    }
}

fn zip_options(path: &str) -> zip::write::SimpleFileOptions {
    zip::write::SimpleFileOptions::default().compression_method(zip_compression(path))
}

/// 取消文件夹队列：清空已写出的文件与空目录，并把队列重置回可重试状态。
fn cleanup_cancelled_folder(state: &AppState, id: &str) -> Option<QueueDelta> {
    let (outputs, root, delta) = {
        let mut data = state.lock();
        let index = data.queues.iter().position(|queue| queue.view.id == id)?;
        let queue = &mut data.queues[index];
        let outputs = std::mem::take(&mut queue.written_outputs);
        let root = queue.output_path.clone();
        for task in &mut queue.tasks {
            task.state = TaskState::Pending;
        }
        queue.view.processed = 0;
        queue.view.failed = 0;
        queue.view.errors.clear();
        data.touch_queue(index);
        let delta = data.queues[index].delta(true);
        (outputs, root, delta)
    };
    let mut parents = HashSet::new();
    for output in outputs {
        if let Some(parent) = output.parent() {
            parents.insert(parent.to_path_buf());
        }
        let _ = fs::remove_file(output);
    }
    if let Some(root) = root {
        let mut parents: Vec<_> = parents.into_iter().collect();
        parents.sort_by_key(|path| std::cmp::Reverse(path.components().count()));
        for directory in parents {
            let mut current = Some(directory.as_path());
            while let Some(path) = current {
                if path == root || !path.starts_with(&root) {
                    break;
                }
                if fs::remove_dir(path).is_err() {
                    break;
                }
                current = path.parent();
            }
        }
    }
    Some(delta)
}

struct FolderResult {
    index: usize,
    relative: Arc<str>,
    destination: PathBuf,
    existed_before: bool,
    result: Result<(), String>,
}

fn acquire_run_slot(state: &AppState, id: &str) -> Option<pools::DeviceLease> {
    let output = {
        let data = state.lock();
        let queue = data.queues.iter().find(|queue| queue.view.id == id)?;
        queue.output_path.clone()
    };
    pools::acquire_device_slot(output.as_deref().unwrap_or_else(|| Path::new("")), || {
        let data = state.lock();
        match data.queues.iter().find(|queue| queue.view.id == id) {
            Some(queue) => queue.view.status == QueueStatus::Cancelled,
            None => true,
        }
    })
}

/// 启动前/等待设备槽位期间被取消的队列：只做清理与状态重置，不处理任何任务。
fn reset_cancelled_before_run(
    state: &AppState,
    id: &str,
    folder_output: bool,
    sink: &dyn ProgressSink,
) {
    if folder_output {
        if let Some(delta) = cleanup_cancelled_folder(state, id) {
            state.notify_changed();
            sink.emit(id, delta, None);
        }
        return;
    }
    let delta = {
        let mut data = state.lock();
        let Some(index) = data.queues.iter().position(|queue| queue.view.id == id) else {
            return;
        };
        if data.queues[index].view.status != QueueStatus::Cancelled {
            return;
        }
        {
            let queue = &mut data.queues[index];
            reset_successful_zip_tasks(queue);
            reset_cancelled_folder_tasks(queue);
        }
        data.touch_queue(index);
        data.queues[index].delta(true)
    };
    state.notify_changed();
    sink.emit(id, delta, None);
}

pub(crate) fn run_queue(state: AppState, id: String, sink: Arc<dyn ProgressSink>) {
    let _registration = WorkerRegistration {
        state: state.clone(),
        id: id.clone(),
    };

    let folder_output = {
        let data = state.lock();
        let Some(queue) = data.queues.iter().find(|queue| queue.view.id == id) else {
            return;
        };
        queue.view.output_mode == OutputMode::Folder
    };

    // 全局有界工作池负责实际文件任务；这里按磁盘/设备限制同时活跃的队列数量。
    let Some(_device_lease) = acquire_run_slot(&state, &id) else {
        reset_cancelled_before_run(&state, &id, folder_output, sink.as_ref());
        return;
    };

    let cancelled = {
        let data = state.lock();
        match data.queues.iter().find(|queue| queue.view.id == id) {
            Some(queue) => queue.view.status == QueueStatus::Cancelled,
            None => return,
        }
    };
    if cancelled {
        reset_cancelled_before_run(&state, &id, folder_output, sink.as_ref());
        return;
    }

    if folder_output {
        run_folder_queue(state, id, sink);
    } else {
        run_zip_queue(state, id, sink);
    }
}

enum ZipAction {
    Task(usize, Task),
    Cancel,
    Finish,
    Missing,
}

/// ZIP 输出：单线程顺序写入临时归档，扫描期间可边追加任务边处理。
fn run_zip_queue(state: AppState, id: String, sink: Arc<dyn ProgressSink>) {
    let Some((mode, key, mz, output)) = ({
        let data = state.lock();
        data.queues
            .iter()
            .find(|queue| queue.view.id == id)
            .map(|queue| {
                (
                    queue.view.mode.clone(),
                    queue.key.clone(),
                    queue.target_version == "mz",
                    queue.output_path.clone(),
                )
            })
    }) else {
        return;
    };
    let mut zip_writer: Option<ZipWriter> = None;
    let mut zip_temporary: Option<PathBuf> = None;
    let mut cursor = 0usize;

    loop {
        let action = {
            let mut data = state.lock();
            loop {
                let Some(status) = data
                    .queues
                    .iter()
                    .find(|queue| queue.view.id == id)
                    .map(|queue| queue.view.status.clone())
                else {
                    break ZipAction::Missing;
                };
                match status {
                    QueueStatus::Paused => {
                        data = state.wait(data);
                    }
                    QueueStatus::Cancelled => break ZipAction::Cancel,
                    QueueStatus::Completed => break ZipAction::Missing,
                    QueueStatus::Running | QueueStatus::Ready => {
                        let selected = {
                            let queue = data
                                .queues
                                .iter_mut()
                                .find(|queue| queue.view.id == id)
                                .expect("queue checked above");
                            let mut found = None;
                            while cursor < queue.tasks.len() {
                                let index = cursor;
                                cursor += 1;
                                if queue.tasks[index].state == TaskState::Pending {
                                    found = Some((index, queue.tasks[index].clone()));
                                    break;
                                }
                            }
                            if found.is_none() && !queue.scanning {
                                // 极少数重置场景可能让较早的任务回到 Pending，收尾前再扫一次。
                                found = queue
                                    .tasks
                                    .iter()
                                    .enumerate()
                                    .find(|(_, task)| task.state == TaskState::Pending)
                                    .map(|(index, task)| (index, task.clone()));
                                if let Some((index, _)) = &found {
                                    cursor = index + 1;
                                }
                            }
                            found
                        };
                        if let Some((index, task)) = selected {
                            break ZipAction::Task(index, task);
                        }
                        if data
                            .queues
                            .iter()
                            .any(|queue| queue.view.id == id && queue.scanning)
                        {
                            data = state.wait(data);
                            continue;
                        }
                        break ZipAction::Finish;
                    }
                }
            }
        };

        match action {
            ZipAction::Missing => {
                discard_zip(&mut zip_writer, &zip_temporary);
                return;
            }
            ZipAction::Cancel => {
                let delta = {
                    let mut data = state.lock();
                    let Some(index) = data.queues.iter().position(|queue| queue.view.id == id)
                    else {
                        discard_zip(&mut zip_writer, &zip_temporary);
                        return;
                    };
                    {
                        let queue = &mut data.queues[index];
                        reset_successful_zip_tasks(queue);
                        reset_cancelled_folder_tasks(queue);
                    }
                    data.touch_queue(index);
                    data.queues[index].delta(true)
                };
                discard_zip(&mut zip_writer, &zip_temporary);
                state.notify_changed();
                sink.emit(&id, delta, None);
                return;
            }
            ZipAction::Finish => {
                let mut errors_changed = false;
                let result = {
                    let mut data = state.lock();
                    let Some(index) = data.queues.iter().position(|queue| queue.view.id == id)
                    else {
                        drop(data);
                        discard_zip(&mut zip_writer, &zip_temporary);
                        return;
                    };
                    let queue = &mut data.queues[index];
                    if let Some(writer) = zip_writer.take() {
                        match writer.finish() {
                            Ok(mut file) => {
                                if let Err(error) = file.flush() {
                                    queue.view.errors.push(error.to_string());
                                    queue.view.status = QueueStatus::Cancelled;
                                    reset_successful_zip_tasks(queue);
                                    if let Some(temporary) = &zip_temporary {
                                        let _ = fs::remove_file(temporary);
                                    }
                                    errors_changed = true;
                                } else if let (Some(temporary), Some(final_path)) =
                                    (&zip_temporary, &queue.output_path)
                                    && let Err(error) = fs::rename(temporary, final_path)
                                {
                                    queue.view.errors.push(error.to_string());
                                    queue.view.status = QueueStatus::Cancelled;
                                    reset_successful_zip_tasks(queue);
                                    let _ = fs::remove_file(temporary);
                                    errors_changed = true;
                                }
                            }
                            Err(error) => {
                                queue.view.errors.push(error.to_string());
                                queue.view.status = QueueStatus::Cancelled;
                                reset_successful_zip_tasks(queue);
                                if let Some(temporary) = &zip_temporary {
                                    let _ = fs::remove_file(temporary);
                                }
                                errors_changed = true;
                            }
                        }
                    }
                    if queue.view.status == QueueStatus::Running {
                        queue.view.status = QueueStatus::Completed;
                    }
                    data.touch_queue(index);
                    Some(data.queues[index].delta(errors_changed))
                };
                if let Some(delta) = result {
                    state.notify_changed();
                    sink.emit(&id, delta, None);
                }
                return;
            }
            ZipAction::Task(index, task) => {
                let generated_name = output_name(task.path.as_ref(), &mode, mz);
                let relative_text = task.relative.to_string();
                let failure = match &output {
                    Some(output) => {
                        if zip_writer.is_none() {
                            let temporary =
                                PathBuf::from(format!("{}.incomplete", output.display()));
                            if let Some(parent) = temporary.parent()
                                && let Err(error) = fs::create_dir_all(parent)
                            {
                                mark_task_failed(
                                    &state,
                                    &id,
                                    &task,
                                    index,
                                    error.to_string(),
                                    sink.as_ref(),
                                );
                                return;
                            }
                            match File::create(&temporary) {
                                Ok(file) => {
                                    zip_writer = Some(zip::ZipWriter::new(BufWriter::with_capacity(
                                        STREAM_BUFFER_SIZE,
                                        file,
                                    )));
                                    zip_temporary = Some(temporary);
                                }
                                Err(error) => {
                                    mark_task_failed(
                                        &state,
                                        &id,
                                        &task,
                                        index,
                                        error.to_string(),
                                        sink.as_ref(),
                                    );
                                    return;
                                }
                            }
                        }
                        let writer = zip_writer.as_mut().unwrap();
                        (|| -> Result<(), String> {
                            if task.copy_only {
                                let mut reader =
                                    File::open(task.path.as_ref()).map_err(|error| error.to_string())?;
                                writer
                                    .start_file(relative_text.clone(), zip_options(&relative_text))
                                    .map_err(|error| error.to_string())?;
                                return copy_to_end(&mut reader, writer);
                            }
                            let entry_name =
                                relative_output(task.relative.as_ref(), &generated_name);
                            writer
                                .start_file(entry_name.clone(), zip_options(&entry_name))
                                .map_err(|error| error.to_string())?;
                            stream_transform(task.path.as_ref(), writer, &mode, &key, mz)
                                .map(|_| ())
                        })()
                    }
                    None => Err("未选择输出位置".to_string()),
                };

                if failure.is_err() && output.is_some() {
                    discard_zip(&mut zip_writer, &zip_temporary);
                }
                let delta = {
                    let mut data = state.lock();
                    let Some(queue_index) =
                        data.queues.iter().position(|queue| queue.view.id == id)
                    else {
                        drop(data);
                        discard_zip(&mut zip_writer, &zip_temporary);
                        return;
                    };
                    let queue = &mut data.queues[queue_index];
                    if let Some(item) = queue.tasks.get_mut(index) {
                        item.state = if failure.is_err() {
                            TaskState::Failed
                        } else {
                            TaskState::Success
                        };
                    }
                    if let Err(message) = &failure {
                        queue.view.failed += 1;
                        queue
                            .view
                            .errors
                            .push(format!("{}：{}", task.relative, message));
                    }
                    queue.view.processed += 1;
                    if failure.is_err() {
                        // ZIP 中一个文件失败会丢弃整个临时归档并重置成功项。
                        reset_successful_zip_tasks(queue);
                        queue.view.status = QueueStatus::Cancelled;
                    }
                    data.touch_queue(queue_index);
                    data.queues[queue_index].delta(failure.is_err())
                };
                if failure.is_err() {
                    // ZIP 队列里单文件失败即终止整个归档（已重置成功项）。
                    discard_zip(&mut zip_writer, &zip_temporary);
                    state.notify_changed();
                    sink.emit(&id, delta, Some(relative_text));
                    return;
                }
                state.notify_changed();
                sink.emit(&id, delta, Some(relative_text));
            }
        }
    }
}

/// 把一个文件夹任务提交到全局工作池。目标路径计算与存在性探测都在工作线程内完成，
/// 避免队列调度线程为每个文件串行付出一次文件系统元数据查询。
fn submit_folder_job(
    index: usize,
    task: Task,
    mode: &Mode,
    key: &str,
    mz: bool,
    output: &Path,
    sender: &mpsc::Sender<FolderResult>,
) -> bool {
    let job_mode = mode.clone();
    let job_key = key.to_string();
    let job_output = output.to_path_buf();
    let job_sender = sender.clone();
    crate::pools::submit_file_job(move || {
        let destination = if task.copy_only {
            job_output.join(task.relative.as_ref())
        } else {
            let generated = output_name(task.path.as_ref(), &job_mode, mz);
            job_output.join(relative_output(task.relative.as_ref(), &generated))
        };
        let existed_before = destination.exists();
        let result = if task.copy_only {
            copy_folder_file(task.path.as_ref(), &destination)
        } else {
            write_folder_file(task.path.as_ref(), &destination, &job_mode, &job_key, mz).map(|_| ())
        };
        let _ = job_sender.send(FolderResult {
            index,
            relative: task.relative.clone(),
            destination,
            existed_before,
            result,
        });
    })
}

/// 文件夹输出：文件任务提交到全局有界工作池。每个队列最多保持 4 个在途任务，
/// 任意一个完成就立刻补位（滑动窗口），不让先完成的线程等同一批里最慢的文件。
fn run_folder_queue(state: AppState, id: String, sink: Arc<dyn ProgressSink>) {
    let Some((mode, key, mz, Some(output))) = ({
        let data = state.lock();
        data.queues
            .iter()
            .find(|queue| queue.view.id == id)
            .map(|queue| {
                (
                    queue.view.mode.clone(),
                    queue.key.clone(),
                    queue.target_version == "mz",
                    queue.output_path.clone(),
                )
            })
    }) else {
        return;
    };
    let mut next_task_index = 0usize;
    let mut in_flight = 0usize;
    let (sender, receiver) = mpsc::channel::<FolderResult>();

    loop {
        enum Action {
            Receive,
            Cleanup,
            Finish,
            Missing,
        }
        let action = {
            let mut data = state.lock();
            loop {
                let Some(queue_index) = data.queues.iter().position(|queue| queue.view.id == id)
                else {
                    break Action::Missing;
                };
                let status = data.queues[queue_index].view.status.clone();
                match status {
                    QueueStatus::Paused => {
                        if in_flight == 0 {
                            data = state.wait(data);
                            continue;
                        }
                        break Action::Receive;
                    }
                    QueueStatus::Cancelled => {
                        if in_flight == 0 {
                            break Action::Cleanup;
                        }
                        break Action::Receive;
                    }
                    QueueStatus::Completed => {
                        if in_flight == 0 {
                            break Action::Missing;
                        }
                        break Action::Receive;
                    }
                    QueueStatus::Ready | QueueStatus::Running => {
                        while in_flight < QUEUE_FILE_CONCURRENCY {
                            let queue = &mut data.queues[queue_index];
                            if next_task_index >= queue.tasks.len() {
                                break;
                            }
                            let index = next_task_index;
                            next_task_index += 1;
                            let task = &mut queue.tasks[index];
                            if task.state != TaskState::Pending {
                                continue;
                            }
                            task.state = TaskState::Processing;
                            let task = task.clone();
                            let fallback_relative = task.relative.clone();
                            let submitted =
                                submit_folder_job(index, task, &mode, &key, mz, &output, &sender);
                            if !submitted {
                                let _ = sender.send(FolderResult {
                                    index,
                                    relative: fallback_relative,
                                    destination: PathBuf::new(),
                                    existed_before: true,
                                    result: Err("文件处理线程池不可用".to_string()),
                                });
                            }
                            in_flight += 1;
                        }
                        if in_flight == 0 {
                            if data.queues[queue_index].scanning {
                                data = state.wait(data);
                                continue;
                            }
                            break Action::Finish;
                        }
                        break Action::Receive;
                    }
                }
            }
        };

        match action {
            Action::Missing => return,
            Action::Cleanup => {
                if let Some(delta) = cleanup_cancelled_folder(&state, &id) {
                    state.notify_changed();
                    sink.emit(&id, delta, None);
                }
                return;
            }
            Action::Finish => {
                let delta = {
                    let mut data = state.lock();
                    let Some(index) = data.queues.iter().position(|queue| queue.view.id == id)
                    else {
                        return;
                    };
                    if data.queues[index].view.status == QueueStatus::Running {
                        data.queues[index].view.status = QueueStatus::Completed;
                    }
                    data.touch_queue(index);
                    data.queues[index].delta(false)
                };
                state.notify_changed();
                sink.emit(&id, delta, None);
                return;
            }
            Action::Receive => {
                let Ok(result) = receiver.recv() else {
                    return;
                };
                in_flight = in_flight.saturating_sub(1);
                let delta_out = {
                    let mut data = state.lock();
                    let Some(queue_index) = data.queues.iter().position(|queue| queue.view.id == id)
                    else {
                        return;
                    };
                    let queue = &mut data.queues[queue_index];
                    if result.result.is_ok()
                        && !result.existed_before
                        && !result.destination.as_os_str().is_empty()
                    {
                        queue.written_outputs.insert(result.destination.clone());
                    }
                    if queue.view.status == QueueStatus::Cancelled {
                        // 取消后仍要把在途结果收完；cleanup 会统一重置任务并删除已写文件。
                        None
                    } else {
                        let mut errors_changed = false;
                        if let Some(item) = queue.tasks.get_mut(result.index) {
                            item.state = if result.result.is_ok() {
                                TaskState::Success
                            } else {
                                TaskState::Failed
                            };
                        }
                        if let Err(message) = &result.result {
                            errors_changed = true;
                            queue.view.failed += 1;
                            queue.view.errors.push(format!("{}：{}", result.relative, message));
                        }
                        queue.view.processed += 1;
                        data.touch_queue(queue_index);
                        Some(data.queues[queue_index].delta(errors_changed))
                    }
                };
                if let Some(delta) = delta_out {
                    sink.emit(&id, delta, Some(result.relative.to_string()));
                }
            }
        }
    }
}

fn mark_task_failed(
    state: &AppState,
    id: &str,
    task: &Task,
    index: usize,
    message: String,
    sink: &dyn ProgressSink,
) {
    let delta = {
        let mut data = state.lock();
        let Some(queue_index) = data.queues.iter().position(|queue| queue.view.id == id) else {
            return;
        };
        {
            let queue = &mut data.queues[queue_index];
            if let Some(item) = queue.tasks.get_mut(index) {
                item.state = TaskState::Failed;
            } else if let Some(item) = queue
                .tasks
                .iter_mut()
                .find(|item| item.relative.as_ref() == task.relative.as_ref())
            {
                item.state = TaskState::Failed;
            }
            queue.view.failed += 1;
            queue.view.processed += 1;
            queue
                .view
                .errors
                .push(format!("{}：{}", task.relative, message));
            reset_successful_zip_tasks(queue);
            queue.view.status = QueueStatus::Cancelled;
        }
        data.touch_queue(queue_index);
        data.queues[queue_index].delta(true)
    };
    state.notify_changed();
    sink.emit(id, delta, Some(task.relative.to_string()));
}
