import { useCallback, useEffect, useState } from 'react';
import { api, type EngineSnapshot } from '../api';
import type { SourceSettings } from '../config';
import type { NoticeTone } from './useNotice';

const EMPTY_SNAPSHOT: EngineSnapshot = { queues: [], globalPaused: false, globalRunning: false, defaultOutputPath: null };

export function useEngine(
  notify: (message: string, tone?: NoticeTone) => void,
  onSourcesAdded: () => void,
) {
  const [snapshot, setSnapshot] = useState<EngineSnapshot>(EMPTY_SNAPSHOT);

  useEffect(() => {
    let disposed = false;
    let unlistenProgress: (() => void) | undefined;
    let unlistenEngineState: (() => void) | undefined;

    void api.state()
      .then((next) => {
        if (!disposed) setSnapshot(next);
      })
      .catch((error) => notify(String(error)));

    void api.onProgress((event) => {
      setSnapshot((current) => ({
        ...current,
        queues: current.queues.map((queue) => (queue.id === event.queueId ? event.snapshot : queue)),
      }));
    }).then((stop) => {
      if (disposed) stop();
      else unlistenProgress = stop;
    }).catch((error) => notify(String(error)));

    void api.onEngineState((next) => setSnapshot(next)).then((stop) => {
      if (disposed) stop();
      else unlistenEngineState = stop;
    }).catch((error) => notify(String(error)));

    return () => {
      disposed = true;
      unlistenProgress?.();
      unlistenEngineState?.();
    };
  }, [notify]);

  const apply = useCallback(async (promise: Promise<EngineSnapshot>) => {
    try {
      setSnapshot(await promise);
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
      setSnapshot(next);
      onSourcesAdded();
    } catch (error) {
      notify(String(error));
    }
  }, [notify, onSourcesAdded]);

  const detectKey = useCallback((path: string) => api.detectKey(path), []);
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
  const removeQueue = useCallback((queueId: string) => apply(api.remove(queueId)), [apply]);
  const clearQueues = useCallback(() => apply(api.clearQueues()), [apply]);
  const toggleGlobalPause = useCallback(
    () => apply(snapshot.globalPaused ? api.globalResume() : api.globalPause()),
    [apply, snapshot.globalPaused],
  );

  return {
    snapshot,
    addSources,
    detectKey,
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
