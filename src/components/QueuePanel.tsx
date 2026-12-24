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
  summary: ProgressSummary;
  globalPaused: boolean;
  globalRunning: boolean;
  defaultOutputPath: string | null;
  onPickDefaultOutput: () => void;
  onGlobalStart: () => void;
  onToggleGlobalPause: () => void;
  onStart: (queue: QueueSnapshot) => void;
  onPause: (queueId: string) => void;
  onResume: (queueId: string) => void;
  onCancel: (queueId: string) => void;
  onRetry: (queueId: string) => void;
  onPickOutput: (queueId: string) => void;
  onUpdateSettings: (queue: QueueSnapshot) => void;
  onToggleTarget: (queue: QueueSnapshot) => void;
  onToggleFileScope: (queue: QueueSnapshot) => void;
  onEditKey: (queue: QueueSnapshot, key: string) => void;
  onDetectKey: (queue: QueueSnapshot) => Promise<string | null>;
  onRemove: (queueId: string) => void;
  onClear: () => void;
}

export function QueuePanel({
  t,
  queues,
  summary,
  globalPaused,
  globalRunning,
  defaultOutputPath,
  onPickDefaultOutput,
  onGlobalStart,
  onToggleGlobalPause,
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
  onDetectKey,
  onRemove,
  onClear,
}: QueuePanelProps) {
  const hasQueues = queues.length > 0;
  const globalPauseLabel = globalPaused ? t.globalResume : t.globalPause;

  return (
    <section className="queue-panel" aria-labelledby="queue-heading">
      <div className="queue-header">
        <div className="queue-heading">
          <div className="queue-title-row">
            <h2 id="queue-heading">{t.queuePane}</h2>
            <span className="count-badge">{queues.length}</span>
          </div>
          <p className="queue-hint">{t.queueHint}</p>
        </div>
        <div className="queue-toolbar">
          <button
            type="button"
            className="btn btn-outline btn-sm default-output-button"
            onClick={onPickDefaultOutput}
            title={defaultOutputPath ?? t.defaultOutputLocation}
          >
            <Icon name="folder" size={14} />
            <span className="default-output-label">{defaultOutputPath ?? t.defaultOutputLocation}</span>
          </button>
        </div>
        <div className="global-actions">
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={onGlobalStart}
            disabled={!hasQueues || globalRunning}
          >
            <Icon name="play" size={14} />
            <span>{t.global}</span>
          </button>
          <button
            type="button"
            className="btn btn-outline btn-sm"
            onClick={onToggleGlobalPause}
            disabled={!hasQueues}
          >
            <Icon name={globalPaused ? 'play' : 'pause'} size={14} />
            <span>{globalPauseLabel}</span>
          </button>
          <button
            type="button"
            className="btn btn-ghost btn-quiet-danger btn-sm queue-clear-btn"
            onClick={onClear}
            disabled={!hasQueues}
          >
            <Icon name="trash" size={14} />
            <span>{t.clearQueue}</span>
          </button>
        </div>
      </div>

      <QueueOverview t={t} summary={summary} />

      <div className="queues">
        {queues.length === 0 ? (
          <EmptyState t={t} />
        ) : (
          queues.map((queue) => (
            <QueueCard
              key={queue.id}
              queue={queue}
              t={t}
              onStart={() => onStart(queue)}
              onPause={() => onPause(queue.id)}
              onResume={() => onResume(queue.id)}
              onCancel={() => onCancel(queue.id)}
              onRetry={() => onRetry(queue.id)}
              onPickOutput={() => onPickOutput(queue.id)}
              onUpdateSettings={() => onUpdateSettings(queue)}
              onToggleTarget={() => onToggleTarget(queue)}
              onEditKey={(key) => onEditKey(queue, key)}
              onDetectKey={() => onDetectKey(queue)}
              onToggleFileScope={() => onToggleFileScope(queue)}
              outputMissing={!queue.outputPath}
              onRemove={() => onRemove(queue.id)}
            />
          ))
        )}
      </div>
    </section>
  );
}
