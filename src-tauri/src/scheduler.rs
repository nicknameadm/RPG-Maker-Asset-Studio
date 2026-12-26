use std::{sync::Arc, thread};

use crate::{
    engine,
    model::{AppState, QueueStatus},
    worker::{self, ProgressSink},
};

/// 启动单个队列；若同一队列的旧 worker 仍在退出，则在条件变量上等待通知而不是轮询。
pub(crate) fn start_queue(
    state: AppState,
    queue_id: String,
    sink: Arc<dyn ProgressSink>,
) -> Result<(), String> {
    let mut data = state.lock();
    loop {
        let Some(queue) = data.queues.iter().find(|queue| queue.view.id == queue_id) else {
            return Err("队列不存在".to_string());
        };
        if data.active_workers.contains(&queue_id) && queue.view.status == QueueStatus::Cancelled {
            data = state.wait(data);
            continue;
        }
        break;
    }
    let outcome = engine::prepare_queue_start(&mut data, &queue_id)?;
    drop(data);
    state.notify_changed();
    if outcome == engine::StartOutcome::SpawnWorker {
        let _ = thread::Builder::new()
            .name(format!("rpgw-queue-{queue_id}"))
            .spawn(move || worker::run_queue(state, queue_id, sink));
    }
    Ok(())
}

/// 顺序启动所有就绪队列：等待队列完成改为条件变量通知，不再每 100ms 轮询。
pub(crate) fn start_global(state: AppState, sink: Arc<dyn ProgressSink>) {
    let (generation, ids) = {
        let mut data = state.lock();
        match engine::begin_global_batch(&mut data) {
            Some(batch) => batch,
            None => return,
        }
    };
    state.notify_changed();
    let _ = thread::Builder::new()
        .name("rpgw-global-batch".to_string())
        .spawn(move || {
            for id in ids {
                if !engine::queue_ready_for_global_start(&state.lock(), &id) {
                    continue;
                }
                if start_queue(state.clone(), id.clone(), sink.clone()).is_err() {
                    continue;
                }
                let mut data = state.lock();
                while !engine::queue_finished(&data, &id) {
                    data = state.wait(data);
                }
            }
            let snapshot = {
                let mut data = state.lock();
                engine::finish_global_batch(&mut data, generation);
                crate::model::snapshot(&data)
            };
            state.notify_changed();
            sink.emit_engine_state(snapshot);
        });
}
