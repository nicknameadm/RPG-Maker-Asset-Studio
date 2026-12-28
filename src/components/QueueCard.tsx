import { For, Show, createEffect, createMemo, createSignal } from 'solid-js';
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

const PRIMARY_META: Record<PrimaryAction, { icon: IconName; label: 'start' | 'pause' | 'resume' }> =
  {
    start: { icon: 'play', label: 'start' },
    pause: { icon: 'pause', label: 'pause' },
    resume: { icon: 'play', label: 'resume' },
  };

/**
 * 单条队列卡片。Solid 的细粒度更新让进度事件只改动本卡片内的文本与属性，
 * 同列表的其他卡片和整个队列面板都不会参与计算；卡片实例由 QueuePanel 以 queue.id 为键复用。
 */
export function QueueCard(props: QueueCardProps) {
  const [keyEditorOpen, setKeyEditorOpen] = createSignal(false);
  const [keyValue, setKeyValue] = createSignal('');
  const [loadingKey, setLoadingKey] = createSignal(false);
  const [detectingKey, setDetectingKey] = createSignal(false);
  const [keyError, setKeyError] = createSignal('');

  const progress = createMemo(() => queuePercent(props.queue.processed, props.queue.total));
  const canCancel = () => canCancelQueue(props.queue.status);
  const canRetry = () => canRetryQueue(props.queue);
  const outputLabel = () => (props.queue.outputMode === 'zip' ? props.t.zip : props.t.folder);
  const locked = () =>
    props.queue.status === 'running' || props.queue.status === 'paused' || props.queue.scanning;
  const removeLocked = () => props.queue.status === 'running' || props.queue.scanning;
  const editorId = () => `${props.queue.id}-key-editor`;
  const primaryKind = createMemo(() => primaryActionFor(props.queue.status));
  const primaryBlocked = () =>
    primaryKind() === 'start' && ((props.blockedByGlobalBatch ?? false) || props.queue.scanning);
  const keyLabel = () =>
    props.queue.hasKey ? `${props.t.keyAvailable} (${props.queue.keyMasked})` : props.t.keyMissing;

  // 队列开始运行或进入扫描后，关闭并重置尚未提交的内联密钥编辑器。
  createEffect(
    () => locked(),
    (isLocked) => {
      if (!isLocked) return;
      setKeyEditorOpen(false);
      setKeyError('');
      setLoadingKey(false);
    }
  );

  // 快照里只有掩码；完整密钥在打开编辑器时按需从后端读取，不再随每次进度事件下发。
  async function toggleKeyEditor() {
    if (keyEditorOpen()) {
      setKeyEditorOpen(false);
      return;
    }
    setKeyValue('');
    setKeyError('');
    setKeyEditorOpen(true);
    if (!props.queue.hasKey) return;
    setLoadingKey(true);
    try {
      setKeyValue(await props.onLoadKey(props.queue.id));
    } catch (error) {
      setKeyError(String(error));
    } finally {
      setLoadingKey(false);
    }
  }

  async function handleDetectKey() {
    setDetectingKey(true);
    try {
      const found = await props.onDetectKey(props.queue);
      if (found) {
        setKeyValue(found);
        setKeyError('');
      } else {
        setKeyError(props.t.queueKeyMissing);
      }
    } catch (error) {
      setKeyError(String(error));
    } finally {
      setDetectingKey(false);
    }
  }

  function submitKey() {
    if (loadingKey()) return;
    props.onEditKey(props.queue.id, keyValue());
    setKeyEditorOpen(false);
  }

  function focusEditor(el: HTMLInputElement) {
    queueMicrotask(() => {
      if (el.isConnected) el.focus();
    });
  }

  return (
    <article class={`queue-card status-${props.queue.status}`}>
      <div class="queue-card-top">
        <div class="queue-identity">
          <span class={`status-pill ${props.queue.status}`} title={props.t[props.queue.status]}>
            <i />
            {props.t[props.queue.status]}
          </span>
          <h3 title={props.queue.source}>{props.queue.name}</h3>
        </div>
        <div class="queue-card-actions">
          <button
            type="button"
            class="icon-button"
            onClick={() => props.onRemove(props.queue.id)}
            disabled={removeLocked()}
            aria-label={`${props.t.remove} ${props.queue.name}`}
            title={removeLocked() ? props.t.removeRunningHint : props.t.remove}
          >
            <Icon name="x" size={16} />
          </button>
          <Show when={canCancel()}>
            <button
              type="button"
              class="btn btn-ghost btn-quiet-danger btn-sm"
              onClick={() => props.onCancel(props.queue.id)}
            >
              <Icon name="stop" size={11} />
              <span>{props.t.cancel}</span>
            </button>
          </Show>
          <Show when={primaryKind()}>
            {(kind) => {
              const meta = () => PRIMARY_META[kind()];
              const run = () => {
                const queue = props.queue;
                const action = kind();
                if (action === 'start') props.onStart(queue);
                else if (action === 'pause') props.onPause(queue.id);
                else props.onResume(queue.id);
              };
              return (
                <button
                  type="button"
                  class="btn btn-soft btn-sm"
                  onClick={run}
                  disabled={primaryBlocked()}
                  title={
                    props.queue.scanning
                      ? props.t.scanning
                      : primaryBlocked()
                        ? props.t.globalRunningHint
                        : undefined
                  }
                >
                  <Icon name={meta().icon} size={13} />
                  <span>{props.t[meta().label]}</span>
                </button>
              );
            }}
          </Show>
        </div>
      </div>

      <div class="queue-meta">
        <span class="meta-chip" title={props.t[props.queue.mode]}>
          <Icon name={MODE_ICON[props.queue.mode]} size={13} />
          {props.t[props.queue.mode]}
        </span>
        <button
          type="button"
          class={`meta-chip key-meta-chip editable-meta-chip${props.queue.hasKey ? ' has-key' : ' no-key'}`}
          onClick={() => void toggleKeyEditor()}
          disabled={locked()}
          aria-expanded={keyEditorOpen() ? 'true' : 'false'}
          aria-controls={keyEditorOpen() ? editorId() : undefined}
          aria-label={keyLabel()}
          title={`${keyLabel()} · ${props.t.editKey}`}
        >
          <Icon name="key" size={13} />
        </button>
        <button
          type="button"
          class="meta-chip editable-meta-chip"
          onClick={() => props.onUpdateSettings(props.queue)}
          disabled={locked()}
          title={props.t.editOutputMode}
        >
          <Icon name={props.queue.outputMode === 'zip' ? 'archive' : 'folder'} size={13} />
          {outputLabel()}
        </button>
        <button
          type="button"
          class="meta-chip editable-meta-chip"
          onClick={() => props.onToggleFileScope(props.queue)}
          disabled={locked()}
          title={props.t.editFileScope}
        >
          {props.queue.fileScope === 'all' ? props.t.allFiles : props.t.encryptedOnly}
        </button>
        <Show when={props.queue.mode === 'encrypt'}>
          <button
            type="button"
            class="meta-chip engine-meta-chip editable-meta-chip"
            onClick={() => props.onToggleTarget(props.queue)}
            disabled={locked()}
            title={props.t.editTarget}
          >
            <strong>{props.queue.targetVersion.toUpperCase()}</strong>
          </button>
        </Show>
        <button
          type="button"
          class={`meta-chip editable-meta-chip output-path-chip output-path-button${props.outputMissing ? ' is-missing' : ''}`}
          onClick={() => props.onPickOutput(props.queue.id)}
          disabled={locked()}
          title={props.queue.outputPath ?? props.t.chooseOutputLocation}
        >
          <Icon name="folder" size={13} />
          <span>{props.queue.outputPath ?? props.t.chooseOutputLocation}</span>
        </button>
        <Show when={props.queue.failed > 0}>
          <span class="meta-chip danger" title={`${props.queue.failed} ${props.t.failed}`}>
            <Icon name="alert" size={13} />
            {props.queue.failed} {props.t.failed}
          </span>
        </Show>
        <span class="queue-count">
          {props.queue.processed} / {props.queue.total} {props.t.files}
        </span>
      </div>

      <Show when={keyEditorOpen()}>
        <form
          id={editorId()}
          class="queue-key-editor"
          aria-label={props.t.editKeyPrompt}
          onSubmit={(event) => {
            event.preventDefault();
            submitKey();
          }}
          onKeyDown={(event) => {
            if (event.key === 'Escape') {
              event.stopPropagation();
              setKeyEditorOpen(false);
            }
          }}
        >
          <input
            autofocus={true}
            ref={focusEditor}
            value={keyValue()}
            onInput={(event) => setKeyValue(event.currentTarget.value)}
            placeholder={loadingKey() ? props.t.keyLoading : props.t.keyPlaceholder}
            aria-label={props.t.keyLabel}
            spellcheck="false"
            autocomplete="off"
            autocapitalize="off"
            disabled={loadingKey()}
          />
          <button
            type="button"
            class="btn btn-outline btn-sm"
            disabled={detectingKey() || loadingKey()}
            onClick={() => void handleDetectKey()}
          >
            {detectingKey() ? props.t.detecting : props.t.detect}
          </button>
          <button type="submit" class="btn btn-primary btn-sm" disabled={loadingKey()}>
            {props.t.saveKey}
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-sm"
            onClick={() => setKeyEditorOpen(false)}
          >
            {props.t.cancel}
          </button>
          <Show when={keyError()}>
            <span class="queue-key-error" role="alert">
              {keyError()}
            </span>
          </Show>
        </form>
      </Show>

      <div class="progress-row">
        <div
          class="progress"
          role="progressbar"
          aria-label={`${props.queue.name} ${props.t.overall}`}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={progress()}
          aria-valuetext={`${progress()}% (${props.queue.processed} / ${props.queue.total} ${props.t.files})`}
        >
          <i style={{ width: `${progress()}%` }} />
        </div>
        <span class="progress-value">{progress()}%</span>
      </div>

      <Show when={props.queue.status === 'running' && !props.queue.scanning && props.activeFile}>
        {(activeFile) => (
          <p class="queue-active-file" title={activeFile()}>
            <span>{props.t.latestFile}</span>
            <code>{activeFile()}</code>
          </p>
        )}
      </Show>

      <Show when={props.queue.scanning}>
        <p class="queue-active-file queue-scanning" role="status">
          <span>{props.t.scanning}</span>
        </p>
      </Show>

      <Show when={props.outputMissing && !props.queue.scanning}>
        <div class="queue-inline-error" role="alert">
          <Icon name="alert" size={13} />
          <span>{props.t.outputNotSet}</span>
        </div>
      </Show>

      <Show when={canRetry()}>
        <div class="queue-footer">
          <button
            type="button"
            class="btn btn-warn btn-sm"
            onClick={() => props.onRetry(props.queue.id)}
            title={props.t.retryHint}
          >
            <Icon name="retry" size={13} />
            <span>{props.t.retry}</span>
          </button>
        </div>
      </Show>

      <Show when={props.queue.errors.length > 0}>
        <details class="errors">
          <summary>
            <span>
              <Icon name="alert" size={14} />
              {props.t.errors} ({props.queue.errors.length})
            </span>
            <Icon name="chevronDown" size={14} className="details-chevron" />
          </summary>
          <ul>
            <For each={props.queue.errors} keyed={false}>
              {(error) => <li>{error()}</li>}
            </For>
          </ul>
        </details>
      </Show>
    </article>
  );
}
