import { createSignal, onSettled } from 'solid-js';
import {
  api,
  type EngineSnapshot,
  type FileScope,
  type OutputMode,
  type ProgressEvent,
  type TargetVersion,
} from '../api';
import type { SourceSettings } from '../config';
import { applyEngineSnapshot, applyQueueDelta, EMPTY_SNAPSHOT } from '../lib/engineState';
import type { NoticeTone } from './useNotice';

const MAX_PENDING_EVENTS = 64;

export function useEngine(
  notify: (message: string, tone?: NoticeTone) => void,
  onSourcesAdded: () => void
) {
  const [snapshot, setSnapshot] = createSignal<EngineSnapshot>(EMPTY_SNAPSHOT);
  const [ready, setReady] = createSignal(false);
  const [activeFiles, setActiveFiles] = createSignal<Record<string, string>>({});
  // 监听器先于 get_state 注册；极少数早到的增量暂存在这里，等初始快照到达后再合并。
  let pendingEvents: ProgressEvent[] = [];

  onSettled(() => {
    let disposed = false;
    let unlistenProgress: (() => void) | undefined;
    let unlistenEngineState: (() => void) | undefined;

    const onProgress = (event: ProgressEvent) => {
      setSnapshot((current) => {
        const { state, outcome } = applyQueueDelta(current, event);
        if (outcome === 'applied') return state;
        if (outcome === 'missing' && pendingEvents.length < MAX_PENDING_EVENTS) {
          pendingEvents.push(event);
        }
        return current;
      });
      const file = event.file;
      if (file) {
        setActiveFiles((current) =>
          current[event.queueId] === file ? current : { ...current, [event.queueId]: file }
        );
      }
    };

    const onSnapshot = (next: EngineSnapshot) => {
      setSnapshot((current) => {
        let state = applyEngineSnapshot(current, next);
        if (state !== current || next.revision >= current.revision) {
          const pending = pendingEvents;
          if (pending.length > 0) {
            pendingEvents = [];
            for (const event of pending) {
              const result = applyQueueDelta(state, event);
              if (result.outcome === 'applied') state = result.state;
              else if (result.outcome === 'missing') pendingEvents.push(event);
            }
          }
        }
        return state;
      });
    };

    void (async () => {
      try {
        // 先注册事件监听，再拉取初始快照，避免两者之间的更新丢失。
        const stopProgress = await api.onProgress(onProgress);
        if (disposed) {
          stopProgress();
          return;
        }
        unlistenProgress = stopProgress;
        const stopEngineState = await api.onEngineState(onSnapshot);
        if (disposed) {
          stopEngineState();
          return;
        }
        unlistenEngineState = stopEngineState;
        const initial = await api.state();
        if (!disposed) onSnapshot(initial);
      } catch (error) {
        notify(String(error));
      } finally {
        if (!disposed) setReady(true);
      }
    })();

    return () => {
      disposed = true;
      unlistenProgress?.();
      unlistenEngineState?.();
    };
  });

  /** 命令返回的完整快照同样按版本号合并，旧响应不会覆盖更新的增量。 */
  const apply = async (promise: Promise<EngineSnapshot>) => {
    try {
      const next = await promise;
      setSnapshot((current) => applyEngineSnapshot(current, next));
    } catch (error) {
      if (String(error) !== '未选择输出位置') notify(String(error));
    }
  };

  const addSources = async (paths: string[], settings: SourceSettings) => {
    if (paths.length === 0) return;
    try {
      const next = await api.addSources({
        paths,
        mode: settings.mode,
        outputMode: settings.outputMode,
        key: settings.key,
        targetVersion: settings.targetVersion,
        fileScope: settings.fileScope,
      });
      setSnapshot((current) => applyEngineSnapshot(current, next));
      onSourcesAdded();
    } catch (error) {
      notify(String(error));
    }
  };

  const detectKey = (path: string) => api.detectKey(path);
  const loadQueueKey = (queueId: string) => api.getQueueKey(queueId);
  const startQueue = (queueId: string) => apply(api.start(queueId));
  const globalStart = () => apply(api.globalStart());
  const pauseQueue = (queueId: string) => apply(api.pause(queueId));
  const resumeQueue = (queueId: string) => apply(api.resume(queueId));
  const cancelQueue = (queueId: string) => apply(api.cancel(queueId));
  const setOutputPath = (queueId: string, outputPath: string) =>
    apply(api.setOutputPath(queueId, outputPath));
  const setDefaultOutputPath = (outputPath: string | null) =>
    apply(api.setDefaultOutputPath(outputPath));
  const updateQueueSettings = (
    queueId: string,
    outputMode: OutputMode,
    fileScope: FileScope,
    targetVersion: TargetVersion
  ) => apply(api.updateQueueSettings(queueId, outputMode, fileScope, targetVersion));
  const updateQueueKey = (queueId: string, key: string) => apply(api.updateQueueKey(queueId, key));
  const retryQueue = (queueId: string, key: string) => apply(api.retry(queueId, key));
  const removeQueue = async (queueId: string) => {
    pendingEvents = pendingEvents.filter((event) => event.queueId !== queueId);
    setActiveFiles((current) => {
      if (!(queueId in current)) return current;
      const next = { ...current };
      delete next[queueId];
      return next;
    });
    await apply(api.remove(queueId));
  };
  const clearQueues = async () => {
    pendingEvents = [];
    setActiveFiles({});
    await apply(api.clearQueues());
  };
  // 参数语义与 UI 一致：true 表示“暂停全部”，false 表示“继续全部”。
  const toggleGlobalPause = (paused: boolean) =>
    apply(paused ? api.globalPause() : api.globalResume());

  return {
    snapshot,
    ready,
    activeFiles,
    addSources,
    detectKey,
    loadQueueKey,
    startQueue,
    globalStart,
    pauseQueue,
    resumeQueue,
    cancelQueue,
    setOutputPath,
    setDefaultOutputPath,
    updateQueueSettings,
    updateQueueKey,
    retryQueue,
    removeQueue,
    clearQueues,
    toggleGlobalPause,
  };
}
