use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, OnceLock},
    thread,
    time::{Duration, Instant},
};

use serde::Deserialize;
use tauri::Emitter;

use crate::{
    engine,
    model::{
        AppState, EngineSnapshot, FileScope, Mode, OutputMode, ProgressEvent, QueueDelta,
        QueueStatus,
    },
    processing::detect_key_from_path,
    scheduler, sources,
    worker::ProgressSink,
};

/// 进度事件最小间隔：更密集的增量会在这里合并，避免海量文件撑满事件队列。
const PROGRESS_THROTTLE: Duration = Duration::from_millis(100);

struct PendingProgress {
    delta: QueueDelta,
    file: Option<String>,
}

enum OutboundEvent {
    Progress(ProgressEvent),
    EngineState(EngineSnapshot),
}

struct EventQueue {
    pending: HashMap<String, PendingProgress>,
    outbound: VecDeque<OutboundEvent>,
}

struct SinkInner {
    app: tauri::AppHandle,
    queue: Mutex<EventQueue>,
    wake: Condvar,
}

/// 事件出口与工作线程解耦：后台线程把增量按 100 ms 窗口合并后发送给 WebView，
/// 工作线程只负责把增量并入待发表，绝不等待 WebView 处理事件。
struct TauriProgressSink {
    inner: Arc<SinkInner>,
}

fn is_terminal(status: &QueueStatus) -> bool {
    matches!(status, QueueStatus::Completed | QueueStatus::Cancelled)
}

impl SinkInner {
    /// 唯一的发送者：在独立线程里等待并冲刷事件；WebView 卡顿或重建不会阻塞文件处理。
    fn run_emitter(self: Arc<Self>) {
        let _ = thread::Builder::new()
            .name("rpgw-events".to_string())
            .spawn(move || {
                let mut last_emit: Option<Instant> = None;
                let mut queue = self.queue.lock().unwrap();
                loop {
                    let now = Instant::now();
                    let pending_due = !queue.pending.is_empty()
                        && (queue
                            .pending
                            .values()
                            .any(|pending| is_terminal(&pending.delta.status))
                            || last_emit.is_none_or(|last| {
                                now.duration_since(last) >= PROGRESS_THROTTLE
                            }));
                    let mut outgoing: Vec<OutboundEvent> = Vec::new();
                    if pending_due {
                        let mut drained: Vec<(String, PendingProgress)> =
                            queue.pending.drain().collect();
                        drained.sort_by_key(|(_, pending)| pending.delta.revision);
                        last_emit = Some(now);
                        for (queue_id, pending) in drained {
                            outgoing.push(OutboundEvent::Progress(ProgressEvent {
                                revision: pending.delta.revision,
                                queue_id,
                                delta: pending.delta,
                                file: pending.file,
                            }));
                        }
                    }
                    outgoing.extend(queue.outbound.drain(..));

                    if !outgoing.is_empty() {
                        drop(queue);
                        for event in outgoing {
                            match event {
                                OutboundEvent::Progress(event) => {
                                    let _ = self.app.emit("queue-progress", event);
                                }
                                OutboundEvent::EngineState(snapshot) => {
                                    let _ = self.app.emit("engine-state", snapshot);
                                }
                            }
                        }
                        queue = self.queue.lock().unwrap();
                        continue;
                    }

                    let wait = if queue.pending.is_empty() {
                        Duration::from_secs(3600)
                    } else {
                        match last_emit {
                            Some(last) => (last + PROGRESS_THROTTLE)
                                .saturating_duration_since(Instant::now()),
                            None => Duration::ZERO,
                        }
                    };
                    if wait.is_zero() {
                        continue;
                    }
                    let (guard, _) = self.wake.wait_timeout(queue, wait).unwrap();
                    queue = guard;
                }
            });
    }
}

impl TauriProgressSink {
    fn shared(app: tauri::AppHandle) -> Arc<SinkInner> {
        static SHARED: OnceLock<Arc<SinkInner>> = OnceLock::new();
        SHARED
            .get_or_init(|| {
                let inner = Arc::new(SinkInner {
                    app,
                    queue: Mutex::new(EventQueue {
                        pending: HashMap::new(),
                        outbound: VecDeque::new(),
                    }),
                    wake: Condvar::new(),
                });
                inner.clone().run_emitter();
                inner
            })
            .clone()
    }
}

impl ProgressSink for TauriProgressSink {
    fn emit(&self, queue_id: &str, delta: QueueDelta, file: Option<String>) {
        let terminal = is_terminal(&delta.status);
        let mut queue = self.inner.queue.lock().unwrap();
        let was_empty = queue.pending.is_empty();
        let entry = queue
            .pending
            .entry(queue_id.to_string())
            .or_insert_with(|| PendingProgress {
                delta: delta.clone(),
                file: file.clone(),
            });
        if delta.revision >= entry.delta.revision {
            // 位置无关字段直接取最新值；错误列表为 None 时保留尚未发出的旧错误列表。
            let errors = delta.errors.clone().or_else(|| entry.delta.errors.clone());
            let merged_file = file.or_else(|| entry.file.clone());
            entry.delta = delta;
            entry.delta.errors = errors;
            entry.file = merged_file;
        }
        drop(queue);
        // 完成/取消立即唤醒发送线程；窗口内的首个待发增量也要唤醒它以启动节流计时。
        if terminal || was_empty {
            self.inner.wake.notify_one();
        }
    }

    fn emit_engine_state(&self, snapshot: EngineSnapshot) {
        self.inner
            .queue
            .lock()
            .unwrap()
            .outbound
            .push_back(OutboundEvent::EngineState(snapshot));
        self.inner.wake.notify_one();
    }
}

fn progress_sink(app: tauri::AppHandle) -> Arc<dyn ProgressSink> {
    Arc::new(TauriProgressSink {
        inner: TauriProgressSink::shared(app),
    })
}

/// Runs filesystem-bound work off the async runtime's thread pool so large scans and header probes
/// never stall the UI or the command channel.
async fn run_blocking<T, F>(task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(|error| error.to_string())?
}

fn shared_state(state: &tauri::State<'_, AppState>) -> AppState {
    AppState {
        inner: state.inner.clone(),
        changed: state.changed.clone(),
    }
}

fn current_snapshot(state: &AppState) -> EngineSnapshot {
    crate::model::snapshot(&state.lock())
}

fn emit_current_state(state: &AppState, sink: &dyn ProgressSink) {
    sink.emit_engine_state(current_snapshot(state));
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AddSourcesRequest {
    paths: Vec<String>,
    mode: Mode,
    output_mode: OutputMode,
    key: String,
    target_version: String,
    file_scope: FileScope,
}

#[tauri::command]
pub(crate) fn get_state(state: tauri::State<'_, AppState>) -> EngineSnapshot {
    crate::model::snapshot(&state.lock())
}

/// 添加来源：目录逐批流式入队并实时推送进度，直接选择的文件作为一组一次性入队。
#[tauri::command]
pub(crate) async fn add_sources(
    request: AddSourcesRequest,
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<EngineSnapshot, String> {
    let shared = shared_state(&state);
    let sink = progress_sink(app);
    let AddSourcesRequest {
        paths,
        mode,
        output_mode,
        key,
        target_version,
        file_scope,
    } = request;
    run_blocking(move || {
        let state = shared;
        let sink_ref = sink.as_ref();
        let mut directories = Vec::new();
        let mut files = Vec::new();
        for raw in paths {
            let path = PathBuf::from(raw);
            if path.is_dir() {
                directories.push(path);
            } else if path.is_file() {
                files.push(path);
            }
        }

        if !files.is_empty() {
            let file_paths: Vec<String> = files
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect();
            let groups =
                sources::collect_source_groups(file_paths, &mode, &key, &file_scope);
            if !groups.is_empty() {
                {
                    let mut data = state.lock();
                    engine::push_source_groups(
                        &mut data,
                        groups,
                        &mode,
                        &output_mode,
                        &target_version,
                        &file_scope,
                    );
                }
                state.notify_changed();
                emit_current_state(&state, sink_ref);
            }
        }

        for directory in directories {
            let root_name = sources::directory_name(&directory);
            // 密钥探测只读磁盘，必须在锁外完成。
            let queue_key = sources::resolve_directory_key(&directory, &mode, &key);
            let queue_id = {
                let mut data = state.lock();
                let id = engine::create_directory_queue(
                    &mut data,
                    &root_name,
                    directory.clone(),
                    &mode,
                    &output_mode,
                    &target_version,
                    &file_scope,
                    queue_key.clone(),
                    !queue_key.trim().is_empty(),
                    !key.trim().is_empty(),
                );
                id
            };
            // 先让前端看到“扫描中”的占位队列。
            state.notify_changed();
            emit_current_state(&state, sink_ref);

            sources::scan_directory(
                &directory,
                &root_name,
                &mode,
                &file_scope,
                sources::SCAN_BATCH_SIZE,
                |batch| {
                    let (accepted, delta) = {
                        let mut data = state.lock();
                        if engine::append_queue_tasks(&mut data, &queue_id, batch) {
                            let delta = data
                                .queues
                                .iter()
                                .position(|queue| queue.view.id == queue_id)
                                .map(|index| data.queues[index].delta(false));
                            (true, delta)
                        } else {
                            (false, None)
                        }
                    };
                    if !accepted {
                        return false;
                    }
                    state.notify_changed();
                    if let Some(delta) = delta {
                        sink_ref.emit(&queue_id, delta, None);
                    }
                    true
                },
            );

            let outcome = {
                let mut data = state.lock();
                engine::finish_queue_scan(&mut data, &queue_id)
            };
            state.notify_changed();
            match outcome {
                engine::ScanFinish::Removed => emit_current_state(&state, sink_ref),
                engine::ScanFinish::Delta(delta) => sink_ref.emit(&queue_id, delta, None),
                engine::ScanFinish::Missing => {}
            }
        }

        Ok(current_snapshot(&state))
    })
    .await
}

#[tauri::command]
pub(crate) async fn start_queue(
    queue_id: String,
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<EngineSnapshot, String> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let worker_state = shared.clone();
        scheduler::start_queue(worker_state, queue_id, progress_sink(app))?;
        Ok(current_snapshot(&shared))
    })
    .await
}

#[tauri::command]
pub(crate) fn pause_queue(queue_id: String, state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let snapshot = {
        let mut data = state.lock();
        engine::pause_queue(&mut data, &queue_id);
        crate::model::snapshot(&data)
    };
    // worker 可能正停在条件变量上等待恢复，状态修改后必须唤醒。
    state.notify_changed();
    snapshot
}

#[tauri::command]
pub(crate) fn resume_queue(queue_id: String, state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let snapshot = {
        let mut data = state.lock();
        engine::resume_queue(&mut data, &queue_id);
        crate::model::snapshot(&data)
    };
    state.notify_changed();
    snapshot
}

#[tauri::command]
pub(crate) fn cancel_queue(queue_id: String, state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let snapshot = {
        let mut data = state.lock();
        engine::cancel_queue(&mut data, &queue_id);
        crate::model::snapshot(&data)
    };
    state.notify_changed();
    snapshot
}

#[tauri::command]
pub(crate) fn set_output_path(
    queue_id: String,
    output_path: String,
    state: tauri::State<'_, AppState>,
) -> EngineSnapshot {
    let mut data = state.lock();
    engine::set_output_path(&mut data, &queue_id, &output_path);
    let snapshot = crate::model::snapshot(&data);
    drop(data);
    state.notify_changed();
    snapshot
}

#[tauri::command]
pub(crate) fn set_default_output_path(
    output_path: String,
    state: tauri::State<'_, AppState>,
) -> EngineSnapshot {
    let mut data = state.lock();
    engine::set_default_output_path(&mut data, &output_path);
    crate::model::snapshot(&data)
}

/// 更新队列设置：如果文件范围变化，磁盘扫描在锁外执行，再按队列版本号校验后一次性合并。
#[tauri::command]
pub(crate) async fn update_queue_settings(
    queue_id: String,
    output_mode: OutputMode,
    file_scope: FileScope,
    target_version: String,
    state: tauri::State<'_, AppState>,
) -> Result<EngineSnapshot, String> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let plan = {
            let data = shared.lock();
            match engine::plan_settings_update(&data, &queue_id, &file_scope) {
                engine::SettingsPlan::Invalid => return Ok(crate::model::snapshot(&data)),
                engine::SettingsPlan::Apply => None,
                engine::SettingsPlan::Rescan(rescan) => Some(rescan),
            }
        };
        let scanned = plan.map(|rescan| {
            let (id, expected_revision, tasks) = engine::execute_settings_scan(rescan);
            debug_assert_eq!(id, queue_id);
            (expected_revision, tasks)
        });
        let snapshot = {
            let mut data = shared.lock();
            engine::apply_queue_settings(
                &mut data,
                &queue_id,
                output_mode,
                file_scope,
                target_version,
                scanned,
            );
            crate::model::snapshot(&data)
        };
        Ok(snapshot)
    })
    .await
}

#[tauri::command]
pub(crate) fn get_queue_key(
    queue_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<String, String> {
    let data = state.lock();
    engine::queue_key(&data, &queue_id)
}

#[tauri::command]
pub(crate) fn update_queue_key(
    queue_id: String,
    key: String,
    state: tauri::State<'_, AppState>,
) -> EngineSnapshot {
    let mut data = state.lock();
    engine::update_queue_key(&mut data, &queue_id, &key);
    crate::model::snapshot(&data)
}

#[tauri::command]
pub(crate) fn retry_failed(
    queue_id: String,
    key: String,
    state: tauri::State<'_, AppState>,
) -> EngineSnapshot {
    let mut data = state.lock();
    engine::retry_failed(&mut data, &queue_id, &key);
    let snapshot = crate::model::snapshot(&data);
    drop(data);
    state.notify_changed();
    snapshot
}

#[tauri::command]
pub(crate) fn remove_queue(queue_id: String, state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let snapshot = {
        let mut data = state.lock();
        engine::remove_queue(&mut data, &queue_id);
        crate::model::snapshot(&data)
    };
    state.notify_changed();
    snapshot
}

#[tauri::command]
pub(crate) fn clear_queues(state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let snapshot = {
        let mut data = state.lock();
        engine::clear_queues(&mut data);
        crate::model::snapshot(&data)
    };
    state.notify_changed();
    snapshot
}

#[tauri::command]
pub(crate) fn global_pause(state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let snapshot = {
        let mut data = state.lock();
        engine::pause_all(&mut data);
        crate::model::snapshot(&data)
    };
    state.notify_changed();
    snapshot
}

#[tauri::command]
pub(crate) fn global_resume(state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let snapshot = {
        let mut data = state.lock();
        engine::resume_all(&mut data);
        crate::model::snapshot(&data)
    };
    state.notify_changed();
    snapshot
}

#[tauri::command]
pub(crate) async fn global_start(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<EngineSnapshot, String> {
    let shared = shared_state(&state);
    run_blocking(move || {
        let batch_state = shared.clone();
        scheduler::start_global(batch_state, progress_sink(app));
        Ok(current_snapshot(&shared))
    })
    .await
}

#[tauri::command]
pub(crate) async fn detect_key(path: String) -> Result<Option<String>, String> {
    run_blocking(move || detect_key_from_path(&PathBuf::from(path))).await
}
