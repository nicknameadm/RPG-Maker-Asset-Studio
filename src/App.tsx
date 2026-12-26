import { useCallback, useEffect, useMemo, useState } from 'react';
import type { QueueSnapshot } from './api';
import { AppHeader } from './components/AppHeader';
import { ControlPanel } from './components/ControlPanel';
import { Notice } from './components/Notice';
import { QueuePanel } from './components/QueuePanel';
import { useDragDrop } from './hooks/useDragDrop';
import { useEngine } from './hooks/useEngine';
import { useNotice } from './hooks/useNotice';
import { useSettings } from './hooks/useSettings';
import { useTheme } from './hooks/useTheme';
import { COPY, type Lang } from './i18n';
import { pickDetectionFile, pickOutputPath, pickSourcePaths } from './lib/dialogs';
import { summarizeProgress } from './lib/progress';

export default function App() {
  const [lang, setLang] = useState<Lang>('zh');
  const t = COPY[lang];
  const { preference: themePreference, cycleTheme } = useTheme();
  const themeLabel = themePreference === 'system'
    ? t.themeSystem
    : themePreference === 'light' ? t.themeLight : t.themeDark;

  const { notice, notify, clear: clearNotice } = useNotice();
  const {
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
    setOutputPath: applyOutputPath,
    setDefaultOutputPath,
    updateQueueSettings,
    updateQueueKey,
    retryQueue,
    removeQueue,
    clearQueues,
    toggleGlobalPause,
  } = useEngine(notify, clearNotice);
  const {
    mode,
    setMode,
    outputMode,
    setOutputMode,
    key,
    setKey,
    targetVersion,
    setTargetVersion,
    fileScope,
    setFileScope,
  } = useSettings();
  const [detecting, setDetecting] = useState(false);

  useEffect(() => {
    document.documentElement.lang = lang === 'zh' ? 'zh-CN' : 'en';
    document.title = t.title;
  }, [lang, t.title]);

  const addPaths = useCallback(async (paths: string[]) => {
    await addSources(paths, { mode, outputMode, key, targetVersion, fileScope });
  }, [addSources, mode, outputMode, key, targetVersion, fileScope]);

  const dragging = useDragDrop(addPaths);

  const pickAndAdd = useCallback(async (directory: boolean) => {
    try {
      const paths = await pickSourcePaths(directory);
      if (paths.length > 0) await addPaths(paths);
    } catch (error) {
      notify(String(error));
    }
  }, [addPaths, notify]);

  async function handleDetect() {
    setDetecting(true);
    try {
      const file = await pickDetectionFile();
      if (!file) return;
      const found = await detectKey(file);
      setKey(found ?? '');
      if (found) notify(t.keyDetected, 'info');
      else notify(t.keyNotFound, 'info');
    } catch (error) {
      notify(String(error));
    } finally {
      setDetecting(false);
    }
  }

  const summary = useMemo(() => summarizeProgress(snapshot.queues), [snapshot.queues]);

  // 队列卡片的回调全部保持稳定引用，配合 React.memo 让单条队列的进度更新只重渲染该卡片。
  const detectQueueKey = useCallback(async () => {
    const file = await pickDetectionFile();
    return file ? detectKey(file) : null;
  }, [detectKey]);
  const startFromCard = useCallback((queue: QueueSnapshot) => { void startQueue(queue.id); }, [startQueue]);
  const startGlobal = useCallback(() => { void globalStart(); }, [globalStart]);
  const setGlobalPaused = useCallback((pause: boolean) => { void toggleGlobalPause(pause); }, [toggleGlobalPause]);
  const pauseFromCard = useCallback((queueId: string) => { void pauseQueue(queueId); }, [pauseQueue]);
  const resumeFromCard = useCallback((queueId: string) => { void resumeQueue(queueId); }, [resumeQueue]);
  const cancelFromCard = useCallback((queueId: string) => { void cancelQueue(queueId); }, [cancelQueue]);
  const retryFromCard = useCallback((queueId: string) => { void retryQueue(queueId, key); }, [retryQueue, key]);
  const removeFromCard = useCallback((queueId: string) => { void removeQueue(queueId); }, [removeQueue]);
  const pickDefaultOutput = useCallback(async () => {
    try {
      const picked = await pickOutputPath();
      if (picked) await setDefaultOutputPath(picked);
    } catch (error) { notify(String(error)); }
  }, [setDefaultOutputPath, notify]);
  const pickQueueOutput = useCallback(async (queueId: string) => {
    try {
      const picked = await pickOutputPath();
      if (picked) await applyOutputPath(queueId, picked);
    } catch (error) {
      notify(String(error));
    }
  }, [applyOutputPath, notify]);
  const toggleQueueOutput = useCallback((queue: QueueSnapshot) => {
    void updateQueueSettings(
      queue.id,
      queue.outputMode === 'folder' ? 'zip' : 'folder',
      queue.fileScope,
      queue.targetVersion,
    );
  }, [updateQueueSettings]);
  const toggleQueueTarget = useCallback((queue: QueueSnapshot) => {
    void updateQueueSettings(
      queue.id,
      queue.outputMode,
      queue.fileScope,
      queue.targetVersion === 'mv' ? 'mz' : 'mv',
    );
  }, [updateQueueSettings]);
  const toggleQueueScope = useCallback((queue: QueueSnapshot) => {
    void updateQueueSettings(
      queue.id,
      queue.outputMode,
      queue.fileScope === 'all' ? 'encrypted' : 'all',
      queue.targetVersion,
    );
  }, [updateQueueSettings]);
  const editQueueKey = useCallback((queueId: string, nextKey: string) => {
    void updateQueueKey(queueId, nextKey);
  }, [updateQueueKey]);
  const clearAllQueues = useCallback(() => { void clearQueues(); }, [clearQueues]);

  return (
    <main>
      <AppHeader
        title={t.title}
        subtitle={t.subtitle}
        themePreference={themePreference}
        themeLabel={themeLabel}
        themeButton={t.themeButton}
        themeHint={t.themeHint}
        onCycleTheme={cycleTheme}
        langButton={t.langButton}
        langSwitch={t.langSwitch}
        onToggleLanguage={() => setLang(lang === 'zh' ? 'en' : 'zh')}
      />

      <div className="workspace">
        <ControlPanel
          t={t}
          mode={mode}
          onModeChange={setMode}
          outputMode={outputMode}
          onOutputModeChange={setOutputMode}
          keyValue={key}
          onKeyChange={setKey}
          targetVersion={targetVersion}
          onTargetVersionChange={setTargetVersion}
          fileScope={fileScope}
          onFileScopeChange={setFileScope}
          detecting={detecting}
          onDetect={() => void handleDetect()}
          dragging={dragging}
          onPickFolder={() => void pickAndAdd(true)}
          onPickFiles={() => void pickAndAdd(false)}
        />

        <QueuePanel
          t={t}
          queues={snapshot.queues}
          ready={ready}
          activeFiles={activeFiles}
          summary={summary}
          globalPaused={snapshot.globalPaused}
          globalRunning={snapshot.globalRunning}
          defaultOutputPath={snapshot.defaultOutputPath}
          onDetectKey={detectQueueKey}
          onGlobalStart={startGlobal}
          onPickDefaultOutput={pickDefaultOutput}
          onSetGlobalPaused={setGlobalPaused}
          onStart={startFromCard}
          onPause={pauseFromCard}
          onResume={resumeFromCard}
          onCancel={cancelFromCard}
          onRetry={retryFromCard}
          onPickOutput={pickQueueOutput}
          onUpdateSettings={toggleQueueOutput}
          onToggleTarget={toggleQueueTarget}
          onToggleFileScope={toggleQueueScope}
          onEditKey={editQueueKey}
          onLoadKey={loadQueueKey}
          onRemove={removeFromCard}
          onClear={clearAllQueues}
        />
      </div>

      <div
        className="notice-region"
        aria-live={notice?.tone === 'error' ? 'assertive' : 'polite'}
        aria-atomic="true"
      >
        {notice && (
          <Notice notice={notice} closeLabel={t.noticeClose} onDismiss={clearNotice} />
        )}
      </div>
    </main>
  );
}
