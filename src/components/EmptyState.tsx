import type { Copy } from '../i18n';
import { Icon } from '../icons';

interface EmptyStateProps {
  t: Copy;
}

export function EmptyState({ t }: EmptyStateProps) {
  return (
    <div className="empty">
      <div className="empty-art" aria-hidden="true"><Icon name="inbox" size={30} /></div>
      <h3>{t.emptyTitle}</h3>
      <p>{t.emptyDesc}</p>
      <ol className="empty-steps">
        <li><span>1</span>{t.step1}</li>
        <li><span>2</span>{t.step2}</li>
        <li><span>3</span>{t.step3}</li>
      </ol>
    </div>
  );
}
