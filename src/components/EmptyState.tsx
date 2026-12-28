import type { Copy } from '../i18n';
import { Icon } from '../icons';

interface EmptyStateProps {
  t: Copy;
}

export function EmptyState(props: EmptyStateProps) {
  return (
    <div class="empty">
      <div class="empty-art" aria-hidden="true">
        <Icon name="inbox" size={30} />
      </div>
      <h3>{props.t.emptyTitle}</h3>
      <p>{props.t.emptyDesc}</p>
      <ol class="empty-steps">
        <li>
          <span>1</span>
          {props.t.step1}
        </li>
        <li>
          <span>2</span>
          {props.t.step2}
        </li>
        <li>
          <span>3</span>
          {props.t.step3}
        </li>
      </ol>
    </div>
  );
}
