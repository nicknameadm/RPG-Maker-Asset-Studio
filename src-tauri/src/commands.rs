use std::{path::PathBuf, sync::Arc};

use serde::Deserialize;
use tauri::Emitter;

use crate::{
    engine,
    model::{AppState, EngineSnapshot, FileScope, Mode, OutputMode, ProgressEvent, QueueSnapshot},
    processing::detect_key_from_path,
    scheduler, sources,
    worker::ProgressSink,
};

struct TauriProgressSink {
    app: tauri::AppHandle,
}

impl TauriProgressSink {
    fn new(app: tauri::AppHandle) -> Self {
        Self { app }
    }
}

impl ProgressSink for TauriProgressSink {
    fn emit(&self, queue_id: &str, view: QueueSnapshot, file: Option<String>) {
        let _ = self.app.emit(
            "queue-progress",
            ProgressEvent {
                queue_id: queue_id.to_string(),
                snapshot: view,
                file,
            },
        );
    }

    fn emit_engine_state(&self, snapshot: EngineSnapshot) {
        let _ = self.app.emit("engine-state", snapshot);
    }
}

fn progress_sink(app: tauri::AppHandle) -> Arc<dyn ProgressSink> {
    Arc::new(TauriProgressSink::new(app))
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

#[tauri::command]
pub(crate) fn add_sources(
    request: AddSourcesRequest,
    state: tauri::State<'_, AppState>,
) -> Result<EngineSnapshot, String> {
    let groups = sources::collect_source_groups(
        request.paths,
        &request.mode,
        &request.key,
        &request.file_scope,
    );
    let mut data = state.lock();
    engine::push_source_groups(
        &mut data,
        groups,
        &request.mode,
        &request.output_mode,
        &request.target_version,
        &request.file_scope,
    );
    Ok(crate::model::snapshot(&data))
}

#[tauri::command]
pub(crate) fn start_queue(
    queue_id: String,
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<EngineSnapshot, String> {
    scheduler::start_queue(
        AppState {
            inner: state.inner.clone(),
        },
        queue_id,
        progress_sink(app),
    )?;
    Ok(crate::model::snapshot(&state.lock()))
}

#[tauri::command]
pub(crate) fn pause_queue(queue_id: String, state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let mut data = state.lock();
    engine::pause_queue(&mut data, &queue_id);
    crate::model::snapshot(&data)
}

#[tauri::command]
pub(crate) fn resume_queue(queue_id: String, state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let mut data = state.lock();
    engine::resume_queue(&mut data, &queue_id);
    crate::model::snapshot(&data)
}

#[tauri::command]
pub(crate) fn cancel_queue(queue_id: String, state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let mut data = state.lock();
    engine::cancel_queue(&mut data, &queue_id);
    crate::model::snapshot(&data)
}

#[tauri::command]
pub(crate) fn set_output_path(
    queue_id: String,
    output_path: String,
    state: tauri::State<'_, AppState>,
) -> EngineSnapshot {
    let mut data = state.lock();
    engine::set_output_path(&mut data, &queue_id, &output_path);
    crate::model::snapshot(&data)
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

#[tauri::command]
pub(crate) fn update_queue_settings(
    queue_id: String,
    output_mode: OutputMode,
    file_scope: FileScope,
    target_version: String,
    state: tauri::State<'_, AppState>,
) -> EngineSnapshot {
    let mut data = state.lock();
    engine::update_queue_settings(
        &mut data,
        &queue_id,
        output_mode,
        file_scope,
        target_version,
    );
    crate::model::snapshot(&data)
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
    crate::model::snapshot(&data)
}

#[tauri::command]
pub(crate) fn remove_queue(queue_id: String, state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let mut data = state.lock();
    engine::remove_queue(&mut data, &queue_id);
    crate::model::snapshot(&data)
}

#[tauri::command]
pub(crate) fn clear_queues(state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let mut data = state.lock();
    engine::clear_queues(&mut data);
    crate::model::snapshot(&data)
}

#[tauri::command]
pub(crate) fn global_pause(state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let mut data = state.lock();
    engine::pause_all(&mut data);
    crate::model::snapshot(&data)
}

#[tauri::command]
pub(crate) fn global_resume(state: tauri::State<'_, AppState>) -> EngineSnapshot {
    let mut data = state.lock();
    engine::resume_all(&mut data);
    crate::model::snapshot(&data)
}

#[tauri::command]
pub(crate) fn global_start(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
) -> Result<EngineSnapshot, String> {
    scheduler::start_global(
        AppState {
            inner: state.inner.clone(),
        },
        progress_sink(app),
    );
    Ok(crate::model::snapshot(&state.lock()))
}

#[tauri::command]
pub(crate) fn detect_key(path: String) -> Result<Option<String>, String> {
    detect_key_from_path(&PathBuf::from(path))
}
