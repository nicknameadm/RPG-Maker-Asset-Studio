import type { Copy } from '../i18n';
import type { ProgressSummary } from '../lib/progress';

interface QueueOverviewProps {
  t: Copy;
  summary: ProgressSummary;
}

export function QueueOverview({ t, summary }: QueueOverviewProps) {
  const { processed, total, overallPercent, hasRunning } = summary;
  return (
    <div className="overview">
      <div className="overview-row">
        <span className="overview-label">{t.overall}</span>
        <span className="overview-numbers">
          <strong>{overallPercent}%</strong>
          <span>{processed} / {total} {t.files}</span>
        </span>
      </div>
      <div
        className={`overview-bar${hasRunning ? ' is-active' : ''}`}
        role="progressbar"
        aria-label={t.overall}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={overallPercent}
      >
        <i style={{ width: `${overallPercent}%` }} />
      </div>
    </div>
  );
}
