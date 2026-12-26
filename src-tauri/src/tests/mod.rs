mod engine_tests;
mod processing_tests;
mod sources_tests;
mod worker_tests;

use std::{path::PathBuf, sync::Arc};

use crate::model::{Mode, OutputMode, Queue, QueueSnapshot, QueueStatus, Task, TaskState};

pub(super) fn make_task(name: &str, state: TaskState) -> Task {
    Task {
        path: Arc::new(PathBuf::from(name)),
        relative: Arc::from(name),
        copy_only: false,
        state,
    }
}

pub(super) fn make_queue(
    id: &str,
    name: &str,
    output_mode: OutputMode,
    status: QueueStatus,
    tasks: Vec<Task>,
) -> Queue {
    let total = tasks.len();
    let processed = tasks
        .iter()
        .filter(|task| task.state != TaskState::Pending)
        .count();
    let failed = tasks
        .iter()
        .filter(|task| task.state == TaskState::Failed)
        .count();
    Queue {
        view: QueueSnapshot {
            id: id.to_string(),
            name: name.to_string(),
            source: name.to_string(),
            mode: Mode::Decrypt,
            target_version: "mv".to_string(),
            output_mode,
            file_scope: crate::model::FileScope::Encrypted,
            key_masked: String::new(),
            has_key: false,
            key_provided: false,
            output_path: None,
            uses_default_output: false,
            status,
            total,
            processed,
            failed,
            errors: Vec::new(),
            revision: 0,
            scanning: false,
        },
        tasks,
        key: String::new(),
        target_version: "mv".to_string(),
        output_path: None,
        custom_output_path: false,
        file_scope: crate::model::FileScope::Encrypted,
        source_paths: Vec::new(),
        written_outputs: Default::default(),
        scanning: false,
    }
}
