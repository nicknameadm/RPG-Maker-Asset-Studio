use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard},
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
    /// 仅保存掩码后的密钥；明文密钥只通过 `get_queue_key` 点对点返回。
    pub key_masked: String,
    pub has_key: bool,
    pub key_provided: bool,
    pub output_path: Option<String>,
    pub uses_default_output: bool,
    pub status: QueueStatus,
    pub total: usize,
    pub processed: usize,
    pub failed: usize,
    pub errors: Vec<String>,
    /// 最近一次修改该队列时的全局版本号，用于前端合并乱序事件。
    pub revision: u64,
    /// 目录是否仍在流式扫描入队（前端据此显示“扫描中”并禁止启动）。
    pub scanning: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineSnapshot {
    pub revision: u64,
    pub queues: Vec<QueueSnapshot>,
    pub global_paused: bool,
    pub global_running: bool,
    pub default_output_path: Option<String>,
}

/// 进度事件只携带发生变化的字段，避免每个批次都克隆并广播整个队列快照。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueueDelta {
    pub(crate) revision: u64,
    pub(crate) status: QueueStatus,
    pub(crate) total: usize,
    pub(crate) processed: usize,
    pub(crate) failed: usize,
    /// `None` 表示错误列表没有变化；`Some` 为完整列表（重置时为空数组）。
    pub(crate) errors: Option<Vec<String>>,
    /// 目录是否仍在扫描；扫描完成时通过增量事件变为 false。
    pub(crate) scanning: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProgressEvent {
    pub(crate) revision: u64,
    pub(crate) queue_id: String,
    pub(crate) delta: QueueDelta,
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
    /// 路径与相对路径在批调度、重试与统计之间共享，避免反复分配字符串。
    pub(crate) path: Arc<PathBuf>,
    pub(crate) relative: Arc<str>,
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
    /// 目录仍在流式扫描中；worker 在扫描结束前不会把空 Pending 判定为完成。
    pub(crate) scanning: bool,
}

impl Queue {
    pub(crate) fn delta(&self, include_errors: bool) -> QueueDelta {
        QueueDelta {
            revision: self.view.revision,
            status: self.view.status.clone(),
            total: self.view.total,
            processed: self.view.processed,
            failed: self.view.failed,
            errors: include_errors.then(|| self.view.errors.clone()),
            scanning: self.view.scanning,
        }
    }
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
    pub(crate) revision: u64,
}

impl EngineData {
    pub(crate) fn bump_revision(&mut self) -> u64 {
        self.revision = self.revision.saturating_add(1);
        self.revision
    }

    /// 提升全局版本号并同步到指定队列，返回新版本号。
    pub(crate) fn touch_queue(&mut self, index: usize) -> u64 {
        let revision = self.bump_revision();
        if let Some(queue) = self.queues.get_mut(index) {
            queue.view.revision = revision;
        }
        revision
    }

    /// 提升全局版本号并同步到所有队列，适用于全局设置变更。
    pub(crate) fn touch_all(&mut self) -> u64 {
        let revision = self.bump_revision();
        for queue in &mut self.queues {
            queue.view.revision = revision;
        }
        revision
    }
}

#[derive(Clone, Default)]
pub(crate) struct AppState {
    pub(crate) inner: Arc<Mutex<EngineData>>,
    /// 状态变化通知：替代 worker / scheduler 的固定间隔 sleep 轮询。
    pub(crate) changed: Arc<Condvar>,
}

impl AppState {
    pub(crate) fn lock(&self) -> MutexGuard<'_, EngineData> {
        self.inner.lock().unwrap()
    }

    pub(crate) fn notify_changed(&self) {
        self.changed.notify_all();
    }

    pub(crate) fn wait<'a>(&self, guard: MutexGuard<'a, EngineData>) -> MutexGuard<'a, EngineData> {
        self.changed.wait(guard).unwrap()
    }
}

pub(crate) fn snapshot(data: &EngineData) -> EngineSnapshot {
    EngineSnapshot {
        revision: data.revision,
        queues: data.queues.iter().map(|queue| queue.view.clone()).collect(),
        global_paused: data.global_paused,
        global_running: data.global_running,
        default_output_path: data
            .default_output_path
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
    }
}

/// 快照中只暴露密钥掩码：保留首尾各 2 位用于辨认，短密钥完全隐藏。
pub(crate) fn mask_key(key: &str) -> String {
    let trimmed = key.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    match chars.len() {
        0 => String::new(),
        1..=6 => "••••••".to_string(),
        length => {
            let head: String = chars[..2].iter().collect();
            let tail: String = chars[length - 2..].iter().collect();
            format!("{head}••••{tail}")
        }
    }
}
