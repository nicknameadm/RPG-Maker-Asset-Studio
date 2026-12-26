import type { Copy } from '../i18n';
import { Icon } from '../icons';

interface KeyFieldProps {
  t: Copy;
  value: string;
  onChange: (value: string) => void;
  detecting: boolean;
  onDetect: () => void;
  optional?: boolean;
}

export function KeyField({ t, value, onChange, detecting, onDetect, optional = true }: KeyFieldProps) {
  return (
    <div className="field-group">
      <div className="label-row">
        <label htmlFor="key-input" className="field-label">
          {t.keyLabel}
          <span className={`optional-tag${optional ? '' : ' is-required'}`}>{optional ? t.optional : t.required}</span>
        </label>
        <button type="button" className="detect-button" onClick={onDetect} disabled={detecting}>
          <Icon name="scan" size={14} />
          <span>{detecting ? t.detecting : t.detect}</span>
        </button>
      </div>
      <div className="input-shell">
        <Icon name="key" size={16} />
        <input
          id="key-input"
          value={value}
          onChange={(event) => onChange(event.target.value)}
          placeholder={t.keyPlaceholder}
          spellCheck={false}
          autoComplete="off"
          autoCapitalize="off"
          aria-required={!optional}
        />
      </div>
    </div>
  );
}
