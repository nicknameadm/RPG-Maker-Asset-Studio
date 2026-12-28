import { Show, createMemo, createRenderEffect, createSignal } from 'solid-js';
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
  const [lang, setLang] = createSignal<Lang>('zh');
  const t = createMemo(() => COPY[lang()]);
  const { preference: themePreference, cycleTheme } = useTheme();
  const themeLabel = () => {
    const copy = t();
    const preference = themePreference();
    return preference === 'system'
      ? copy.themeSystem
      : preference === 'light'
        ? copy.themeLight
        : copy.themeDark;
  };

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
  const [detecting, setDetecting] = createSignal(false);

  // 语言切换时同步文档语言与窗口标题；只依赖 lang，不触碰其他状态。
  createRenderEffect(
    () => ({ lang: lang(), title: t().title }),
    ({ lang: currentLang, title }) => {
      document.documentElement.lang = currentLang === 'zh' ? 'zh-CN' : 'en';
      document.title = title;
    }
  );

  // 每次调用时读取最新的表单设置；useDragDrop 只在挂载时订阅一次，因此输入密钥不会反复重订阅拖放事件。
  const addPaths = async (paths: string[]) => {
    await addSources(paths, {
      mode: mode(),
      outputMode: outputMode(),
      key: key(),
      targetVersion: targetVersion(),
      fileScope: fileScope(),
    });
  };

  const dragging = useDragDrop(addPaths);

  const pickAndAdd = async (directory: boolean) => {
    try {
      const paths = await pickSourcePaths(directory);
      if (paths.length > 0) await addPaths(paths);
    } catch (error) {
      notify(String(error));
    }
  };

  async function handleDetect() {
    setDetecting(true);
    try {
      const file = await pickDetectionFile();
      if (!file) return;
      const found = await detectKey(file);
      setKey(found ?? '');
      if (found) notify(t().keyDetected, 'info');
      else notify(t().keyNotFound, 'info');
    } catch (error) {
      notify(String(error));
    } finally {
      setDetecting(false);
    }
  }

  // 汇总进度是派生值：进度增量到达时只重算数字，队列卡片仍各自独立更新。
  const summary = createMemo(() => summarizeProgress(snapshot().queues));

  const detectQueueKey = async () => {
    const file = await pickDetectionFile();
    return file ? detectKey(file) : null;
  };
  const startFromCard = (queue: QueueSnapshot) => {
    void startQueue(queue.id);
  };
  const startGlobal = () => {
    void globalStart();
  };
  const setGlobalPaused = (pause: boolean) => {
    void toggleGlobalPause(pause);
  };
  const pauseFromCard = (queueId: string) => {
    void pauseQueue(queueId);
  };
  const resumeFromCard = (queueId: string) => {
    void resumeQueue(queueId);
  };
  const cancelFromCard = (queueId: string) => {
    void cancelQueue(queueId);
  };
  const retryFromCard = (queueId: string) => {
    void retryQueue(queueId, key());
  };
  const removeFromCard = (queueId: string) => {
    void removeQueue(queueId);
  };
  const pickDefaultOutput = async () => {
    try {
      const picked = await pickOutputPath();
      if (picked) await setDefaultOutputPath(picked);
    } catch (error) {
      notify(String(error));
    }
  };
  const pickQueueOutput = async (queueId: string) => {
    try {
      const picked = await pickOutputPath();
      if (picked) await applyOutputPath(queueId, picked);
    } catch (error) {
      notify(String(error));
    }
  };
  const toggleQueueOutput = (queue: QueueSnapshot) => {
    void updateQueueSettings(
      queue.id,
      queue.outputMode === 'folder' ? 'zip' : 'folder',
      queue.fileScope,
      queue.targetVersion
    );
  };
  const toggleQueueTarget = (queue: QueueSnapshot) => {
    void updateQueueSettings(
      queue.id,
      queue.outputMode,
      queue.fileScope,
      queue.targetVersion === 'mv' ? 'mz' : 'mv'
    );
  };
  const toggleQueueScope = (queue: QueueSnapshot) => {
    void updateQueueSettings(
      queue.id,
      queue.outputMode,
      queue.fileScope === 'all' ? 'encrypted' : 'all',
      queue.targetVersion
    );
  };
  const editQueueKey = (queueId: string, nextKey: string) => {
    void updateQueueKey(queueId, nextKey);
  };
  const clearAllQueues = () => {
    void clearQueues();
  };

  return (
    <main>
      <AppHeader
        title={t().title}
        subtitle={t().subtitle}
        themePreference={themePreference()}
        themeLabel={themeLabel()}
        themeButton={t().themeButton}
        themeHint={t().themeHint}
        onCycleTheme={cycleTheme}
        langButton={t().langButton}
        langSwitch={t().langSwitch}
        onToggleLanguage={() => setLang(lang() === 'zh' ? 'en' : 'zh')}
      />

      <div class="workspace">
        <ControlPanel
          t={t()}
          mode={mode()}
          onModeChange={setMode}
          outputMode={outputMode()}
          onOutputModeChange={setOutputMode}
          keyValue={key()}
          onKeyChange={setKey}
          targetVersion={targetVersion()}
          onTargetVersionChange={setTargetVersion}
          fileScope={fileScope()}
          onFileScopeChange={setFileScope}
          detecting={detecting()}
          onDetect={() => void handleDetect()}
          dragging={dragging()}
          onPickFolder={() => void pickAndAdd(true)}
          onPickFiles={() => void pickAndAdd(false)}
        />

        <QueuePanel
          t={t()}
          queues={snapshot().queues}
          ready={ready()}
          activeFiles={activeFiles()}
          summary={summary()}
          globalPaused={snapshot().globalPaused}
          globalRunning={snapshot().globalRunning}
          defaultOutputPath={snapshot().defaultOutputPath}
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
        class="notice-region"
        aria-live={notice()?.tone === 'error' ? 'assertive' : 'polite'}
        aria-atomic="true"
      >
        <Show when={notice()}>
          {(current) => (
            <Notice notice={current()} closeLabel={t().noticeClose} onDismiss={clearNotice} />
          )}
        </Show>
      </div>
    </main>
  );
}
