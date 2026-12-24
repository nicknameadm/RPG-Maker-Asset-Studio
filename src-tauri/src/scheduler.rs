use std::{sync::Arc, thread, time::Duration};

use crate::{
    engine,
    model::AppState,
    worker::{self, ProgressSink},
};

pub(crate) fn start_queue(
    state: AppState,
    queue_id: String,
    sink: Arc<dyn ProgressSink>,
) -> Result<(), String> {
    loop {
        let stopping = {
            let data = state.lock();
            if !data.queues.iter().any(|queue| queue.view.id == queue_id) {
                return Err("队列不存在".to_string());
            }
            data.active_workers.contains(&queue_id)
                && data.queues.iter().any(|queue| {
                    queue.view.id == queue_id
                        && queue.view.status == crate::model::QueueStatus::Cancelled
                })
        };
        if !stopping {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let outcome = {
        let mut data = state.lock();
        engine::prepare_queue_start(&mut data, &queue_id)?
    };
    if outcome == engine::StartOutcome::SpawnWorker {
        thread::spawn(move || worker::run_queue(state, queue_id, sink));
    }
    Ok(())
}

pub(crate) fn start_global(state: AppState, sink: Arc<dyn ProgressSink>) {
    let (generation, ids) = {
        let mut data = state.lock();
        match engine::begin_global_batch(&mut data) {
            Some(batch) => batch,
            None => return,
        }
    };
    thread::spawn(move || {
        for id in ids {
            if !engine::queue_ready_for_global_start(&state.lock(), &id) {
                continue;
            }
            if start_queue(state.clone(), id.clone(), sink.clone()).is_err() {
                continue;
            }
            loop {
                thread::sleep(Duration::from_millis(100));
                let finished = engine::queue_finished(&state.lock(), &id);
                if finished {
                    break;
                }
            }
        }
        let snapshot = {
            let mut data = state.lock();
            engine::finish_global_batch(&mut data, generation);
            crate::model::snapshot(&data)
        };
        sink.emit_engine_state(snapshot);
    });
}
