import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type Mode = 'decrypt' | 'encrypt';
export type OutputMode = 'folder' | 'zip';
export type TargetVersion = 'mv' | 'mz';
export type FileScope = 'encrypted' | 'all';
export type QueueStatus = 'ready' | 'running' | 'paused' | 'completed' | 'cancelled';
export interface AddSourcesRequest {
  paths: string[];
  mode: Mode;
  outputMode: OutputMode;
  key: string;
  targetVersion: TargetVersion;
  fileScope: FileScope;
}

export interface QueueSnapshot {
  id: string;
  name: string;
  source: string;
  mode: Mode;
  targetVersion: TargetVersion;
  outputMode: OutputMode;
  fileScope: FileScope;
  keyMasked: string;
  hasKey: boolean;
  keyProvided: boolean;
  outputPath: string | null;
  usesDefaultOutput: boolean;
  status: QueueStatus;
  total: number;
  processed: number;
  failed: number;
  errors: string[];
  revision: number;
  scanning: boolean;
}
/** 不变部分 + 版本号。事件只携带 `QueueDelta`，命令响应携带完整快照。 */
export interface EngineSnapshot {
  revision: number;
  queues: QueueSnapshot[];
  globalPaused: boolean;
  globalRunning: boolean;
  defaultOutputPath: string | null;
}
/** 只包含队列中会变化的字段；`errors` 为 null 表示错误列表没有变化。 */
export interface QueueDelta {
  revision: number;
  status: QueueStatus;
  total: number;
  processed: number;
  failed: number;
  errors: string[] | null;
  scanning: boolean;
}
export interface ProgressEvent {
  revision: number;
  queueId: string;
  delta: QueueDelta;
  file?: string;
}

export const api = {
  state: () => invoke<EngineSnapshot>('get_state'),
  addSources: (request: AddSourcesRequest) => invoke<EngineSnapshot>('add_sources', { request }),
  start: (queueId: string) => invoke<EngineSnapshot>('start_queue', { queueId }),
  pause: (queueId: string) => invoke<EngineSnapshot>('pause_queue', { queueId }),
  resume: (queueId: string) => invoke<EngineSnapshot>('resume_queue', { queueId }),
  cancel: (queueId: string) => invoke<EngineSnapshot>('cancel_queue', { queueId }),
  setOutputPath: (queueId: string, outputPath: string) =>
    invoke<EngineSnapshot>('set_output_path', { queueId, outputPath }),
  setDefaultOutputPath: (outputPath: string | null) =>
    invoke<EngineSnapshot>('set_default_output_path', { outputPath: outputPath ?? '' }),
  updateQueueSettings: (
    queueId: string,
    outputMode: OutputMode,
    fileScope: FileScope,
    targetVersion: TargetVersion
  ) =>
    invoke<EngineSnapshot>('update_queue_settings', {
      queueId,
      outputMode,
      fileScope,
      targetVersion,
    }),
  updateQueueKey: (queueId: string, key: string) =>
    invoke<EngineSnapshot>('update_queue_key', { queueId, key }),
  getQueueKey: (queueId: string) => invoke<string>('get_queue_key', { queueId }),
  retry: (queueId: string, key: string) => invoke<EngineSnapshot>('retry_failed', { queueId, key }),
  globalPause: () => invoke<EngineSnapshot>('global_pause'),
  globalResume: () => invoke<EngineSnapshot>('global_resume'),
  globalStart: () => invoke<EngineSnapshot>('global_start'),
  remove: (queueId: string) => invoke<EngineSnapshot>('remove_queue', { queueId }),
  clearQueues: () => invoke<EngineSnapshot>('clear_queues'),
  detectKey: (path: string) => invoke<string | null>('detect_key', { path }),
  onProgress: (handler: (event: ProgressEvent) => void) =>
    listen<ProgressEvent>('queue-progress', (event) => handler(event.payload)),
  onEngineState: (handler: (snapshot: EngineSnapshot) => void) =>
    listen<EngineSnapshot>('engine-state', (event) => handler(event.payload)),
};
