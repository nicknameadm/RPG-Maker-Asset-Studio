import type { Copy } from '../i18n';
import { Icon } from '../icons';

interface SourceAreaProps {
  t: Copy;
  dragging: boolean;
  onPickFolder: () => void;
  onPickFiles: () => void;
}

export function SourceArea({ t, dragging, onPickFolder, onPickFiles }: SourceAreaProps) {
  return (
    <div className="source-area">
      <button
        type="button"
        className={`drop-zone${dragging ? ' dragging' : ''}`}
        onClick={onPickFolder}
        title={t.dropSub}
      >
        <span className="drop-icon"><Icon name={dragging ? 'check' : 'download'} size={21} /></span>
        <span className="drop-copy">
          <strong>{dragging ? t.dropActive : t.dropTitle}</strong>
          <small>{dragging ? t.dropActiveSub : t.dropSub}</small>
        </span>
      </button>
      <div className="add-actions">
        <button type="button" className="btn btn-primary" onClick={onPickFolder}>
          <Icon name="folderPlus" size={16} />
          <span>{t.addFolder}</span>
        </button>
        <button type="button" className="btn btn-outline" onClick={onPickFiles}>
          <Icon name="filePlus" size={16} />
          <span>{t.addFiles}</span>
        </button>
      </div>
    </div>
  );
}
