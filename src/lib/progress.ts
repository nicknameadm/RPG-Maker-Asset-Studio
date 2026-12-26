import type { QueueSnapshot, QueueStatus } from '../api';

export interface ProgressSummary {
  processed: number;
  total: number;
  overallPercent: number;
  hasRunning: boolean;
}

export type PrimaryAction = 'start' | 'pause' | 'resume';

export function queuePercent(processed: number, total: number): number {
  return total > 0 ? Math.min(100, Math.round((processed / total) * 100)) : 0;
}

export function summarizeProgress(queues: readonly QueueSnapshot[]): ProgressSummary {
  const processed = queues.reduce((sum, queue) => sum + queue.processed, 0);
  const total = queues.reduce((sum, queue) => sum + queue.total, 0);
  return {
    processed,
    total,
    overallPercent: queuePercent(processed, total),
    hasRunning: queues.some((queue) => queue.status === 'running'),
  };
}

export function primaryActionFor(status: QueueStatus): PrimaryAction | null {
  switch (status) {
    case 'ready':
    case 'cancelled':
      return 'start';
    case 'running':
      return 'pause';
    case 'paused':
      return 'resume';
    default:
      return null;
  }
}

export function canCancelQueue(status: QueueStatus): boolean {
  return status === 'running' || status === 'paused';
}

export function canRetryQueue(queue: QueueSnapshot): boolean {
  return queue.failed > 0 && queue.status !== 'running';
}
