use std::{
    collections::HashSet,
    fs::{self, File},
    io::{BufWriter, Read, Write},
    path::Path,
    sync::{Arc, Mutex},
    time::Instant,
};

use tempfile::tempdir;

use super::{make_queue, make_task};
use crate::{
    engine,
    model::{AppState, Mode, OutputMode, Queue, QueueDelta, QueueStatus, Task, TaskState},
    processing::stream_transform,
    scheduler,
    worker::{self, ProgressSink, zip_compression},
};

type RecordedEvent = (String, QueueDelta, Option<String>);

#[derive(Clone, Default)]
struct RecordingSink {
    events: Arc<Mutex<Vec<RecordedEvent>>>,
}

impl RecordingSink {
    fn events(&self) -> Vec<RecordedEvent> {
        self.events.lock().unwrap().clone()
    }
}

impl ProgressSink for RecordingSink {
    fn emit(&self, queue_id: &str, delta: QueueDelta, file: Option<String>) {
        self.events
            .lock()
            .unwrap()
            .push((queue_id.to_string(), delta, file));
    }

    fn emit_engine_state(&self, _: crate::model::EngineSnapshot) {}
}

const KEY: &str = "00112233445566778899aabbccddeeff";

fn write_file(path: &Path, content: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn task_for(path: &Path, relative: &str) -> Task {
    Task {
        path: Arc::new(path.to_path_buf()),
        relative: Arc::from(relative),
        copy_only: false,
        state: TaskState::Pending,
    }
}

fn copy_task_for(path: &Path, relative: &str) -> Task {
    Task {
        path: Arc::new(path.to_path_buf()),
        relative: Arc::from(relative),
        copy_only: true,
        state: TaskState::Pending,
    }
}

fn state_with(queue: Queue) -> AppState {
    let state = AppState::default();
    state.lock().queues.push(queue);
    state
}

fn prepare_and_run(
    state: &AppState,
    queue_id: &str,
    output: &Path,
    key: Option<&str>,
) -> RecordingSink {
    {
        let mut data = state.lock();
        engine::set_output_path(&mut data, queue_id, &output.to_string_lossy());
        engine::prepare_queue_start(&mut data, queue_id).unwrap();
        if let Some(key) = key {
            data.queues[0].key = key.to_string();
        }
    }
    let sink = RecordingSink::default();
    worker::run_queue(state.clone(), queue_id.to_string(), Arc::new(sink.clone()));
    sink
}

#[test]
fn scheduler_restarts_cancelled_queue_after_previous_worker_exits() {
    let queue = make_queue(
        "restart",
        "Restart",
        OutputMode::Folder,
        QueueStatus::Cancelled,
        Vec::new(),
    );
    let state = state_with(queue);
    state.lock().queues[0].output_path = Some(std::path::PathBuf::from("output"));
    state.lock().active_workers.insert("restart".to_string());
    let old_worker_state = state.clone();
    let old_worker = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(40));
        {
            let mut data = old_worker_state.lock();
            data.active_workers.remove("restart");
        }
        // 真实 worker 在 WorkerRegistration::drop 中通知等待者；测试中的旧 worker 也需照做。
        old_worker_state.notify_changed();
    });
    let sink = Arc::new(RecordingSink::default());

    scheduler::start_queue(state.clone(), "restart".to_string(), sink).unwrap();
    old_worker.join().unwrap();

    for _ in 0..100 {
        let data = state.lock();
        if data.queues[0].view.status == QueueStatus::Completed
            && !data.active_workers.contains("restart")
        {
            return;
        }
        drop(data);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("取消队列未能在旧 worker 退出后重新完成");
}

#[test]
fn cancelled_folder_queue_removes_its_outputs_and_keeps_other_files() {
    let directory = tempdir().unwrap();
    let output = directory.path().join("output");
    let queue_file = output.join("TestGame/data/Map001.json");
    let unrelated_file = output.join("keep.txt");
    write_file(&queue_file, b"queue output");
    write_file(&unrelated_file, b"keep this");

    let mut queue = make_queue(
        "cancel-folder",
        "TestGame",
        OutputMode::Folder,
        QueueStatus::Cancelled,
        vec![make_task("input/Map001.json", TaskState::Success)],
    );
    queue.output_path = Some(output.clone());
    queue.written_outputs.insert(queue_file.clone());
    let state = state_with(queue);
    let sink = Arc::new(RecordingSink::default());

    worker::run_queue(state.clone(), "cancel-folder".to_string(), sink.clone());

    assert!(!queue_file.exists());
    assert!(unrelated_file.exists());
    assert!(!output.join("TestGame/data").exists());
    assert_eq!(state.lock().queues[0].tasks[0].state, TaskState::Pending);
    assert_eq!(
        sink.events().last().unwrap().1.status,
        QueueStatus::Cancelled
    );
}

#[test]
fn global_batch_completion_emits_snapshot_with_global_running_cleared() {
    let queue = make_queue(
        "batch-cancelled",
        "BatchCancelled",
        OutputMode::Folder,
        QueueStatus::Cancelled,
        Vec::new(),
    );
    let state = state_with(queue);
    state.lock().queues[0].output_path = Some(std::path::PathBuf::from("output"));
    let sink = Arc::new(RecordingSink::default());
    scheduler::start_global(state.clone(), sink.clone());

    for _ in 0..100 {
        if !state.lock().global_running {
            assert_eq!(state.lock().queues[0].view.status, QueueStatus::Completed);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("全局批次没有结束");
}

#[test]
fn worker_decrypts_folder_queue_and_emits_completion() {
    let directory = tempdir().unwrap();
    let plain = b"0123456789abcdefpayload";
    let source = directory.path().join("plain.png");
    fs::write(&source, plain).unwrap();
    let mut encrypted = Vec::new();
    stream_transform(&source, &mut encrypted, &Mode::Encrypt, KEY, false).unwrap();
    let input = directory.path().join("input/TestGame/img/hero.rpgmvp");
    write_file(&input, &encrypted);
    let output = directory.path().join("output");
    let queue = make_queue(
        "queue-1",
        "TestGame",
        OutputMode::Folder,
        QueueStatus::Ready,
        vec![task_for(&input, "TestGame/img/hero.rpgmvp")],
    );
    let state = state_with(queue);

    let sink = prepare_and_run(&state, "queue-1", &output, Some(KEY));

    let data = state.lock();
    let queue = &data.queues[0];
    assert_eq!(queue.view.status, QueueStatus::Completed);
    assert_eq!(queue.view.processed, 1);
    assert_eq!(queue.view.failed, 0);
    assert!(queue.view.errors.is_empty());
    assert_eq!(queue.tasks[0].state, TaskState::Success);
    drop(data);
    assert_eq!(
        fs::read(output.join("TestGame/img/hero.png")).unwrap(),
        plain
    );

    let events = sink.events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].2.as_deref(), Some("TestGame/img/hero.rpgmvp"));
    assert_eq!(events[0].1.processed, 1);
    assert_eq!(events[1].1.status, QueueStatus::Completed);
    assert_eq!(events[1].2, None);
}

#[test]
fn folder_worker_pool_reuses_workers_across_multiple_batches() {
    let directory = tempdir().unwrap();
    let input = directory.path().join("input/TestGame");
    let output = directory.path().join("output");
    let mut tasks = Vec::new();
    for index in 0..17 {
        let source = input.join(format!("file-{index}.json"));
        write_file(&source, format!("resource-{index}").as_bytes());
        tasks.push(copy_task_for(
            &source,
            &format!("TestGame/file-{index}.json"),
        ));
    }
    let queue = make_queue(
        "queue-many",
        "TestGame",
        OutputMode::Folder,
        QueueStatus::Ready,
        tasks,
    );
    let state = state_with(queue);

    let sink = prepare_and_run(&state, "queue-many", &output, None);

    let data = state.lock();
    assert_eq!(data.queues[0].view.status, QueueStatus::Completed);
    assert_eq!(data.queues[0].view.processed, 17);
    assert!(
        data.queues[0]
            .tasks
            .iter()
            .all(|task| task.state == TaskState::Success)
    );
    drop(data);
    for index in 0..17 {
        assert_eq!(
            fs::read(output.join(format!("TestGame/file-{index}.json"))).unwrap(),
            format!("resource-{index}").as_bytes()
        );
    }
    let progress_events: Vec<_> = sink
        .events()
        .into_iter()
        .filter(|event| event.2.is_some())
        .collect();
    assert_eq!(progress_events.len(), 17);
    assert_eq!(progress_events.last().unwrap().1.processed, 17);
}

#[test]
fn worker_writes_zip_queue_and_renames_the_temporary_archive() {
    let directory = tempdir().unwrap();
    let first = directory.path().join("input/TestGame/a.png");
    let second = directory.path().join("input/TestGame/sub/b.png");
    write_file(&first, b"first-image");
    write_file(&second, b"second-image");
    let output_dir = directory.path().join("output");
    fs::create_dir_all(&output_dir).unwrap();
    let final_zip = output_dir.join("TestGame.zip");
    let queue = make_queue(
        "queue-zip",
        "TestGame",
        OutputMode::Zip,
        QueueStatus::Ready,
        vec![
            task_for(&first, "TestGame/a.png"),
            task_for(&second, "TestGame/sub/b.png"),
        ],
    );
    let state = state_with(queue);

    let sink = prepare_and_run(&state, "queue-zip", &output_dir, None);

    {
        let data = state.lock();
        let queue = &data.queues[0];
        assert_eq!(queue.view.status, QueueStatus::Completed);
        assert_eq!(queue.view.processed, 2);
        assert_eq!(queue.view.failed, 0);
        assert!(queue.view.errors.is_empty());
        assert!(
            queue
                .tasks
                .iter()
                .all(|task| task.state == TaskState::Success)
        );
    }
    assert!(final_zip.is_file());
    assert!(!output_dir.join("TestGame.zip.incomplete").exists());

    let mut archive = zip::ZipArchive::new(File::open(&final_zip).unwrap()).unwrap();
    let mut first_bytes = Vec::new();
    archive
        .by_name("TestGame/a.png")
        .unwrap()
        .read_to_end(&mut first_bytes)
        .unwrap();
    assert_eq!(first_bytes, b"first-image");
    let mut second_bytes = Vec::new();
    archive
        .by_name("TestGame/sub/b.png")
        .unwrap()
        .read_to_end(&mut second_bytes)
        .unwrap();
    assert_eq!(second_bytes, b"second-image");
    assert_eq!(
        archive.by_name("TestGame/a.png").unwrap().compression(),
        zip::CompressionMethod::Stored
    );

    let events = sink.events();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].1.processed, 1);
    assert_eq!(events[1].1.processed, 2);
    assert_eq!(events[2].1.status, QueueStatus::Completed);
    assert_eq!(events[2].2, None);
}

#[test]
fn worker_decrypt_all_files_skips_duplicate_zip_entries() {
    let directory = tempdir().unwrap();
    let source_plain = directory.path().join("plain-input.png");
    let plaintext = b"decrypted-pointer-image-payload";
    write_file(&source_plain, plaintext);
    let mut encrypted = Vec::new();
    stream_transform(&source_plain, &mut encrypted, &Mode::Encrypt, KEY, false).unwrap();
    let encrypted_path =
        directory
            .path()
            .join("input/TestGame/www/img/pictures/PointerGuu.rpgmvp");
    let plain_copy_path =
        directory
            .path()
            .join("input/TestGame/www/img/pictures/PointerGuu.png");
    write_file(&encrypted_path, &encrypted);
    write_file(&plain_copy_path, b"plain copy shadowed by the decrypted resource");

    let root = directory.path().join("input/TestGame");
    let groups = crate::sources::collect_source_groups(
        vec![root.to_string_lossy().into_owned()],
        &Mode::Decrypt,
        "",
        &crate::model::FileScope::All,
    );
    let mut data = crate::model::EngineData::default();
    engine::push_source_groups(
        &mut data,
        groups,
        &Mode::Decrypt,
        &OutputMode::Zip,
        "mv",
        &crate::model::FileScope::All,
    );
    assert_eq!(data.queues.len(), 1);
    assert_eq!(data.queues[0].view.total, 1);
    let queue_id = data.queues[0].view.id.clone();
    let state = AppState::default();
    state.lock().queues = data.queues;
    let output_dir = directory.path().join("output");
    fs::create_dir_all(&output_dir).unwrap();

    let sink = prepare_and_run(&state, &queue_id, &output_dir, Some(KEY));

    {
        let data = state.lock();
        let queue = &data.queues[0];
        assert_eq!(queue.view.status, QueueStatus::Completed);
        assert_eq!(queue.view.processed, 1);
        assert_eq!(queue.view.failed, 0);
        assert!(queue.view.errors.is_empty());
    }
    let final_zip = output_dir.join("TestGame.zip");
    let mut archive = zip::ZipArchive::new(File::open(final_zip).unwrap()).unwrap();
    assert_eq!(archive.len(), 1);
    let mut decrypted = Vec::new();
    archive
        .by_name("TestGame/www/img/pictures/PointerGuu.png")
        .unwrap()
        .read_to_end(&mut decrypted)
        .unwrap();
    assert_eq!(decrypted, plaintext);
    assert_eq!(
        sink.events().last().unwrap().1.status,
        QueueStatus::Completed
    );
}

#[test]
fn zip_compression_policy_stores_media_and_deflates_text() {
    assert_eq!(
        zip_compression("TestGame/img/Clouds.png_"),
        zip::CompressionMethod::Stored
    );
    assert_eq!(
        zip_compression("TestGame/audio/Battle.ogg"),
        zip::CompressionMethod::Stored
    );
    assert_eq!(
        zip_compression("TestGame/data/Map001.json"),
        zip::CompressionMethod::Deflated
    );
}

#[test]
#[ignore = "manual performance benchmark; run npm run bench:zip with RPG_BENCH_INPUT and RPG_BENCH_KEY set"]
fn benchmark_zip_compression_methods() {
    let game = Path::new(
        &std::env::var("RPG_BENCH_INPUT").expect("set RPG_BENCH_INPUT to an encrypted game folder"),
    )
    .to_path_buf();
    assert!(
        game.is_dir(),
        "benchmark input is not a folder: {}",
        game.display()
    );
    let workspace = game.parent().expect("benchmark folder must have a parent");
    let key = std::env::var("RPG_BENCH_KEY").expect("set RPG_BENCH_KEY to the game resource key");
    let full = std::env::var_os("RPG_BENCH_FULL").is_some();
    let mut tasks: Vec<_> = walkdir::WalkDir::new(&game)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter_map(|entry| {
            let extension = entry.path().extension()?.to_str()?.to_ascii_lowercase();
            matches!(
                extension.as_str(),
                "rpgmvp" | "png_" | "rpgmvo" | "ogg_" | "rpgmvm" | "m4a_"
            )
            .then(|| {
                (
                    entry.path().to_path_buf(),
                    entry
                        .path()
                        .strip_prefix(workspace)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                )
            })
        })
        .collect();
    assert!(
        !tasks.is_empty(),
        "benchmark input contains no encrypted assets"
    );
    tasks.sort_by(|left, right| {
        let left_extension = left
            .0
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        let right_extension = right
            .0
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default();
        left_extension
            .cmp(right_extension)
            .then_with(|| {
                left.0
                    .metadata()
                    .map(|metadata| metadata.len())
                    .unwrap_or(u64::MAX)
                    .cmp(
                        &right
                            .0
                            .metadata()
                            .map(|metadata| metadata.len())
                            .unwrap_or(u64::MAX),
                    )
            })
            .then_with(|| left.1.cmp(&right.1))
    });
    if !full {
        let mut selected_extensions = HashSet::new();
        tasks.retain(|(path, _)| {
            path.extension()
                .and_then(|value| value.to_str())
                .is_some_and(|extension| selected_extensions.insert(extension.to_ascii_lowercase()))
        });
    }

    let output_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("benchmark-{}", std::process::id()));
    fs::create_dir_all(&output_dir).unwrap();
    println!(
        "input={} mode={} files={} runs={} output_dir={}",
        game.display(),
        if full { "full" } else { "sampled" },
        tasks.len(),
        if full { 3 } else { 1 },
        output_dir.display()
    );
    for (label, method) in [
        ("stored", zip::CompressionMethod::Stored),
        ("deflated", zip::CompressionMethod::Deflated),
    ] {
        let output = output_dir.join(format!("benchmark-{label}.zip"));
        let mut samples = Vec::new();
        let mut sizes = Vec::new();
        for run in 1..=if full { 3 } else { 1 } {
            let file = File::create(&output).unwrap();
            let mut archive = zip::ZipWriter::new(BufWriter::new(file));
            let started = Instant::now();
            for (input, relative) in &tasks {
                let generated = crate::processing::output_name(input, &Mode::Decrypt, false);
                let output_name = crate::processing::relative_output(relative, &generated);
                archive
                    .start_file(
                        output_name,
                        zip::write::SimpleFileOptions::default().compression_method(method),
                    )
                    .unwrap();
                crate::processing::stream_transform(
                    input,
                    &mut archive,
                    &Mode::Decrypt,
                    &key,
                    false,
                )
                .unwrap();
            }
            let file = archive.finish().unwrap().into_inner().unwrap();
            let mut file = file;
            file.flush().unwrap();
            samples.push(started.elapsed().as_secs_f64());
            sizes.push(fs::metadata(&output).unwrap().len());
            println!(
                "method={label} run={run} seconds={:.3} bytes={}",
                samples[run - 1],
                sizes[run - 1]
            );
        }
        let mean_time = samples.iter().sum::<f64>() / samples.len() as f64;
        let mean_size = sizes.iter().sum::<u64>() / sizes.len() as u64;
        println!("summary method={label} mean_seconds={mean_time:.3} mean_bytes={mean_size}");
        fs::remove_file(output).unwrap();
    }
    fs::remove_dir(output_dir).unwrap();
}

#[test]
fn worker_copies_plain_files_to_zip_in_all_file_scope() {
    let directory = tempdir().unwrap();
    let source = directory.path().join("input/TestGame/package.json");
    write_file(&source, br#"{"name":"TestGame","version":"1.0.0"}"#);
    let output_dir = directory.path().join("output");
    let final_zip = output_dir.join("TestGame.zip");
    let queue = make_queue(
        "queue-copy-zip",
        "TestGame",
        OutputMode::Zip,
        QueueStatus::Ready,
        vec![copy_task_for(&source, "TestGame/package.json")],
    );
    let state = state_with(queue);

    prepare_and_run(&state, "queue-copy-zip", &output_dir, None);

    let data = state.lock();
    assert_eq!(data.queues[0].view.status, QueueStatus::Completed);
    assert_eq!(data.queues[0].view.failed, 0);
    drop(data);

    let mut archive = zip::ZipArchive::new(File::open(final_zip).unwrap()).unwrap();
    let mut copied = Vec::new();
    archive
        .by_name("TestGame/package.json")
        .unwrap()
        .read_to_end(&mut copied)
        .unwrap();
    assert_eq!(copied, br#"{"name":"TestGame","version":"1.0.0"}"#);
}

#[test]
fn worker_encrypts_zip_queue_to_output_directory_selected_by_user() {
    let directory = tempdir().unwrap();
    let plain = directory.path().join("input/TestGame/hero.png");
    write_file(&plain, b"0123456789abcdefpayload");
    let output_dir = directory.path().join("output");
    fs::create_dir_all(&output_dir).unwrap();
    let final_zip = output_dir.join("TestGame.zip");
    let mut queue = make_queue(
        "queue-encrypt-zip",
        "TestGame",
        OutputMode::Zip,
        QueueStatus::Ready,
        vec![task_for(&plain, "TestGame/hero.png")],
    );
    queue.view.mode = Mode::Encrypt;
    queue.key = KEY.to_string();
    let state = state_with(queue);

    let sink = prepare_and_run(&state, "queue-encrypt-zip", &output_dir, None);

    assert_eq!(state.lock().queues[0].view.status, QueueStatus::Completed);
    assert!(final_zip.is_file());
    assert!(!output_dir.join("TestGame.zip.incomplete").exists());
    let mut archive = zip::ZipArchive::new(File::open(final_zip).unwrap()).unwrap();
    let mut encrypted = Vec::new();
    archive
        .by_name("TestGame/hero.rpgmvp")
        .unwrap()
        .read_to_end(&mut encrypted)
        .unwrap();
    assert_eq!(&encrypted[..8], b"RPGMV\0\0\0");
    assert_eq!(
        sink.events().last().unwrap().1.status,
        QueueStatus::Completed
    );
}

#[test]
fn worker_discards_zip_and_resets_successful_tasks_after_a_failure() {
    let directory = tempdir().unwrap();
    let good = directory.path().join("input/TestGame/a.png");
    let bad = directory.path().join("input/TestGame/b.rpgmvp");
    let pending = directory.path().join("input/TestGame/c.png");
    write_file(&good, b"first-image");
    write_file(&bad, b"not-an-encrypted-header-but-long-enough");
    write_file(&pending, b"third-image");
    let output_dir = directory.path().join("output");
    fs::create_dir_all(&output_dir).unwrap();
    let final_zip = output_dir.join("TestGame.zip");
    let queue = make_queue(
        "queue-zip",
        "TestGame",
        OutputMode::Zip,
        QueueStatus::Ready,
        vec![
            task_for(&good, "TestGame/a.png"),
            task_for(&bad, "TestGame/b.rpgmvp"),
            task_for(&pending, "TestGame/c.png"),
        ],
    );
    let state = state_with(queue);

    let sink = prepare_and_run(&state, "queue-zip", &output_dir, Some(KEY));

    let data = state.lock();
    let queue = &data.queues[0];
    assert_eq!(queue.view.status, QueueStatus::Cancelled);
    assert_eq!(queue.view.processed, 1);
    assert_eq!(queue.view.failed, 1);
    assert_eq!(queue.view.errors.len(), 1);
    assert!(queue.view.errors[0].contains("TestGame/b.rpgmvp"));
    assert_eq!(queue.tasks[0].state, TaskState::Pending);
    assert_eq!(queue.tasks[1].state, TaskState::Failed);
    assert_eq!(queue.tasks[2].state, TaskState::Pending);
    drop(data);
    assert!(!final_zip.exists());
    assert!(!output_dir.join("TestGame.zip.incomplete").exists());

    let events = sink.events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].1.processed, 1);
    assert_eq!(events[1].1.status, QueueStatus::Cancelled);
    assert_eq!(events[1].2.as_deref(), Some("TestGame/b.rpgmvp"));
}

