import type { NoticeMessage } from '../hooks/useNotice';
import { Icon } from '../icons';

interface NoticeProps {
  notice: NoticeMessage;
  closeLabel: string;
  onDismiss: () => void;
}

export function Notice(props: NoticeProps) {
  return (
    <div class={`notice${props.notice.tone === 'error' ? ' is-error' : ''}`}>
      <Icon name={props.notice.tone === 'error' ? 'alert' : 'info'} size={16} />
      <span>{props.notice.message}</span>
      <button
        type="button"
        class="notice-close"
        onClick={() => props.onDismiss()}
        aria-label={props.closeLabel}
      >
        <Icon name="x" size={14} />
      </button>
    </div>
  );
}
