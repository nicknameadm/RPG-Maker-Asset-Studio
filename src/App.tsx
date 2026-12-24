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
import { COPY, type Lang } from './i18n';
import { pickDetectionFile, pickOutputPath, pickSourcePaths } from './lib/dialogs';
import { summarizeProgress } from './lib/progress';

export default function App() {
  const [lang, setLang] = useState<Lang>('zh');
  const t = COPY[lang];

  const { notice, notify, clear: clearNotice } = useNotice();
  const {
    snapshot,
    addSources,
    detectKey,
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
      if (!found) notify(t.keyNotFound, 'info');
    } catch (error) {
      notify(String(error));
    } finally {
      setDetecting(false);
    }
  }

  const summary = useMemo(() => summarizeProgress(snapshot.queues), [snapshot.queues]);

  async function handleStart(queue: QueueSnapshot) {
    if (!queue || snapshot.globalRunning) return;
    await startQueue(queue.id);
  }

  async function handleGlobalStart() {
    if (snapshot.globalRunning || snapshot.queues.length === 0) return;
    await globalStart();
  }

  return (
    <main>
      <AppHeader
        title={t.title}
        subtitle={t.subtitle}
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
          summary={summary}
          globalPaused={snapshot.globalPaused}
          globalRunning={snapshot.globalRunning}
          defaultOutputPath={snapshot.defaultOutputPath}
          onDetectKey={async () => {
            const file = await pickDetectionFile();
            return file ? detectKey(file) : null;
          }}
          onGlobalStart={() => void handleGlobalStart()}
          onPickDefaultOutput={async () => {
            try {
              const picked = await pickOutputPath();
              if (picked) await setDefaultOutputPath(picked);
            } catch (error) { notify(String(error)); }
          }}
          onToggleGlobalPause={() => void toggleGlobalPause()}
          onStart={(queue) => void handleStart(queue)}
          onPause={(queueId) => void pauseQueue(queueId)}
          onResume={(queueId) => void resumeQueue(queueId)}
          onCancel={(queueId) => void cancelQueue(queueId)}
          onRetry={(queueId) => void retryQueue(queueId, key)}
          onPickOutput={async (queueId) => {
            try {
              const picked = await pickOutputPath();
              if (picked) await applyOutputPath(queueId, picked);
            } catch (error) {
              notify(String(error));
            }
          }}
          onUpdateSettings={(queue) => void updateQueueSettings(
            queue.id,
            queue.outputMode === 'folder' ? 'zip' : 'folder',
            queue.fileScope,
            queue.targetVersion,
          )}
          onToggleTarget={(queue) => void updateQueueSettings(
            queue.id,
            queue.outputMode,
            queue.fileScope,
            queue.targetVersion === 'mv' ? 'mz' : 'mv',
          )}
          onToggleFileScope={(queue) => void updateQueueSettings(
            queue.id,
            queue.outputMode,
            queue.fileScope === 'all' ? 'encrypted' : 'all',
            queue.targetVersion,
          )}
          onEditKey={(queue, nextKey) => void updateQueueKey(queue.id, nextKey)}
          onRemove={(queueId) => void removeQueue(queueId)}
          onClear={() => void clearQueues()}
        />
      </div>

      {notice && (
        <Notice notice={notice} closeLabel={t.noticeClose} onDismiss={clearNotice} />
      )}
    </main>
  );
}
