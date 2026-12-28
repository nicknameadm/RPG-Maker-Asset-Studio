import { createMemo } from 'solid-js';
import type { Copy } from '../i18n';
import type { ProgressSummary } from '../lib/progress';

interface QueueOverviewProps {
  t: Copy;
  summary: ProgressSummary;
}

export function QueueOverview(props: QueueOverviewProps) {
  // 进度数字和进度条宽度由独立的细粒度绑定消费：任何队列的进度变化只更新这里的几个属性。
  const percent = createMemo(() => props.summary.overallPercent);
  return (
    <div class="overview">
      <div class="overview-row">
        <span class="overview-label">{props.t.overall}</span>
        <span class="overview-numbers">
          <strong>{percent()}%</strong>
          <span>
            {props.summary.processed} / {props.summary.total} {props.t.files}
          </span>
        </span>
      </div>
      <div
        class={props.summary.hasRunning ? 'overview-bar is-active' : 'overview-bar'}
        role="progressbar"
        aria-label={props.t.overall}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent()}
      >
        <i style={{ width: `${percent()}%` }} />
      </div>
    </div>
  );
}
