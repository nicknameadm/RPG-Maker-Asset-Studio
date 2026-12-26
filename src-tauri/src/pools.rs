use std::{
    collections::HashMap,
    path::{Component, Path},
    sync::{Condvar, Mutex, OnceLock, mpsc},
    thread,
    time::Duration,
};

/// 同一物理磁盘上同时活跃的队列数量上限，避免多个队列在同一磁盘上互抢。
const MAX_QUEUES_PER_DEVICE: usize = 2;
/// 等待设备槽位时的兜底唤醒间隔：正常路径由 `DeviceLease::drop` 的 notify_all 唤醒。
const DEVICE_WAIT_SLICE: Duration = Duration::from_millis(100);

type Job = Box<dyn FnOnce() + Send + 'static>;

/// 进程级有界文件工作池。
///
/// 所有队列的文件处理任务都提交到这里执行，线程总数只与 CPU 并行度相关，
/// 不再随“同时运行的队列数 × 4”线性膨胀。
struct WorkerPool {
    sender: mpsc::Sender<Job>,
}

impl WorkerPool {
    fn new() -> Self {
        // 文件任务以磁盘 I/O 为主，每核允许两个在途任务；同时保证旧版单队列的 4 线程下限，
        // 并让同一磁盘上允许的两条活跃队列（各最多 4 个文件任务）都能占满各自名额。
        let workers = thread::available_parallelism()
            .map(|value| value.get().saturating_mul(2))
            .unwrap_or(8)
            .clamp(4, 8);
        let (sender, receiver) = mpsc::channel::<Job>();
        let receiver = std::sync::Arc::new(Mutex::new(receiver));
        for index in 0..workers {
            let receiver = receiver.clone();
            let _ = thread::Builder::new()
                .name(format!("rpgw-file-{index}"))
                .spawn(move || {
                    loop {
                        let job = {
                            let guard = receiver.lock().unwrap();
                            guard.recv()
                        };
                        match job {
                            Ok(job) => job(),
                            Err(_) => break,
                        }
                    }
                });
        }
        Self { sender }
    }

    fn execute<F: FnOnce() + Send + 'static>(&self, job: F) -> bool {
        self.sender.send(Box::new(job)).is_ok()
    }
}

fn file_pool() -> &'static WorkerPool {
    static POOL: OnceLock<WorkerPool> = OnceLock::new();
    POOL.get_or_init(WorkerPool::new)
}

/// 向全局工作池提交一个文件处理任务；池已关闭时返回 false。
pub(crate) fn submit_file_job<F: FnOnce() + Send + 'static>(job: F) -> bool {
    file_pool().execute(job)
}

/// 提取输出路径所在的设备/卷标识（Windows 为盘符或 UNC 共享，类 Unix 为根）。
pub(crate) fn device_key(path: &Path) -> String {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => prefix.as_os_str().to_string_lossy().to_lowercase(),
        Some(Component::RootDir) => "root".to_string(),
        _ => "relative".to_string(),
    }
}

fn device_usage() -> &'static Mutex<HashMap<String, usize>> {
    static USAGE: OnceLock<Mutex<HashMap<String, usize>>> = OnceLock::new();
    USAGE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn device_condvar() -> &'static Condvar {
    static CHANGED: OnceLock<Condvar> = OnceLock::new();
    CHANGED.get_or_init(Condvar::new)
}

/// 设备槽位租约；离开作用域时释放名额并唤醒等待中的队列。
pub(crate) struct DeviceLease {
    key: String,
}

impl Drop for DeviceLease {
    fn drop(&mut self) {
        let mut usage = device_usage().lock().unwrap();
        if let Some(count) = usage.get_mut(&self.key) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                usage.remove(&self.key);
            }
        }
        drop(usage);
        device_condvar().notify_all();
    }
}

/// 阻塞当前（队列调度）线程，直到该设备有可用槽位或 `should_stop` 返回 true。
///
/// `should_stop` 会在持有设备计数锁时调用，只允许读取引擎状态，不能反向获取其他锁。
pub(crate) fn acquire_device_slot(
    path: &Path,
    mut should_stop: impl FnMut() -> bool,
) -> Option<DeviceLease> {
    let key = device_key(path);
    let mut usage = device_usage().lock().unwrap();
    loop {
        let count = *usage.get(&key).unwrap_or(&0);
        if count < MAX_QUEUES_PER_DEVICE {
            usage.insert(key.clone(), count + 1);
            return Some(DeviceLease { key });
        }
        if should_stop() {
            return None;
        }
        let (guard, _) = device_condvar()
            .wait_timeout(usage, DEVICE_WAIT_SLICE)
            .unwrap();
        usage = guard;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_key_groups_paths_on_same_root() {
        let first = device_key(Path::new("C:\\Games\\A"));
        let second = device_key(Path::new("C:\\Games\\B\\out"));
        assert_eq!(first, second);
        assert!(!first.is_empty());
    }

    #[test]
    fn device_slot_limits_concurrency_and_releases() {
        let path = Path::new("C:\\Games\\PoolTest");
        let first = acquire_device_slot(path, || false).expect("first slot");
        let second = acquire_device_slot(path, || false).expect("second slot");
        // 第三个槽位应被阻塞：should_stop 立即返回 true 时放弃等待。
        assert!(acquire_device_slot(path, || true).is_none());
        drop(second);
        drop(first);
        assert!(acquire_device_slot(path, || false).is_some());
    }
}
