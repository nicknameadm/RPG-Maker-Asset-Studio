import { useState, type ReactNode } from 'react';
import type { QueueSnapshot } from '../api';
import { MODE_ICON } from '../config';
import type { Copy } from '../i18n';
import { Icon, type IconName } from '../icons';
import {
  canCancelQueue,
  canRetryQueue,
  primaryActionFor,
  queuePercent,
  type PrimaryAction,
} from '../lib/progress';

interface QueueCardProps {
  queue: QueueSnapshot;
  t: Copy;
  onStart: () => void;
  onPause: () => void;
  onResume: () => void;
  onCancel: () => void;
  onRetry: () => void;
  onPickOutput: () => void;
  onUpdateSettings: () => void;
  onToggleTarget: () => void;
  onEditKey: (key: string) => void;
  onDetectKey: () => Promise<string | null>;
  onToggleFileScope: () => void;
  outputMissing: boolean;
  onRemove: () => void;
}

const PRIMARY_META: Record<PrimaryAction, { icon: IconName; label: 'start' | 'pause' | 'resume' }> = {
  start: { icon: 'play', label: 'start' },
  pause: { icon: 'pause', label: 'pause' },
  resume: { icon: 'play', label: 'resume' },
};

export function QueueCard({
  queue,
  t,
  onStart,
  onPause,
  onResume,
  onCancel,
  onRetry,
  onPickOutput,
  onUpdateSettings,
  onToggleTarget,
  onEditKey,
  onDetectKey,
  onToggleFileScope,
  outputMissing,
  onRemove,
}: QueueCardProps) {
  const [keyEditorOpen, setKeyEditorOpen] = useState(false);
  const [keyValue, setKeyValue] = useState('');
  const [detectingKey, setDetectingKey] = useState(false);
  const [keyError, setKeyError] = useState('');
  const progress = queuePercent(queue.processed, queue.total);
  const canCancel = canCancelQueue(queue.status);
  const canRetry = canRetryQueue(queue);
  const outputLabel = queue.outputMode === 'zip' ? t.zip : t.folder;

  const primaryKind = primaryActionFor(queue.status);
  const primaryHandlers: Record<PrimaryAction, () => void> = {
    start: onStart,
    pause: onPause,
    resume: onResume,
  };
  let primaryAction: ReactNode = null;
  if (primaryKind) {
    const meta = PRIMARY_META[primaryKind];
    primaryAction = (
      <button type="button" className="btn btn-soft btn-sm" onClick={primaryHandlers[primaryKind]}>
        <Icon name={meta.icon} size={13} />
        <span>{t[meta.label]}</span>
      </button>
    );
  }

  return (
    <article className={`queue-card status-${queue.status}`}>
      <div className="queue-card-top">
        <div className="queue-identity">
          <span className={`status-pill ${queue.status}`} title={t[queue.status]}>
            <i />
            {t[queue.status]}
          </span>
          <h3 title={queue.source}>{queue.name}</h3>
        </div>
        <div className="queue-card-actions">
          <button
            type="button"
            className="icon-button"
            onClick={onRemove}
            aria-label={`${t.remove} ${queue.name}`}
            title={t.remove}
          >
            <Icon name="x" size={16} />
          </button>
          {canCancel && (
            <button type="button" className="btn btn-ghost btn-quiet-danger btn-sm" onClick={onCancel}>
              <Icon name="stop" size={11} />
              <span>{t.cancel}</span>
            </button>
          )}
          {primaryAction}
        </div>
      </div>

      <div className="queue-meta">
        <span className="meta-chip" title={t[queue.mode]}>
          <Icon name={MODE_ICON[queue.mode]} size={13} />
          {t[queue.mode]}
        </span>
        <button
          type="button"
          className={`meta-chip key-meta-chip editable-meta-chip${queue.hasKey ? ' has-key' : ' no-key'}`}
          onClick={() => { setKeyValue(queue.key); setKeyError(''); setKeyEditorOpen((open) => !open); }}
          disabled={queue.status === 'running' || queue.status === 'paused'}
          aria-label={queue.hasKey ? t.keyAvailable : t.keyMissing}
          title={`${queue.hasKey ? t.keyAvailable : t.keyMissing} · ${t.editKey}`}
        >
          <Icon name="key" size={13} />
        </button>
        <button type="button" className="meta-chip editable-meta-chip" onClick={onUpdateSettings} disabled={queue.status === 'running' || queue.status === 'paused'} title={t.editOutputMode}>
          <Icon name={queue.outputMode === 'zip' ? 'archive' : 'folder'} size={13} />
          {outputLabel}
        </button>
        <button type="button" className="meta-chip editable-meta-chip" onClick={onToggleFileScope} disabled={queue.status === 'running' || queue.status === 'paused'} title={t.editFileScope}>
          {queue.fileScope === 'all' ? t.allFiles : t.encryptedOnly}
        </button>
        {queue.mode === 'encrypt' && (
          <button type="button" className="meta-chip engine-meta-chip editable-meta-chip" onClick={onToggleTarget} disabled={queue.status === 'running' || queue.status === 'paused'} title={t.editTarget}>
            <strong>{queue.targetVersion.toUpperCase()}</strong>
          </button>
        )}
        <button type="button" className={`meta-chip editable-meta-chip output-path-chip output-path-button${outputMissing ? ' is-missing' : ''}`} onClick={onPickOutput} disabled={queue.status === 'running' || queue.status === 'paused'} title={queue.outputPath ?? t.chooseOutputLocation}>
          <Icon name="folder" size={13} />
          <span>{queue.outputPath ?? t.chooseOutputLocation}</span>
        </button>
        {queue.failed > 0 && (
          <span className="meta-chip danger" title={`${queue.failed} ${t.failed}`}>
            <Icon name="alert" size={13} />
            {queue.failed} {t.failed}
          </span>
        )}
        <span className="queue-count">{queue.processed} / {queue.total} {t.files}</span>
      </div>

      {keyEditorOpen && (
        <div className="queue-key-editor">
          <input
            value={keyValue}
            onChange={(event) => setKeyValue(event.target.value)}
            placeholder={t.keyPlaceholder}
            aria-label={t.keyLabel}
            spellCheck={false}
            autoComplete="off"
          />
          <button type="button" className="btn btn-outline btn-sm" disabled={detectingKey} onClick={async () => {
            setDetectingKey(true);
            try {
              const found = await onDetectKey();
              if (found) {
                setKeyValue(found);
                setKeyError('');
              } else {
                setKeyError(t.queueKeyMissing);
              }
            } catch (error) {
              setKeyError(String(error));
            } finally {
              setDetectingKey(false);
            }
          }}>{detectingKey ? t.detecting : t.detect}</button>
          <button type="button" className="btn btn-primary btn-sm" onClick={() => {
            onEditKey(keyValue);
            setKeyEditorOpen(false);
          }}>{t.saveKey}</button>
          <button type="button" className="btn btn-ghost btn-sm" onClick={() => setKeyEditorOpen(false)}>{t.cancel}</button>
          {keyError && <span className="queue-key-error" role="alert">{keyError}</span>}
        </div>
      )}

      <div className="progress-row">
        <div
          className="progress"
          role="progressbar"
          aria-label={`${queue.name} ${t.overall}`}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={progress}
        >
          <i style={{ width: `${progress}%` }} />
        </div>
        <span className="progress-value">{progress}%</span>
      </div>

      {outputMissing && (
        <div className="queue-inline-error" role="alert">
          <Icon name="alert" size={13} />
          <span>{t.outputNotSet}</span>
        </div>
      )}

      {canRetry && (
        <div className="queue-footer">
          <button type="button" className="btn btn-warn btn-sm" onClick={onRetry}>
            <Icon name="retry" size={13} />
            <span>{t.retry}</span>
          </button>
        </div>
      )}

      {queue.errors.length > 0 && (
        <details className="errors">
          <summary>
            <span>
              <Icon name="alert" size={14} />
              {t.errors} ({queue.errors.length})
            </span>
            <Icon name="chevronDown" size={14} className="details-chevron" />
          </summary>
          <ul>
            {queue.errors.map((error, index) => (
              <li key={`${queue.id}-error-${index}`}>{error}</li>
            ))}
          </ul>
        </details>
      )}
    </article>
  );
}
