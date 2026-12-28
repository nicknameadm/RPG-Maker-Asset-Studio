import type { Copy } from '../i18n';
import { Icon } from '../icons';

interface SourceAreaProps {
  t: Copy;
  dragging: boolean;
  onPickFolder: () => void;
  onPickFiles: () => void;
}

export function SourceArea(props: SourceAreaProps) {
  return (
    <div class="source-area">
      <button
        type="button"
        class={`drop-zone${props.dragging ? ' dragging' : ''}`}
        onClick={() => props.onPickFolder()}
        title={props.t.dropSub}
      >
        <span class="drop-icon">
          <Icon name={props.dragging ? 'check' : 'download'} size={21} />
        </span>
        <span class="drop-copy">
          <strong>{props.dragging ? props.t.dropActive : props.t.dropTitle}</strong>
          <small>{props.dragging ? props.t.dropActiveSub : props.t.dropSub}</small>
        </span>
      </button>
      <div class="add-actions">
        <button type="button" class="btn btn-primary" onClick={() => props.onPickFolder()}>
          <Icon name="folderPlus" size={16} />
          <span>{props.t.addFolder}</span>
        </button>
        <button type="button" class="btn btn-outline" onClick={() => props.onPickFiles()}>
          <Icon name="filePlus" size={16} />
          <span>{props.t.addFiles}</span>
        </button>
      </div>
    </div>
  );
}
