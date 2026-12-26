import type { OutputMode } from '../api';
import { OUTPUTS } from '../config';
import type { Copy } from '../i18n';
import { Icon } from '../icons';
import { handleChoiceKeyDown } from '../lib/choices';

interface OutputSelectorProps {
  t: Copy;
  outputMode: OutputMode;
  onChange: (mode: OutputMode) => void;
}

export function OutputSelector({ t, outputMode, onChange }: OutputSelectorProps) {
  return (
    <div className="field-group">
      <span className="field-label" id="output-label">{t.output}</span>
      <div className="choice-group" role="radiogroup" aria-labelledby="output-label" onKeyDown={handleChoiceKeyDown}>
        {OUTPUTS.map((item) => (
          <button
            key={item.id}
            type="button"
            role="radio"
            aria-checked={outputMode === item.id}
            tabIndex={outputMode === item.id ? 0 : -1}
            className={outputMode === item.id ? 'active' : ''}
            onClick={() => onChange(item.id)}
          >
            <Icon name={item.icon} size={15} />
            <span>{t[item.label]}</span>
          </button>
        ))}
      </div>
      <p className="field-hint">{t.outputHint}</p>
    </div>
  );
}
