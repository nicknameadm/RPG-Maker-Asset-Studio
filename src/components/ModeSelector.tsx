import type { Mode } from '../api';
import { MODES } from '../config';
import type { Copy } from '../i18n';
import { Icon } from '../icons';
import { handleChoiceKeyDown } from '../lib/choices';

interface ModeSelectorProps {
  t: Copy;
  mode: Mode;
  onChange: (mode: Mode) => void;
}

export function ModeSelector({ t, mode, onChange }: ModeSelectorProps) {
  return (
    <div className="field-group">
      <span className="field-label" id="mode-label">{t.modeSection}</span>
      <div className="mode-tabs" role="tablist" aria-labelledby="mode-label" onKeyDown={handleChoiceKeyDown}>
        {MODES.map((item) => (
          <button
            key={item.id}
            type="button"
            role="tab"
            aria-selected={mode === item.id}
            tabIndex={mode === item.id ? 0 : -1}
            className={mode === item.id ? 'active' : ''}
            onClick={() => onChange(item.id)}
          >
            <Icon name={item.icon} size={17} />
            <span>{t[item.id]}</span>
          </button>
        ))}
      </div>
    </div>
  );
}
