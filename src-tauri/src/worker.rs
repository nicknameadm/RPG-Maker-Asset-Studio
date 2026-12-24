use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{BufWriter, Write},
    path::PathBuf,
    sync::{Arc, mpsc},
    thread,
    time::Duration,
};

use crate::{
    engine::{self, reset_cancelled_folder_tasks, reset_successful_zip_tasks},
    model::{AppState, OutputMode, QueueSnapshot, QueueStatus, Task, TaskState},
    processing::{
        STREAM_BUFFER_SIZE, copy_folder_file, copy_to_end, output_name, relative_output,
        stream_transform, write_folder_file,
    },
};

pub(crate) trait ProgressSink: Send + Sync {
    fn emit(&self, queue_id: &str, view: QueueSnapshot, file: Option<String>);
    fn emit_engine_state(&self, snapshot: crate::model::EngineSnapshot);
}

struct WorkerRegistration {
    state: AppState,
    id: String,
}

impl Drop for WorkerRegistration {
    fn drop(&mut self) {
        self.state.lock().active_workers.remove(&self.id);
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

    let extension = PathBuf::from(path)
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

fn cleanup_cancelled_folder(state: &AppState, id: &str) -> Option<QueueSnapshot> {
    let (outputs, root, view) = {
        let mut data = state.lock();
        let queue = data.queues.iter_mut().find(|queue| queue.view.id == id)?;
        let outputs = std::mem::take(&mut queue.written_outputs);
        let root = queue.output_path.clone();
        for task in &mut queue.tasks {
            task.state = TaskState::Pending;
        }
        queue.view.processed = 0;
        queue.view.failed = 0;
        queue.view.errors.clear();
        (outputs, root, queue.view.clone())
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
    Some(view)
}

type FolderResult = (Task, PathBuf, bool, Result<(), String>);

/// A queue owns one fixed set of file workers. Per-batch task dispatch reuses
/// these threads instead of creating and joining a new set for every four files.
struct FolderWorkerPool {
    senders: Vec<mpsc::Sender<Option<Task>>>,
    results: mpsc::Receiver<FolderResult>,
}

impl FolderWorkerPool {
    fn new(mode: crate::model::Mode, key: String, mz: bool, output: PathBuf) -> Self {
        const WORKERS: usize = 4;
        let (result_sender, results) = mpsc::channel();
        let mut senders = Vec::with_capacity(WORKERS);
        for _ in 0..WORKERS {
            let (sender, receiver) = mpsc::channel::<Option<Task>>();
            let result_sender = result_sender.clone();
            let mode = mode.clone();
            let key = key.clone();
            let output = output.clone();
            thread::spawn(move || {
                while let Ok(Some(task)) = receiver.recv() {
                    let destination = if task.copy_only {
                        output.join(&task.relative)
                    } else {
                        output.join(relative_output(
                            &task.relative,
                            &output_name(&task.path, &mode, mz),
                        ))
                    };
                    let existed_before = destination.exists();
                    let result = if task.copy_only {
                        copy_folder_file(&task.path, &destination)
                    } else {
                        write_folder_file(&task.path, &destination, &mode, &key, mz).map(|_| ())
                    };
                    if result_sender
                        .send((task, destination, existed_before, result))
                        .is_err()
                    {
                        break;
                    }
                }
            });
            senders.push(sender);
        }
        Self { senders, results }
    }
}

pub(crate) fn run_queue(state: AppState, id: String, sink: Arc<dyn ProgressSink>) {
    let _registration = WorkerRegistration {
        state: state.clone(),
        id: id.clone(),
    };
    let mut zip_writer: Option<ZipWriter> = None;
    let mut zip_temporary: Option<PathBuf> = None;

    let folder_output = {
        let data = state.lock();
        data.queues
            .iter()
            .find(|queue| queue.view.id == id)
            .is_some_and(|queue| queue.view.output_mode == OutputMode::Folder)
    };
    let task_indices = {
        let data = state.lock();
        data.queues
            .iter()
            .find(|queue| queue.view.id == id)
            .map(|queue| {
                let mut indices = HashMap::with_capacity(queue.tasks.len());
                for (index, task) in queue.tasks.iter().enumerate() {
                    indices.entry(task.path.clone()).or_insert(index);
                }
                indices
            })
            .unwrap_or_default()
    };
    if folder_output {
        if engine::is_queue_cancelled(&state.lock(), &id) {
            if let Some(view) = cleanup_cancelled_folder(&state, &id) {
                sink.emit(&id, view, None);
            }
            return;
        }
        run_folder_queue(state, id, sink, task_indices);
        return;
    }

    loop {
        let task = {
            let mut data = state.lock();
            let Some(index) = data.queues.iter().position(|queue| queue.view.id == id) else {
                drop(data);
                discard_zip(&mut zip_writer, &zip_temporary);
                return;
            };
            let queue = &mut data.queues[index];
            match queue.view.status {
                QueueStatus::Paused => None,
                QueueStatus::Cancelled => {
                    reset_successful_zip_tasks(queue);
                    reset_cancelled_folder_tasks(queue);
                    discard_zip(&mut zip_writer, &zip_temporary);
                    return;
                }
                QueueStatus::Running | QueueStatus::Ready => queue
                    .tasks
                    .iter()
                    .find(|task| task.state == TaskState::Pending)
                    .cloned(),
                QueueStatus::Completed => return,
            }
        };

        let Some(task) = task else {
            let mut finished = None;
            {
                let mut data = state.lock();
                if let Some(queue) = data.queues.iter_mut().find(|queue| queue.view.id == id) {
                    if queue.view.status == QueueStatus::Paused {
                        drop(data);
                        thread::sleep(Duration::from_millis(80));
                        continue;
                    }
                    if queue.view.status == QueueStatus::Cancelled {
                        reset_successful_zip_tasks(queue);
                        reset_cancelled_folder_tasks(queue);
                        discard_zip(&mut zip_writer, &zip_temporary);
                        return;
                    }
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
                                } else if let (Some(temporary), Some(final_path)) =
                                    (&zip_temporary, &queue.output_path)
                                    && let Err(error) = fs::rename(temporary, final_path)
                                {
                                    queue.view.errors.push(error.to_string());
                                    queue.view.status = QueueStatus::Cancelled;
                                    reset_successful_zip_tasks(queue);
                                }
                            }
                            Err(error) => {
                                queue.view.errors.push(error.to_string());
                                queue.view.status = QueueStatus::Cancelled;
                                reset_successful_zip_tasks(queue);
                                if let Some(temporary) = &zip_temporary {
                                    let _ = fs::remove_file(temporary);
                                }
                            }
                        }
                    }
                    if queue.view.status == QueueStatus::Running {
                        queue.view.status = QueueStatus::Completed;
                    }
                    finished = Some(queue.view.clone());
                }
            }
            if let Some(view) = finished {
                sink.emit(&id, view, None);
            }
            return;
        };

        let Some((mode, key, mz, output, output_mode)) = ({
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
                        queue.view.output_mode.clone(),
                    )
                })
        }) else {
            discard_zip(&mut zip_writer, &zip_temporary);
            return;
        };
        let generated_name = output_name(&task.path, &mode, mz);
        let result = match output {
            Some(output) => match output_mode {
                OutputMode::Folder => {
                    let destination = output.join(relative_output(&task.relative, &generated_name));
                    write_folder_file(&task.path, &destination, &mode, &key, mz).map(|_| ())
                }
                OutputMode::Zip => {
                    if zip_writer.is_none() {
                        let temporary = PathBuf::from(format!("{}.incomplete", output.display()));
                        if let Some(parent) = temporary.parent()
                            && let Err(error) = fs::create_dir_all(parent)
                        {
                            return mark_task_failed(
                                &state,
                                &id,
                                &task,
                                error.to_string(),
                                sink.as_ref(),
                            );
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
                                return mark_task_failed(
                                    &state,
                                    &id,
                                    &task,
                                    error.to_string(),
                                    sink.as_ref(),
                                );
                            }
                        }
                    }
                    let writer = zip_writer.as_mut().unwrap();
                    (|| -> Result<(), String> {
                        if task.copy_only {
                            let file = File::open(&task.path).map_err(|error| error.to_string())?;
                            let mut reader = file;
                            writer
                                .start_file(task.relative.clone(), zip_options(&task.relative))
                                .map_err(|error| error.to_string())?;
                            return copy_to_end(&mut reader, writer);
                        }
                        writer
                            .start_file(
                                relative_output(&task.relative, &generated_name),
                                zip_options(&relative_output(&task.relative, &generated_name)),
                            )
                            .map_err(|error| error.to_string())?;
                        stream_transform(&task.path, writer, &mode, &key, mz).map(|_| ())
                    })()
                }
            },
            None => Err("未选择输出位置".to_string()),
        };

        let failure = result.err();
        if failure.is_some() && output_mode == OutputMode::Zip {
            discard_zip(&mut zip_writer, &zip_temporary);
        }
        let view = {
            let mut data = state.lock();
            let Some(queue) = data.queues.iter_mut().find(|queue| queue.view.id == id) else {
                drop(data);
                discard_zip(&mut zip_writer, &zip_temporary);
                return;
            };
            if let Some(ref message) = failure {
                if let Some(&index) = task_indices.get(&task.path) {
                    let item = &mut queue.tasks[index];
                    item.state = TaskState::Failed;
                }
                queue.view.failed += 1;
                queue
                    .view
                    .errors
                    .push(format!("{}：{}", task.relative, message));
            } else if let Some(&index) = task_indices.get(&task.path) {
                queue.tasks[index].state = TaskState::Success;
            }
            queue.view.processed += 1;
            if failure.is_some() && output_mode == OutputMode::Zip {
                reset_successful_zip_tasks(queue);
                queue.view.status = QueueStatus::Cancelled;
            }
            queue.view.clone()
        };
        sink.emit(&id, view, Some(task.relative));
        if failure.is_some() && output_mode == OutputMode::Zip {
            return;
        }
    }
}

/// 文件夹输出使用有限任务池；每个任务独立流式写入，避免大资源同时驻留内存。
fn run_folder_queue(
    state: AppState,
    id: String,
    sink: Arc<dyn ProgressSink>,
    task_indices: HashMap<PathBuf, usize>,
) {
    const WORKERS: usize = 4;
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
    let pool = FolderWorkerPool::new(mode, key, mz, output);
    let mut next_task_index = 0;
    loop {
        if engine::is_queue_cancelled(&state.lock(), &id) {
            if let Some(view) = cleanup_cancelled_folder(&state, &id) {
                sink.emit(&id, view, None);
            }
            return;
        }
        let tasks = {
            let mut data = state.lock();
            let Some(queue) = data.queues.iter_mut().find(|queue| queue.view.id == id) else {
                return;
            };
            match queue.view.status {
                QueueStatus::Paused => None,
                QueueStatus::Cancelled => None,
                QueueStatus::Completed => return,
                QueueStatus::Ready | QueueStatus::Running => {
                    let mut selected = Vec::new();
                    while next_task_index < queue.tasks.len() && selected.len() < WORKERS {
                        let task = &mut queue.tasks[next_task_index];
                        next_task_index += 1;
                        if task.state == TaskState::Pending {
                            task.state = TaskState::Processing;
                            selected.push(task.clone());
                        }
                    }
                    Some(selected)
                }
            }
        };
        let Some(tasks) = tasks else {
            thread::sleep(Duration::from_millis(80));
            continue;
        };
        if tasks.is_empty() {
            let view = {
                let mut data = state.lock();
                let Some(queue) = data.queues.iter_mut().find(|queue| queue.view.id == id) else {
                    return;
                };
                if queue.view.status == QueueStatus::Running {
                    queue.view.status = QueueStatus::Completed;
                }
                queue.view.clone()
            };
            sink.emit(&id, view, None);
            return;
        }

        for (index, task) in tasks.iter().cloned().enumerate() {
            if pool.senders[index % WORKERS].send(Some(task)).is_err() {
                return;
            }
        }
        let mut results: Vec<FolderResult> = (0..tasks.len())
            .filter_map(|_| pool.results.recv().ok())
            .collect();
        // A worker panic disconnects its receiver without producing a result.
        // Keep the old join-panic behavior: mark any unreported task as failed.
        let completed: HashSet<_> = results.iter().map(|(task, ..)| task.path.clone()).collect();
        for task in tasks.iter().filter(|task| !completed.contains(&task.path)) {
            results.push((
                task.clone(),
                PathBuf::new(),
                true,
                Err("文件处理线程异常退出".to_string()),
            ));
        }

        {
            let mut data = state.lock();
            if let Some(queue) = data.queues.iter_mut().find(|queue| queue.view.id == id) {
                queue.written_outputs.extend(
                    results
                        .iter()
                        .filter(|(_, path, existed_before, result)| {
                            !path.as_os_str().is_empty() && !existed_before && result.is_ok()
                        })
                        .map(|(_, path, _, _)| path.clone()),
                );
            }
        }

        let cancelled = {
            let mut data = state.lock();
            let Some(queue) = data.queues.iter_mut().find(|queue| queue.view.id == id) else {
                return;
            };
            if queue.view.status == QueueStatus::Cancelled {
                reset_cancelled_folder_tasks(queue);
                Some(queue.view.clone())
            } else {
                None
            }
        };
        if let Some(view) = cancelled {
            let cleaned = cleanup_cancelled_folder(&state, &id).unwrap_or(view);
            sink.emit(&id, cleaned, None);
            return;
        }

        let cancelled = {
            let mut data = state.lock();
            let Some(queue) = data.queues.iter_mut().find(|queue| queue.view.id == id) else {
                return;
            };
            if queue.view.status == QueueStatus::Cancelled {
                reset_cancelled_folder_tasks(queue);
                Some(queue.view.clone())
            } else {
                None
            }
        };
        if let Some(view) = cancelled {
            let cleaned = cleanup_cancelled_folder(&state, &id).unwrap_or(view);
            sink.emit(&id, cleaned, None);
            return;
        }
        let Some(file) = results.last().map(|(task, ..)| task.relative.clone()) else {
            continue;
        };
        let view = {
            let mut data = state.lock();
            let Some(queue) = data.queues.iter_mut().find(|queue| queue.view.id == id) else {
                return;
            };
            for (task, _destination, _existed_before, result) in results {
                let failure = result.err();
                if let Some(&index) = task_indices.get(&task.path) {
                    let item = &mut queue.tasks[index];
                    item.state = if failure.is_some() {
                        TaskState::Failed
                    } else {
                        TaskState::Success
                    };
                }
                if let Some(message) = failure {
                    queue.view.failed += 1;
                    queue
                        .view
                        .errors
                        .push(format!("{}：{}", task.relative, message));
                }
                queue.view.processed += 1;
            }
            queue.view.clone()
        };
        // One snapshot/event per four-file batch avoids repeatedly cloning and
        // serializing the growing error list for every completed file.
        sink.emit(&id, view, Some(file));
    }
}

fn mark_task_failed(
    state: &AppState,
    id: &str,
    task: &Task,
    message: String,
    sink: &dyn ProgressSink,
) {
    let view = {
        let mut data = state.lock();
        let Some(queue) = data.queues.iter_mut().find(|queue| queue.view.id == id) else {
            return;
        };
        if let Some(item) = queue.tasks.iter_mut().find(|item| item.path == task.path) {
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
        queue.view.clone()
    };
    sink.emit(id, view, Some(task.relative.clone()));
}
