import type { EngineSnapshot, ProgressEvent, QueueSnapshot } from '../api';

export const EMPTY_SNAPSHOT: EngineSnapshot = {
  revision: 0,
  queues: [],
  globalPaused: false,
  globalRunning: false,
  defaultOutputPath: null,
};

/** 命令响应携带的完整快照可能晚于事件到达；旧版本直接丢弃，避免进度回退。 */
export function applyEngineSnapshot(current: EngineSnapshot, next: EngineSnapshot): EngineSnapshot {
  return next.revision < current.revision ? current : next;
}

export type DeltaOutcome = 'applied' | 'stale' | 'missing';

/**
 * 只把变化的字段合并进目标队列，其余队列保持原对象引用，
 * 让 `React.memo` 的卡片可以跳过重渲染。
 */
export function applyQueueDelta(
  current: EngineSnapshot,
  event: ProgressEvent,
): { state: EngineSnapshot; outcome: DeltaOutcome } {
  if (event.revision <= current.revision) return { state: current, outcome: 'stale' };
  const index = current.queues.findIndex((queue) => queue.id === event.queueId);
  if (index === -1) return { state: current, outcome: 'missing' };

  const previous = current.queues[index];
  const nextQueue: QueueSnapshot = {
    ...previous,
    status: event.delta.status,
    total: event.delta.total,
    processed: event.delta.processed,
    failed: event.delta.failed,
    scanning: event.delta.scanning,
    errors: event.delta.errors ?? previous.errors,
    revision: event.revision,
  };
  const queues = current.queues.slice();
  queues[index] = nextQueue;
  return {
    state: { ...current, revision: event.revision, queues },
    outcome: 'applied',
  };
}
