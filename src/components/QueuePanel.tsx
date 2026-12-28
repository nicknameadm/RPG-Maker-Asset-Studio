import { For, Show, createEffect, untrack } from 'solid-js';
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

export function QueuePanel(props: QueuePanelProps) {
  const hasQueues = () => props.queues.length > 0;
  const globalPauseLabel = () => (props.globalPaused ? props.t.globalResume : props.t.globalPause);
  const hasStartable = () =>
    props.queues.some(
      (queue) => (queue.status === 'ready' || queue.status === 'cancelled') && !queue.scanning
    );
  const canToggleGlobalPause = () =>
    props.globalPaused || props.queues.some((queue) => queue.status === 'running');
  let list: HTMLDivElement | undefined;

  // 只在之前已就绪、队列数量增长时滚动到最新卡片；首帧快照与普通进度更新都不触发滚动。
  let previousCount = untrack(() => props.queues.length);
  let wasReady = untrack(() => props.ready);
  createEffect(
    () => ({ ready: props.ready, count: props.queues.length }),
    ({ ready, count }) => {
      const readyBefore = wasReady;
      wasReady = ready;
      const grew = count > previousCount;
      previousCount = count;
      if (!ready || !readyBefore || !grew || !list) return;
      const reduceMotion = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;
      list.scrollTo({ top: list.scrollHeight, behavior: reduceMotion ? 'auto' : 'smooth' });
    }
  );

  return (
    <section class="queue-panel" aria-labelledby="queue-heading">
      <div class="queue-header">
        <div class="queue-heading">
          <div class="queue-title-row">
            <h2 id="queue-heading">{props.t.queuePane}</h2>
            <span class="count-badge">{props.queues.length}</span>
          </div>
          <p class="queue-hint" title={props.t.queueHint}>
            {props.t.queueHint}
          </p>
        </div>
        <div class="queue-toolbar">
          <button
            type="button"
            class={`btn btn-sm default-output-button${props.defaultOutputPath ? ' has-path' : ''}`}
            onClick={() => props.onPickDefaultOutput()}
            title={
              props.defaultOutputPath
                ? `${props.t.editDefaultOutput}: ${props.defaultOutputPath}`
                : props.t.defaultOutputLocation
            }
          >
            <Icon name="folder" size={14} />
            <Show
              when={props.defaultOutputPath}
              fallback={<span class="default-output-label">{props.t.defaultOutputLocation}</span>}
            >
              {(path) => (
                <>
                  <span class="default-output-prefix">{props.t.outputTo}</span>
                  <span class="default-output-label">{path()}</span>
                </>
              )}
            </Show>
          </button>
        </div>
        <div class="global-actions">
          <button
            type="button"
            class="btn btn-primary btn-sm"
            onClick={() => props.onGlobalStart()}
            disabled={!hasStartable() || props.globalRunning}
            title={props.globalRunning ? props.t.globalRunningHint : props.t.globalStartHint}
          >
            <Icon name="play" size={14} />
            <span>{props.t.global}</span>
          </button>
          <button
            type="button"
            class="btn btn-outline btn-sm"
            onClick={() => props.onSetGlobalPaused(!props.globalPaused)}
            disabled={!canToggleGlobalPause()}
            title={props.globalPaused ? props.t.globalResumeHint : props.t.globalPauseHint}
          >
            <Icon name={props.globalPaused ? 'play' : 'pause'} size={14} />
            <span>{globalPauseLabel()}</span>
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-quiet-danger btn-sm queue-clear-btn"
            onClick={() => props.onClear()}
            disabled={!hasQueues()}
            title={props.t.clearHint}
          >
            <Icon name="trash" size={14} />
            <span>{props.t.clearQueue}</span>
          </button>
        </div>
      </div>

      <QueueOverview t={props.t} summary={props.summary} />

      <div
        class="queues"
        ref={(el) => {
          list = el;
        }}
      >
        <Show when={props.queues.length > 0} fallback={<EmptyState t={props.t} />}>
          <For each={props.queues} keyed={(queue) => queue.id}>
            {(queue) => (
              <QueueCard
                queue={queue()}
                t={props.t}
                onStart={(item) => props.onStart(item)}
                onPause={(queueId) => props.onPause(queueId)}
                onResume={(queueId) => props.onResume(queueId)}
                onCancel={(queueId) => props.onCancel(queueId)}
                onRetry={(queueId) => props.onRetry(queueId)}
                onPickOutput={(queueId) => props.onPickOutput(queueId)}
                onUpdateSettings={(item) => props.onUpdateSettings(item)}
                onToggleTarget={(item) => props.onToggleTarget(item)}
                onEditKey={(queueId, key) => props.onEditKey(queueId, key)}
                onLoadKey={(queueId) => props.onLoadKey(queueId)}
                onDetectKey={(item) => props.onDetectKey(item)}
                onToggleFileScope={(item) => props.onToggleFileScope(item)}
                outputMissing={!queue().outputPath}
                onRemove={(queueId) => props.onRemove(queueId)}
                activeFile={props.activeFiles[queue().id]}
                blockedByGlobalBatch={props.globalRunning}
              />
            )}
          </For>
        </Show>
      </div>
    </section>
  );
}
