import { useCallback, useEffect, useRef, useState } from 'react';
import { api, type EngineSnapshot, type ProgressEvent } from '../api';
import type { SourceSettings } from '../config';
import { applyEngineSnapshot, applyQueueDelta, EMPTY_SNAPSHOT } from '../lib/engineState';
import type { NoticeTone } from './useNotice';

const MAX_PENDING_EVENTS = 64;

export function useEngine(
  notify: (message: string, tone?: NoticeTone) => void,
  onSourcesAdded: () => void,
) {
  const [snapshot, setSnapshot] = useState<EngineSnapshot>(EMPTY_SNAPSHOT);
  const [ready, setReady] = useState(false);
  const [activeFiles, setActiveFiles] = useState<Record<string, string>>({});
  // 监听器先于 get_state 注册；极少数早到的增量暂存在这里，等初始快照到达后再合并。
  const pendingEvents = useRef<ProgressEvent[]>([]);

  useEffect(() => {
    let disposed = false;
    let unlistenProgress: (() => void) | undefined;
    let unlistenEngineState: (() => void) | undefined;

    const onProgress = (event: ProgressEvent) => {
      setSnapshot((current) => {
        const { state, outcome } = applyQueueDelta(current, event);
        if (outcome === 'applied') return state;
        if (outcome === 'missing' && pendingEvents.current.length < MAX_PENDING_EVENTS) {
          pendingEvents.current.push(event);
        }
        return current;
      });
      const file = event.file;
      if (file) {
        setActiveFiles((current) => (
          current[event.queueId] === file ? current : { ...current, [event.queueId]: file }
        ));
      }
    };

    const onSnapshot = (next: EngineSnapshot) => {
      setSnapshot((current) => {
        let state = applyEngineSnapshot(current, next);
        if (state !== current || next.revision >= current.revision) {
          const pending = pendingEvents.current;
          if (pending.length > 0) {
            pendingEvents.current = [];
            for (const event of pending) {
              const result = applyQueueDelta(state, event);
              if (result.outcome === 'applied') state = result.state;
              else if (result.outcome === 'missing') pendingEvents.current.push(event);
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
        if (disposed) { stopProgress(); return; }
        unlistenProgress = stopProgress;
        const stopEngineState = await api.onEngineState(onSnapshot);
        if (disposed) { stopEngineState(); return; }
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
  }, [notify]);

  /** 命令返回的完整快照同样按版本号合并，旧响应不会覆盖更新的增量。 */
  const apply = useCallback(async (promise: Promise<EngineSnapshot>) => {
    try {
      const next = await promise;
      setSnapshot((current) => applyEngineSnapshot(current, next));
    } catch (error) {
      if (String(error) !== '未选择输出位置') notify(String(error));
    }
  }, [notify]);

  const addSources = useCallback(async (paths: string[], settings: SourceSettings) => {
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
  }, [notify, onSourcesAdded]);

  const detectKey = useCallback((path: string) => api.detectKey(path), []);
  const loadQueueKey = useCallback((queueId: string) => api.getQueueKey(queueId), []);
  const startQueue = useCallback((queueId: string) => apply(api.start(queueId)), [apply]);
  const globalStart = useCallback(() => apply(api.globalStart()), [apply]);
  const pauseQueue = useCallback((queueId: string) => apply(api.pause(queueId)), [apply]);
  const resumeQueue = useCallback((queueId: string) => apply(api.resume(queueId)), [apply]);
  const cancelQueue = useCallback((queueId: string) => apply(api.cancel(queueId)), [apply]);
  const setOutputPath = useCallback((queueId: string, outputPath: string) => apply(api.setOutputPath(queueId, outputPath)), [apply]);
  const setDefaultOutputPath = useCallback((outputPath: string) => apply(api.setDefaultOutputPath(outputPath)), [apply]);
  const updateQueueSettings = useCallback((queueId: string, outputMode: import('../api').OutputMode, fileScope: import('../api').FileScope, targetVersion: import('../api').TargetVersion) => apply(api.updateQueueSettings(queueId, outputMode, fileScope, targetVersion)), [apply]);
  const updateQueueKey = useCallback((queueId: string, key: string) => apply(api.updateQueueKey(queueId, key)), [apply]);
  const retryQueue = useCallback((queueId: string, key: string) => apply(api.retry(queueId, key)), [apply]);
  const removeQueue = useCallback(async (queueId: string) => {
    pendingEvents.current = pendingEvents.current.filter((event) => event.queueId !== queueId);
    setActiveFiles((current) => {
      if (!(queueId in current)) return current;
      const next = { ...current };
      delete next[queueId];
      return next;
    });
    await apply(api.remove(queueId));
  }, [apply]);
  const clearQueues = useCallback(async () => {
    pendingEvents.current = [];
    setActiveFiles({});
    await apply(api.clearQueues());
  }, [apply]);
  const toggleGlobalPause = useCallback(
    // 参数语义与 UI 一致：true 表示“暂停全部”，false 表示“继续全部”。
    (paused: boolean) => apply(paused ? api.globalPause() : api.globalResume()),
    [apply],
  );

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
