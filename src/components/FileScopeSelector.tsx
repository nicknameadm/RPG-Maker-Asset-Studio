import type { FileScope } from '../api';
import type { Copy } from '../i18n';
import { handleChoiceKeyDown } from '../lib/choices';

interface FileScopeSelectorProps {
  t: Copy;
  value: FileScope;
  onChange: (value: FileScope) => void;
}

export function FileScopeSelector({ t, value, onChange }: FileScopeSelectorProps) {
  return (
    <div className="field-group">
      <span className="field-label" id="file-scope-label">{t.fileScope}</span>
      <div className="choice-group" role="radiogroup" aria-labelledby="file-scope-label" onKeyDown={handleChoiceKeyDown}>
        <button type="button" role="radio" aria-checked={value === 'encrypted'} tabIndex={value === 'encrypted' ? 0 : -1} className={value === 'encrypted' ? 'active' : ''} onClick={() => onChange('encrypted')}>
          {t.encryptedOnly}
        </button>
        <button type="button" role="radio" aria-checked={value === 'all'} tabIndex={value === 'all' ? 0 : -1} className={value === 'all' ? 'active' : ''} onClick={() => onChange('all')}>
          {t.allFiles}
        </button>
      </div>
      <p className="field-hint">{value === 'all' ? t.allFilesHint : t.encryptedOnlyHint}</p>
    </div>
  );
}
