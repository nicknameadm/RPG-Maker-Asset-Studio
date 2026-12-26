import { memo, useEffect, useState, type ReactNode } from 'react';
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
  onStart: (queue: QueueSnapshot) => void;
  onPause: (queueId: string) => void;
  onResume: (queueId: string) => void;
  onCancel: (queueId: string) => void;
  onRetry: (queueId: string) => void;
  onPickOutput: (queueId: string) => void;
  onUpdateSettings: (queue: QueueSnapshot) => void;
  onToggleTarget: (queue: QueueSnapshot) => void;
  onEditKey: (queueId: string, key: string) => void;
  onLoadKey: (queueId: string) => Promise<string>;
  onDetectKey: (queue: QueueSnapshot) => Promise<string | null>;
  onToggleFileScope: (queue: QueueSnapshot) => void;
  outputMissing: boolean;
  onRemove: (queueId: string) => void;
  activeFile?: string;
  blockedByGlobalBatch?: boolean;
}

const PRIMARY_META: Record<PrimaryAction, { icon: IconName; label: 'start' | 'pause' | 'resume' }> = {
  start: { icon: 'play', label: 'start' },
  pause: { icon: 'pause', label: 'pause' },
  resume: { icon: 'play', label: 'resume' },
};

export const QueueCard = memo(function QueueCard({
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
  onLoadKey,
  onDetectKey,
  onToggleFileScope,
  outputMissing,
  onRemove,
  activeFile,
  blockedByGlobalBatch = false,
}: QueueCardProps) {
  const [keyEditorOpen, setKeyEditorOpen] = useState(false);
  const [keyValue, setKeyValue] = useState('');
  const [loadingKey, setLoadingKey] = useState(false);
  const [detectingKey, setDetectingKey] = useState(false);
  const [keyError, setKeyError] = useState('');
  const progress = queuePercent(queue.processed, queue.total);
  const canCancel = canCancelQueue(queue.status);
  const canRetry = canRetryQueue(queue);
  const outputLabel = queue.outputMode === 'zip' ? t.zip : t.folder;
  const locked = queue.status === 'running' || queue.status === 'paused' || queue.scanning;
  const removeLocked = queue.status === 'running' || queue.scanning;
  const editorId = `${queue.id}-key-editor`;

  // 队列开始运行或进入扫描后，关闭并重置尚未提交的内联密钥编辑器。
  useEffect(() => {
    if (locked) {
      setKeyEditorOpen(false);
      setKeyError('');
      setLoadingKey(false);
    }
  }, [locked]);

  const primaryKind = primaryActionFor(queue.status);
  const primaryBlocked = primaryKind === 'start' && (blockedByGlobalBatch || queue.scanning);
  let primaryAction: ReactNode = null;
  if (primaryKind) {
    const meta = PRIMARY_META[primaryKind];
    primaryAction = (
      <button
        type="button"
        className="btn btn-soft btn-sm"
        onClick={primaryKind === 'start' ? () => onStart(queue) : primaryKind === 'pause' ? () => onPause(queue.id) : () => onResume(queue.id)}
        disabled={primaryBlocked}
        title={queue.scanning ? t.scanning : primaryBlocked ? t.globalRunningHint : undefined}
      >
        <Icon name={meta.icon} size={13} />
        <span>{t[meta.label]}</span>
      </button>
    );
  }

  // 快照里只有掩码；完整密钥在打开编辑器时按需从后端读取，不再随每次进度事件下发。
  async function toggleKeyEditor() {
    if (keyEditorOpen) {
      setKeyEditorOpen(false);
      return;
    }
    setKeyValue('');
    setKeyError('');
    setKeyEditorOpen(true);
    if (!queue.hasKey) return;
    setLoadingKey(true);
    try {
      setKeyValue(await onLoadKey(queue.id));
    } catch (error) {
      setKeyError(String(error));
    } finally {
      setLoadingKey(false);
    }
  }

  async function handleDetectKey() {
    setDetectingKey(true);
    try {
      const found = await onDetectKey(queue);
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
  }

  const keyLabel = queue.hasKey ? `${t.keyAvailable} (${queue.keyMasked})` : t.keyMissing;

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
            onClick={() => onRemove(queue.id)}
            disabled={removeLocked}
            aria-label={`${t.remove} ${queue.name}`}
            title={removeLocked ? t.removeRunningHint : t.remove}
          >
            <Icon name="x" size={16} />
          </button>
          {canCancel && (
            <button type="button" className="btn btn-ghost btn-quiet-danger btn-sm" onClick={() => onCancel(queue.id)}>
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
          onClick={() => void toggleKeyEditor()}
          disabled={locked}
          aria-expanded={keyEditorOpen}
          aria-controls={keyEditorOpen ? editorId : undefined}
          aria-label={keyLabel}
          title={`${keyLabel} · ${t.editKey}`}
        >
          <Icon name="key" size={13} />
        </button>
        <button type="button" className="meta-chip editable-meta-chip" onClick={() => onUpdateSettings(queue)} disabled={locked} title={t.editOutputMode}>
          <Icon name={queue.outputMode === 'zip' ? 'archive' : 'folder'} size={13} />
          {outputLabel}
        </button>
        <button type="button" className="meta-chip editable-meta-chip" onClick={() => onToggleFileScope(queue)} disabled={locked} title={t.editFileScope}>
          {queue.fileScope === 'all' ? t.allFiles : t.encryptedOnly}
        </button>
        {queue.mode === 'encrypt' && (
          <button type="button" className="meta-chip engine-meta-chip editable-meta-chip" onClick={() => onToggleTarget(queue)} disabled={locked} title={t.editTarget}>
            <strong>{queue.targetVersion.toUpperCase()}</strong>
          </button>
        )}
        <button type="button" className={`meta-chip editable-meta-chip output-path-chip output-path-button${outputMissing ? ' is-missing' : ''}`} onClick={() => onPickOutput(queue.id)} disabled={locked} title={queue.outputPath ?? t.chooseOutputLocation}>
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
        <form
          id={editorId}
          className="queue-key-editor"
          aria-label={t.editKeyPrompt}
          onSubmit={(event) => {
            event.preventDefault();
            if (loadingKey) return;
            onEditKey(queue.id, keyValue);
            setKeyEditorOpen(false);
          }}
          onKeyDown={(event) => {
            if (event.key === 'Escape') {
              event.stopPropagation();
              setKeyEditorOpen(false);
            }
          }}
        >
          <input
            autoFocus
            value={keyValue}
            onChange={(event) => setKeyValue(event.target.value)}
            placeholder={loadingKey ? t.keyLoading : t.keyPlaceholder}
            aria-label={t.keyLabel}
            spellCheck={false}
            autoComplete="off"
            autoCapitalize="off"
            disabled={loadingKey}
          />
          <button type="button" className="btn btn-outline btn-sm" disabled={detectingKey || loadingKey} onClick={() => void handleDetectKey()}>
            {detectingKey ? t.detecting : t.detect}
          </button>
          <button type="submit" className="btn btn-primary btn-sm" disabled={loadingKey}>{t.saveKey}</button>
          <button type="button" className="btn btn-ghost btn-sm" onClick={() => setKeyEditorOpen(false)}>{t.cancel}</button>
          {keyError && <span className="queue-key-error" role="alert">{keyError}</span>}
        </form>
      )}

      <div className="progress-row">
        <div
          className="progress"
          role="progressbar"
          aria-label={`${queue.name} ${t.overall}`}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={progress}
          aria-valuetext={`${progress}% (${queue.processed} / ${queue.total} ${t.files})`}
        >
          <i style={{ width: `${progress}%` }} />
        </div>
        <span className="progress-value">{progress}%</span>
      </div>

      {queue.status === 'running' && activeFile && !queue.scanning && (
        <p className="queue-active-file" title={activeFile}>
          <span>{t.latestFile}</span>
          <code>{activeFile}</code>
        </p>
      )}

      {queue.scanning && (
        <p className="queue-active-file queue-scanning" role="status">
          <span>{t.scanning}</span>
        </p>
      )}

      {outputMissing && !queue.scanning && (
        <div className="queue-inline-error" role="alert">
          <Icon name="alert" size={13} />
          <span>{t.outputNotSet}</span>
        </div>
      )}

      {canRetry && (
        <div className="queue-footer">
          <button type="button" className="btn btn-warn btn-sm" onClick={() => onRetry(queue.id)} title={t.retryHint}>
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
});
