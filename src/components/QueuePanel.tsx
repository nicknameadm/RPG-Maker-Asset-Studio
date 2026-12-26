import { useEffect, useRef } from 'react';
import type { QueueSnapshot } from '../api';
import type { Copy } from '../i18n';
import { Icon } from '../icons';
import type { ProgressSummary } from '../lib/progress';
import { EmptyState } from './EmptyState';
import { QueueCard } from './QueueCard';
import { QueueOverview } from './QueueOverview';

interface QueuePanelProps {
  t: Copy;
  queues: readonly QueueSnapshot[];
  ready: boolean;
  activeFiles: Readonly<Record<string, string>>;
  summary: ProgressSummary;
  globalPaused: boolean;
  globalRunning: boolean;
  defaultOutputPath: string | null;
  onPickDefaultOutput: () => void;
  onGlobalStart: () => void;
  onSetGlobalPaused: (pause: boolean) => void;
  onStart: (queue: QueueSnapshot) => void;
  onPause: (queueId: string) => void;
  onResume: (queueId: string) => void;
  onCancel: (queueId: string) => void;
  onRetry: (queueId: string) => void;
  onPickOutput: (queueId: string) => void;
  onUpdateSettings: (queue: QueueSnapshot) => void;
  onToggleTarget: (queue: QueueSnapshot) => void;
  onToggleFileScope: (queue: QueueSnapshot) => void;
  onEditKey: (queueId: string, key: string) => void;
  onLoadKey: (queueId: string) => Promise<string>;
  onDetectKey: (queue: QueueSnapshot) => Promise<string | null>;
  onRemove: (queueId: string) => void;
  onClear: () => void;
}

export function QueuePanel({
  t,
  queues,
  ready,
  activeFiles,
  summary,
  globalPaused,
  globalRunning,
  defaultOutputPath,
  onPickDefaultOutput,
  onGlobalStart,
  onSetGlobalPaused,
  onStart,
  onPause,
  onResume,
  onCancel,
  onRetry,
  onPickOutput,
  onUpdateSettings,
  onToggleTarget,
  onToggleFileScope,
  onEditKey,
  onLoadKey,
  onDetectKey,
  onRemove,
  onClear,
}: QueuePanelProps) {
  const hasQueues = queues.length > 0;
  const globalPauseLabel = globalPaused ? t.globalResume : t.globalPause;
  const hasStartable = queues.some((queue) => (queue.status === 'ready' || queue.status === 'cancelled') && !queue.scanning);
  const canToggleGlobalPause = globalPaused || queues.some((queue) => queue.status === 'running');
  const listRef = useRef<HTMLDivElement>(null);
  const previousCount = useRef(queues.length);
  const wasReady = useRef(ready);

  // When new batches are appended after the first snapshot, bring the newest card into view.
  useEffect(() => {
    const list = listRef.current;
    const readyBefore = wasReady.current;
    wasReady.current = ready;
    const grew = queues.length > previousCount.current;
    previousCount.current = queues.length;
    if (!ready || !readyBefore || !grew || !list) return;
    const reduceMotion = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
    list.scrollTo({ top: list.scrollHeight, behavior: reduceMotion ? 'auto' : 'smooth' });
  }, [queues.length, ready]);

  return (
    <section className="queue-panel" aria-labelledby="queue-heading">
      <div className="queue-header">
        <div className="queue-heading">
          <div className="queue-title-row">
            <h2 id="queue-heading">{t.queuePane}</h2>
            <span className="count-badge">{queues.length}</span>
          </div>
          <p className="queue-hint" title={t.queueHint}>{t.queueHint}</p>
        </div>
        <div className="queue-toolbar">
          <button
            type="button"
            className={`btn btn-sm default-output-button${defaultOutputPath ? ' has-path' : ''}`}
            onClick={onPickDefaultOutput}
            title={defaultOutputPath ? `${t.editDefaultOutput}: ${defaultOutputPath}` : t.defaultOutputLocation}
          >
            <Icon name="folder" size={14} />
            {defaultOutputPath ? (
              <>
                <span className="default-output-prefix">{t.outputTo}</span>
                <span className="default-output-label">{defaultOutputPath}</span>
              </>
            ) : (
              <span className="default-output-label">{t.defaultOutputLocation}</span>
            )}
          </button>
        </div>
        <div className="global-actions">
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={onGlobalStart}
            disabled={!hasStartable || globalRunning}
            title={globalRunning ? t.globalRunningHint : t.globalStartHint}
          >
            <Icon name="play" size={14} />
            <span>{t.global}</span>
          </button>
          <button
            type="button"
            className="btn btn-outline btn-sm"
            onClick={() => onSetGlobalPaused(!globalPaused)}
            disabled={!canToggleGlobalPause}
            title={globalPaused ? t.globalResumeHint : t.globalPauseHint}
          >
            <Icon name={globalPaused ? 'play' : 'pause'} size={14} />
            <span>{globalPauseLabel}</span>
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-quiet-danger btn-sm queue-clear-btn"
            onClick={onClear}
            disabled={!hasQueues}
            title={t.clearHint}
          >
            <Icon name="trash" size={14} />
            <span>{t.clearQueue}</span>
          </button>
        </div>
      </div>

      <QueueOverview t={t} summary={summary} />

      <div className="queues" ref={listRef}>
        {queues.length === 0 ? (
          <EmptyState t={t} />
        ) : (
          queues.map((queue) => (
            <QueueCard
              key={queue.id}
              queue={queue}
              t={t}
              onStart={onStart}
              onPause={onPause}
              onResume={onResume}
              onCancel={onCancel}
              onRetry={onRetry}
              onPickOutput={onPickOutput}
              onUpdateSettings={onUpdateSettings}
              onToggleTarget={onToggleTarget}
              onEditKey={onEditKey}
              onLoadKey={onLoadKey}
              onDetectKey={onDetectKey}
              onToggleFileScope={onToggleFileScope}
              outputMissing={!queue.outputPath}
              onRemove={onRemove}
              activeFile={activeFiles[queue.id]}
              blockedByGlobalBatch={globalRunning}
            />
          ))
        )}
      </div>
    </section>
  );
}
