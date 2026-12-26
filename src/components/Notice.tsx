import type { NoticeMessage } from '../hooks/useNotice';
import { Icon } from '../icons';

interface NoticeProps {
  notice: NoticeMessage;
  closeLabel: string;
  onDismiss: () => void;
}

export function Notice({ notice, closeLabel, onDismiss }: NoticeProps) {
  return (
    <div className={`notice${notice.tone === 'error' ? ' is-error' : ''}`}>
      <Icon name={notice.tone === 'error' ? 'alert' : 'info'} size={16} />
      <span>{notice.message}</span>
      <button type="button" className="notice-close" onClick={onDismiss} aria-label={closeLabel}>
        <Icon name="x" size={14} />
      </button>
    </div>
  );
}
