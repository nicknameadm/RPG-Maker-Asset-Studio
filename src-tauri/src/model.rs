use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Decrypt,
    Encrypt,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum OutputMode {
    Folder,
    Zip,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum FileScope {
    Encrypted,
    All,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum QueueStatus {
    Ready,
    Running,
    Paused,
    Completed,
    Cancelled,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    pub id: String,
    pub name: String,
    pub source: String,
    pub mode: Mode,
    pub target_version: String,
    pub output_mode: OutputMode,
    pub file_scope: FileScope,
    pub key: String,
    pub has_key: bool,
    pub key_provided: bool,
    pub output_path: Option<String>,
    pub uses_default_output: bool,
    pub status: QueueStatus,
    pub total: usize,
    pub processed: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineSnapshot {
    pub queues: Vec<QueueSnapshot>,
    pub global_paused: bool,
    pub global_running: bool,
    pub default_output_path: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProgressEvent {
    pub(crate) queue_id: String,
    pub(crate) snapshot: QueueSnapshot,
    pub(crate) file: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub(crate) enum TaskState {
    Pending,
    Processing,
    Success,
    Failed,
}

#[derive(Clone)]
pub(crate) struct Task {
    pub(crate) path: PathBuf,
    pub(crate) relative: String,
    pub(crate) copy_only: bool,
    pub(crate) state: TaskState,
}

pub(crate) struct Queue {
    pub(crate) view: QueueSnapshot,
    pub(crate) tasks: Vec<Task>,
    pub(crate) key: String,
    pub(crate) target_version: String,
    pub(crate) output_path: Option<PathBuf>,
    pub(crate) custom_output_path: bool,
    pub(crate) file_scope: FileScope,
    pub(crate) source_paths: Vec<PathBuf>,
    pub(crate) written_outputs: HashSet<PathBuf>,
}

#[derive(Default)]
pub(crate) struct EngineData {
    pub(crate) queues: Vec<Queue>,
    pub(crate) global_paused: bool,
    pub(crate) globally_paused_ids: Vec<String>,
    pub(crate) global_running: bool,
    pub(crate) global_generation: u64,
    pub(crate) global_restart_ids: HashSet<String>,
    pub(crate) active_workers: HashSet<String>,
    pub(crate) next_id: u64,
    pub(crate) default_output_path: Option<PathBuf>,
}

#[derive(Clone, Default)]
pub(crate) struct AppState {
    pub(crate) inner: Arc<Mutex<EngineData>>,
}

impl AppState {
    pub(crate) fn lock(&self) -> MutexGuard<'_, EngineData> {
        self.inner.lock().unwrap()
    }
}

pub(crate) fn snapshot(data: &EngineData) -> EngineSnapshot {
    EngineSnapshot {
        queues: data.queues.iter().map(|queue| queue.view.clone()).collect(),
        global_paused: data.global_paused,
        global_running: data.global_running,
        default_output_path: data
            .default_output_path
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
    }
}
