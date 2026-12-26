use std::path::PathBuf;

use super::{make_queue, make_task};
use crate::{
    engine::{self, StartOutcome},
    model::{EngineData, EngineSnapshot, OutputMode, ProgressEvent, QueueStatus, TaskState},
};

#[test]
fn queue_events_use_camel_case_for_frontend_fields() {
    let queue = make_queue(
        "queue-1",
        "TestGame",
        OutputMode::Folder,
        QueueStatus::Running,
        vec![
            make_task("TestGame/data/System.json", TaskState::Success),
            make_task("TestGame/img/Clouds.png", TaskState::Pending),
        ],
    );
    // 进度事件只携带增量，不再包含完整队列快照。
    let delta = queue.delta(false);
    let event = serde_json::to_value(ProgressEvent {
        revision: delta.revision,
        queue_id: "queue-1".to_string(),
        delta: delta.clone(),
        file: Some("TestGame/data/System.json".to_string()),
    })
    .unwrap();
    assert_eq!(event["queueId"], "queue-1");
    assert_eq!(event["delta"]["processed"], 1);
    assert_eq!(event["delta"]["total"], 2);
    assert_eq!(event["delta"]["status"], "running");
    assert_eq!(event["delta"]["scanning"], false);
    assert!(event["delta"]["errors"].is_null());
    assert_eq!(event["file"], "TestGame/data/System.json");
    assert!(serde_json::to_value(&queue.view).unwrap().get("key").is_none());
    assert!(queue.delta(true).errors.is_some());

    let engine = EngineSnapshot {
        revision: 7,
        queues: vec![queue.view],
        global_paused: false,
        global_running: true,
        default_output_path: None,
    };
    let value = serde_json::to_value(engine).unwrap();
    assert_eq!(value["revision"], 7);
    assert_eq!(value["globalPaused"], false);
    assert_eq!(value["globalRunning"], true);
    assert_eq!(value["queues"][0]["outputMode"], "folder");
    assert_eq!(value["queues"][0]["targetVersion"], "mv");
    assert_eq!(value["queues"][0]["fileScope"], "encrypted");
    assert_eq!(value["queues"][0]["keyProvided"], false);
    assert_eq!(value["queues"][0]["keyMasked"], "");
    assert_eq!(value["queues"][0]["outputPath"], serde_json::Value::Null);
    assert_eq!(value["queues"][0]["scanning"], false);
}

#[test]
fn queue_keys_are_masked_in_snapshots_and_plaintext_is_opt_in() {
    let mut data = EngineData::default();
    let mut queue = make_queue(
        "q-key",
        "Game",
        OutputMode::Folder,
        QueueStatus::Ready,
        vec![],
    );
    data.queues.push(queue);

    engine::update_queue_key(&mut data, "q-key", "0123456789abcdef");
    let snapshot = crate::model::snapshot(&data);
    let json = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(json["queues"][0]["keyMasked"], "01••••ef");
    // 显式保存过的密钥标记为 keyProvided，但明文本身只通过 get_queue_key 按需返回。
    assert_eq!(json["queues"][0]["keyProvided"], true);
    assert!(json["queues"][0].get("key").is_none());
    assert_eq!(engine::queue_key(&data, "q-key").unwrap(), "0123456789abcdef");
    assert!(engine::queue_key(&data, "missing").is_err());
    assert_eq!(crate::model::mask_key("123456"), "••••••");
    assert_eq!(crate::model::mask_key(""), "");

    // 队列对象的内部明文供 worker 使用，但不能出现在公开快照里。
    queue = make_queue("q-empty", "Empty", OutputMode::Folder, QueueStatus::Ready, vec![]);
    data.queues.push(queue);
    assert!(engine::queue_key(&data, "q-empty").unwrap().is_empty());
}

#[test]
fn discarded_zip_resets_successful_tasks_for_a_complete_retry() {
    let mut queue = make_queue(
        "queue-zip",
        "归档",
        OutputMode::Zip,
        QueueStatus::Cancelled,
        vec![
            make_task("success-a.rpgmvp", TaskState::Success),
            make_task("failed.rpgmvp", TaskState::Failed),
            make_task("pending.rpgmvp", TaskState::Pending),
        ],
    );
    queue.view.errors.push("失败项".to_string());

    engine::reset_successful_zip_tasks(&mut queue);

    assert!(queue.tasks[0].state == TaskState::Pending);
    assert!(queue.tasks[1].state == TaskState::Failed);
    assert!(queue.tasks[2].state == TaskState::Pending);
    assert_eq!(queue.view.processed, 1);
    assert_eq!(queue.view.failed, 1);
}

#[test]
fn restarting_cancelled_zip_resets_every_task_and_error() {
    let mut queue = make_queue(
        "queue-zip",
        "归档",
        OutputMode::Zip,
        QueueStatus::Cancelled,
        vec![
            make_task("success.rpgmvp", TaskState::Pending),
            make_task("failed.rpgmvp", TaskState::Failed),
        ],
    );
    queue.view.errors.push("失败项".to_string());

    engine::reset_cancelled_zip_tasks(&mut queue);

    assert!(
        queue
            .tasks
            .iter()
            .all(|task| task.state == TaskState::Pending)
    );
    assert_eq!(queue.view.processed, 0);
    assert_eq!(queue.view.failed, 0);
    assert!(queue.view.errors.is_empty());
}

#[test]
fn cancelling_folder_queue_returns_processing_tasks_to_pending() {
    let mut queue = make_queue(
        "queue-folder",
        "目录",
        OutputMode::Folder,
        QueueStatus::Cancelled,
        vec![
            make_task("processing.png", TaskState::Processing),
            make_task("success.png", TaskState::Success),
            make_task("pending.png", TaskState::Pending),
        ],
    );
    queue.view.processed = 2;

    engine::reset_cancelled_folder_tasks(&mut queue);

    assert_eq!(queue.tasks[0].state, TaskState::Pending);
    assert_eq!(queue.tasks[1].state, TaskState::Success);
    assert_eq!(queue.tasks[2].state, TaskState::Pending);
}

#[test]
fn retry_failed_requeues_failed_tasks_and_keeps_successful_work() {
    let mut data = EngineData::default();
    let mut queue = make_queue(
        "queue-1",
        "TestGame",
        OutputMode::Folder,
        QueueStatus::Completed,
        vec![
            make_task("ok.rpgmvp", TaskState::Success),
            make_task("bad.rpgmvp", TaskState::Failed),
        ],
    );
    queue.view.processed = 2;
    queue.view.failed = 1;
    queue.view.errors.push("bad.rpgmvp：失败".to_string());
    queue.key = "old-key".to_string();
    data.queues.push(queue);

    engine::retry_failed(&mut data, "queue-1", "new-key");

    let queue = &data.queues[0];
    assert_eq!(queue.view.status, QueueStatus::Ready);
    assert_eq!(queue.view.processed, 1);
    assert_eq!(queue.view.failed, 0);
    assert!(queue.view.errors.is_empty());
    assert_eq!(queue.key, "new-key");
    assert_eq!(queue.tasks[0].state, TaskState::Success);
    assert_eq!(queue.tasks[1].state, TaskState::Pending);

    engine::retry_failed(&mut data, "queue-1", "   ");
    assert_eq!(data.queues[0].key, "new-key");
    engine::retry_failed(&mut data, "missing", "ignored");
}

#[test]
fn queue_controls_only_apply_to_eligible_statuses() {
    let mut data = EngineData::default();
    data.queues.push(make_queue(
        "q-running",
        "Running",
        OutputMode::Folder,
        QueueStatus::Running,
        vec![make_task("a.rpgmvp", TaskState::Pending)],
    ));
    data.queues.push(make_queue(
        "q-paused",
        "Paused",
        OutputMode::Folder,
        QueueStatus::Paused,
        Vec::new(),
    ));
    data.queues.push(make_queue(
        "q-ready",
        "Ready",
        OutputMode::Folder,
        QueueStatus::Ready,
        Vec::new(),
    ));

    engine::cancel_queue(&mut data, "q-ready");
    engine::pause_queue(&mut data, "q-paused");
    engine::resume_queue(&mut data, "q-running");
    assert_eq!(data.queues[0].view.status, QueueStatus::Running);
    assert_eq!(data.queues[1].view.status, QueueStatus::Paused);
    assert_eq!(data.queues[2].view.status, QueueStatus::Ready);

    engine::pause_queue(&mut data, "q-running");
    assert_eq!(data.queues[0].view.status, QueueStatus::Paused);
    engine::resume_queue(&mut data, "q-running");
    assert_eq!(data.queues[0].view.status, QueueStatus::Running);
    engine::cancel_queue(&mut data, "q-running");
    assert_eq!(data.queues[0].view.status, QueueStatus::Cancelled);

    engine::remove_queue(&mut data, "q-running");
    engine::remove_queue(&mut data, "q-paused");
    let ids: Vec<_> = data
        .queues
        .iter()
        .map(|queue| queue.view.id.as_str())
        .collect();
    assert_eq!(ids, vec!["q-ready"]);
}

#[test]
fn global_pause_resumes_only_the_queues_it_paused() {
    let mut data = EngineData::default();
    for (id, status) in [
        ("q-running-a", QueueStatus::Running),
        ("q-running-b", QueueStatus::Running),
        ("q-paused", QueueStatus::Paused),
        ("q-ready", QueueStatus::Ready),
    ] {
        data.queues
            .push(make_queue(id, id, OutputMode::Folder, status, Vec::new()));
    }

    engine::pause_all(&mut data);

    assert!(data.global_paused);
    assert_eq!(data.queues[0].view.status, QueueStatus::Paused);
    assert_eq!(data.queues[1].view.status, QueueStatus::Paused);
    assert_eq!(data.queues[2].view.status, QueueStatus::Paused);
    assert_eq!(data.queues[3].view.status, QueueStatus::Ready);
    assert_eq!(
        data.globally_paused_ids,
        vec!["q-running-a".to_string(), "q-running-b".to_string()]
    );

    engine::cancel_queue(&mut data, "q-running-b");
    engine::resume_all(&mut data);

    assert!(!data.global_paused);
    assert_eq!(data.queues[0].view.status, QueueStatus::Running);
    assert_eq!(data.queues[1].view.status, QueueStatus::Cancelled);
    assert_eq!(data.queues[2].view.status, QueueStatus::Paused);
    assert_eq!(data.queues[3].view.status, QueueStatus::Ready);
    assert!(data.globally_paused_ids.is_empty());
}

#[test]
fn prepare_queue_start_validates_status_and_resets_cancelled_zip() {
    let mut data = EngineData::default();
    data.queues.push(make_queue(
        "q-folder",
        "TestGame",
        OutputMode::Folder,
        QueueStatus::Ready,
        vec![make_task("a.rpgmvp", TaskState::Pending)],
    ));
    engine::set_output_path(&mut data, "q-folder", "out");

    assert_eq!(
        engine::prepare_queue_start(&mut data, "q-folder").unwrap(),
        StartOutcome::SpawnWorker
    );
    assert_eq!(data.queues[0].view.status, QueueStatus::Running);
    assert_eq!(data.queues[0].output_path, Some(PathBuf::from("out")));

    assert_eq!(
        engine::prepare_queue_start(&mut data, "q-folder").unwrap(),
        StartOutcome::AlreadyRunning
    );
    assert_eq!(data.queues[0].output_path, Some(PathBuf::from("out")));
    assert!(engine::prepare_queue_start(&mut data, "missing").is_err());

    let mut completed = EngineData::default();
    completed.queues.push(make_queue(
        "q-completed",
        "Done",
        OutputMode::Folder,
        QueueStatus::Completed,
        Vec::new(),
    ));
    let error = engine::prepare_queue_start(&mut completed, "q-completed").unwrap_err();
    assert!(error.contains("队列已经完成"));

    let mut cancelled_zip = EngineData::default();
    let mut queue = make_queue(
        "q-zip",
        "Archive",
        OutputMode::Zip,
        QueueStatus::Cancelled,
        vec![
            make_task("a.rpgmvp", TaskState::Success),
            make_task("b.rpgmvp", TaskState::Failed),
        ],
    );
    queue.view.errors.push("b.rpgmvp：失败".to_string());
    queue.key = "kept-key".to_string();
    queue.output_path = Some(PathBuf::from("out/archive.zip"));
    queue.view.output_path = Some("out/archive.zip".to_string());
    cancelled_zip.queues.push(queue);

    assert_eq!(
        engine::prepare_queue_start(&mut cancelled_zip, "q-zip").unwrap(),
        StartOutcome::SpawnWorker
    );
    let queue = &cancelled_zip.queues[0];
    assert_eq!(queue.view.status, QueueStatus::Running);
    assert_eq!(queue.view.processed, 0);
    assert_eq!(queue.view.failed, 0);
    assert!(queue.view.errors.is_empty());
    assert_eq!(queue.key, "kept-key");
    assert!(
        queue
            .tasks
            .iter()
            .all(|task| task.state == TaskState::Pending)
    );
}

#[test]
fn queue_output_location_is_independent_and_required_before_start() {
    let mut data = EngineData::default();
    data.queues.push(make_queue(
        "q-zip",
        "TestGame",
        OutputMode::Zip,
        QueueStatus::Ready,
        vec![make_task("a.png", TaskState::Pending)],
    ));
    data.queues.push(make_queue(
        "q-folder",
        "FolderGame",
        OutputMode::Folder,
        QueueStatus::Ready,
        vec![make_task("b.png", TaskState::Pending)],
    ));

    assert_eq!(
        engine::prepare_queue_start(&mut data, "q-zip").unwrap_err(),
        "未选择输出位置"
    );
    engine::set_output_path(&mut data, "q-zip", "D:/output");
    engine::prepare_queue_start(&mut data, "q-zip").unwrap();

    assert_eq!(
        data.queues[0].output_path,
        Some(PathBuf::from("D:/output/TestGame.zip"))
    );
    assert_eq!(data.queues[1].output_path, None);
    assert!(engine::prepare_queue_start(&mut data, "q-folder").is_err());
}

#[test]
fn default_output_applies_to_queues_and_custom_location_stays_independent() {
    let mut data = EngineData::default();
    engine::set_default_output_path(&mut data, "D:/default");
    data.queues.push(make_queue(
        "q-default",
        "DefaultGame",
        OutputMode::Zip,
        QueueStatus::Ready,
        vec![make_task("a.png", TaskState::Pending)],
    ));
    data.queues.push(make_queue(
        "q-custom",
        "CustomGame",
        OutputMode::Folder,
        QueueStatus::Ready,
        vec![make_task("b.png", TaskState::Pending)],
    ));
    engine::set_default_output_path(&mut data, "D:/default");
    engine::set_output_path(&mut data, "q-custom", "E:/custom");
    engine::set_default_output_path(&mut data, "F:/new-default");

    assert_eq!(
        data.queues[0].output_path,
        Some(PathBuf::from("F:/new-default/DefaultGame.zip"))
    );
    assert!(data.queues[0].view.uses_default_output);
    assert_eq!(data.queues[1].output_path, Some(PathBuf::from("E:/custom")));
    assert!(!data.queues[1].view.uses_default_output);
}

#[test]
fn queue_output_mode_and_target_can_change_before_processing() {
    let mut data = EngineData {
        default_output_path: Some(PathBuf::from("D:/default")),
        ..EngineData::default()
    };
    let mut queue = make_queue(
        "q-edit",
        "Game",
        OutputMode::Folder,
        QueueStatus::Ready,
        vec![make_task("a.png", TaskState::Pending)],
    );
    queue.output_path = Some(PathBuf::from("D:/default"));
    data.queues.push(queue);

    // 修改文件范围会触发扫描；这里直接提供锁外扫描的结果并校验收敛。
    let scan = engine::execute_settings_scan(match engine::plan_settings_update(
        &data,
        "q-edit",
        &crate::model::FileScope::All,
    ) {
        engine::SettingsPlan::Rescan(rescan) => rescan,
        _ => panic!("expected rescan plan"),
    });
    assert_eq!(scan.0, "q-edit");
    engine::apply_queue_settings(
        &mut data,
        "q-edit",
        OutputMode::Zip,
        crate::model::FileScope::All,
        "mz".to_string(),
        Some((scan.1, scan.2)),
    );
    assert_eq!(data.queues[0].view.output_mode, OutputMode::Zip);
    assert_eq!(data.queues[0].view.file_scope, crate::model::FileScope::All);
    assert_eq!(data.queues[0].target_version, "mz");
    assert_eq!(
        data.queues[0].output_path,
        Some(PathBuf::from("D:/default/Game.zip"))
    );
}

#[test]
fn running_queue_properties_are_locked() {
    let mut data = EngineData::default();
    let queue = make_queue(
        "q-running-edit",
        "Game",
        OutputMode::Folder,
        QueueStatus::Running,
        vec![make_task("a.png", TaskState::Processing)],
    );
    data.queues.push(queue);
    assert!(matches!(
        engine::plan_settings_update(&data, "q-running-edit", &crate::model::FileScope::All),
        engine::SettingsPlan::Invalid
    ));
    engine::apply_queue_settings(
        &mut data,
        "q-running-edit",
        OutputMode::Zip,
        crate::model::FileScope::All,
        "mz".to_string(),
        None,
    );
    engine::update_queue_key(&mut data, "q-running-edit", "new-key");

    assert_eq!(data.queues[0].view.output_mode, OutputMode::Folder);
    assert_eq!(
        data.queues[0].view.file_scope,
        crate::model::FileScope::Encrypted
    );
    assert_eq!(data.queues[0].target_version, "mv");
    assert!(data.queues[0].key.is_empty());
}

#[test]
fn cancelled_queue_cannot_start_until_its_worker_has_stopped() {
    let mut data = EngineData::default();
    data.queues.push(make_queue(
        "q-cancelled",
        "Game",
        OutputMode::Folder,
        QueueStatus::Cancelled,
        vec![make_task("a.png", TaskState::Pending)],
    ));
    data.active_workers.insert("q-cancelled".to_string());

    assert!(engine::prepare_queue_start(&mut data, "q-cancelled").is_err());

    data.active_workers.remove("q-cancelled");
    engine::set_output_path(&mut data, "q-cancelled", "out");
    assert_eq!(
        engine::prepare_queue_start(&mut data, "q-cancelled").unwrap(),
        StartOutcome::SpawnWorker
    );
}

#[test]
fn removing_paused_queue_is_allowed_and_running_queue_is_kept() {
    let mut data = EngineData::default();
    data.queues.push(make_queue(
        "q-paused",
        "Paused",
        OutputMode::Folder,
        QueueStatus::Paused,
        Vec::new(),
    ));
    data.queues.push(make_queue(
        "q-running",
        "Running",
        OutputMode::Folder,
        QueueStatus::Running,
        Vec::new(),
    ));

    engine::remove_queue(&mut data, "q-paused");

    assert_eq!(data.queues.len(), 1);
    assert_eq!(data.queues[0].view.id, "q-running");
}

#[test]
fn global_batch_selects_startable_queues_and_builds_output_paths() {
    let mut data = EngineData::default();
    for (id, name, output_mode, status) in [
        (
            "q-ready",
            "ReadyGame",
            OutputMode::Folder,
            QueueStatus::Ready,
        ),
        (
            "q-cancelled",
            "ZipGame",
            OutputMode::Zip,
            QueueStatus::Cancelled,
        ),
        (
            "q-completed",
            "Done",
            OutputMode::Folder,
            QueueStatus::Completed,
        ),
        (
            "q-running",
            "Running",
            OutputMode::Folder,
            QueueStatus::Running,
        ),
        (
            "q-paused",
            "Paused",
            OutputMode::Folder,
            QueueStatus::Paused,
        ),
    ] {
        data.queues
            .push(make_queue(id, name, output_mode, status, Vec::new()));
    }
    engine::set_output_path(&mut data, "q-ready", "out");
    engine::set_output_path(&mut data, "q-cancelled", "out");

    let (generation, ids) = engine::begin_global_batch(&mut data).unwrap();
    assert_eq!(ids, vec!["q-ready", "q-cancelled"]);
    assert_eq!(data.queues[1].view.status, QueueStatus::Cancelled);
    assert!(engine::queue_ready_for_global_start(&data, "q-cancelled"));
    assert!(data.global_running);
    assert!(!data.global_paused);
    assert!(engine::begin_global_batch(&mut data).is_none());

    assert!(!engine::queue_finished(&data, "q-ready"));
    assert!(engine::queue_finished(&data, "q-completed"));
    assert!(engine::queue_finished(&data, "missing"));

    engine::finish_global_batch(&mut data, generation);
    assert!(!data.global_running);
}

#[test]
fn cancelling_a_queue_finishes_global_batch_and_allows_a_later_restart() {
    let mut data = EngineData::default();
    data.queues.push(make_queue(
        "q-running",
        "Running",
        OutputMode::Folder,
        QueueStatus::Ready,
        Vec::new(),
    ));
    engine::set_output_path(&mut data, "q-running", "out");
    let (_, ids) = engine::begin_global_batch(&mut data).unwrap();
    engine::prepare_queue_start(&mut data, "q-running").unwrap();
    engine::cancel_queue(&mut data, "q-running");

    assert_eq!(ids, vec!["q-running"]);
    assert!(engine::queue_finished(&data, "q-running"));
    assert!(!engine::queue_ready_for_global_start(&data, "q-running"));
    engine::finish_global_batch(&mut data, 1);
    assert!(!data.global_running);
    data.active_workers.remove("q-running");
    assert_eq!(
        engine::prepare_queue_start(&mut data, "q-running").unwrap(),
        StartOutcome::SpawnWorker
    );
}

#[test]
fn accepting_no_global_batch_keeps_the_batch_idle() {
    let mut data = EngineData::default();
    data.queues.push(make_queue(
        "q-completed",
        "Done",
        OutputMode::Folder,
        QueueStatus::Completed,
        Vec::new(),
    ));

    assert!(engine::begin_global_batch(&mut data).is_none());
    assert!(!data.global_running);
    assert_eq!(data.global_generation, 0);
}

#[test]
fn clearing_queues_resets_global_state_and_invalidates_the_previous_batch() {
    let mut data = EngineData::default();
    data.queues.push(make_queue(
        "q-running",
        "Running",
        OutputMode::Zip,
        QueueStatus::Running,
        vec![make_task("a.rpgmvp", TaskState::Success)],
    ));
    data.queues.push(make_queue(
        "q-paused",
        "Paused",
        OutputMode::Folder,
        QueueStatus::Paused,
        Vec::new(),
    ));
    data.queues.push(make_queue(
        "q-ready",
        "Ready",
        OutputMode::Folder,
        QueueStatus::Ready,
        Vec::new(),
    ));
    let (old_generation, ids) = engine::begin_global_batch(&mut data).unwrap();
    assert_eq!(ids, vec!["q-ready"]);
    engine::pause_all(&mut data);
    assert!(data.global_running);
    assert!(data.global_paused);
    assert_eq!(data.globally_paused_ids, vec!["q-running".to_string()]);

    engine::clear_queues(&mut data);

    assert!(data.queues.is_empty());
    assert!(!data.global_paused);
    assert!(!data.global_running);
    assert!(data.globally_paused_ids.is_empty());
    assert_ne!(data.global_generation, old_generation);

    data.queues.push(make_queue(
        "q-new",
        "New",
        OutputMode::Folder,
        QueueStatus::Ready,
        Vec::new(),
    ));
    let (new_generation, ids) = engine::begin_global_batch(&mut data).unwrap();
    assert_eq!(ids, vec!["q-new"]);
    assert_ne!(new_generation, old_generation);

    engine::finish_global_batch(&mut data, old_generation);
    assert!(data.global_running);
    engine::finish_global_batch(&mut data, new_generation);
    assert!(!data.global_running);
}

#[test]
fn deduplicate_tasks_prefers_transforms_and_native_versions() {
    use std::sync::Arc;

    use crate::model::{Mode, Task};

    let task = |path: &str, relative: &str, copy_only: bool| Task {
        path: Arc::new(PathBuf::from(path)),
        relative: Arc::from(relative),
        copy_only,
        state: TaskState::Pending,
    };

    let mut decrypt_tasks = vec![
        task("input/TestGame/hero.png", "TestGame/hero.png", true),
        task(
            "input/TestGame/hero.rpgmvp",
            "TestGame/hero.rpgmvp",
            false,
        ),
        task("input/TestGame/hero.png_", "TestGame/hero.png_", false),
    ];
    engine::deduplicate_tasks(&mut decrypt_tasks, &Mode::Decrypt, "mv");
    assert_eq!(decrypt_tasks.len(), 1);
    assert_eq!(decrypt_tasks[0].relative.as_ref(), "TestGame/hero.rpgmvp");

    let mut mz_tasks = vec![
        task("input/TestGame/hero.png", "TestGame/hero.png", true),
        task(
            "input/TestGame/hero.rpgmvp",
            "TestGame/hero.rpgmvp",
            false,
        ),
        task("input/TestGame/hero.png_", "TestGame/hero.png_", false),
    ];
    engine::deduplicate_tasks(&mut mz_tasks, &Mode::Decrypt, "mz");
    assert_eq!(mz_tasks.len(), 1);
    assert_eq!(mz_tasks[0].relative.as_ref(), "TestGame/hero.png_");

    let mut encrypt_tasks = vec![
        task("input/TestGame/hero.png", "TestGame/hero.png", false),
        task("input/TestGame/hero.png_", "TestGame/hero.png_", true),
    ];
    engine::deduplicate_tasks(&mut encrypt_tasks, &Mode::Encrypt, "mz");
    assert_eq!(encrypt_tasks.len(), 1);
    assert_eq!(encrypt_tasks[0].relative.as_ref(), "TestGame/hero.png");

    let mut mv_encrypt_tasks = vec![
        task("input/TestGame/hero.png", "TestGame/hero.png", false),
        task("input/TestGame/hero.png_", "TestGame/hero.png_", true),
    ];
    engine::deduplicate_tasks(&mut mv_encrypt_tasks, &Mode::Encrypt, "mv");
    assert_eq!(mv_encrypt_tasks.len(), 2);
}
