import type { TargetVersion } from '../api';
import { TARGETS } from '../config';
import type { Copy } from '../i18n';
import { handleChoiceKeyDown } from '../lib/choices';

interface TargetSelectorProps {
  t: Copy;
  targetVersion: TargetVersion;
  onChange: (version: TargetVersion) => void;
}

export function TargetSelector({ t, targetVersion, onChange }: TargetSelectorProps) {
  return (
    <div className="field-group">
      <span className="field-label" id="target-label">{t.target}</span>
      <div className="choice-group" role="radiogroup" aria-labelledby="target-label" onKeyDown={handleChoiceKeyDown}>
        {TARGETS.map((item) => (
          <button
            key={item.id}
            type="button"
            role="radio"
            aria-checked={targetVersion === item.id}
            tabIndex={targetVersion === item.id ? 0 : -1}
            className={`engine-choice${targetVersion === item.id ? ' active' : ''}`}
            onClick={() => onChange(item.id)}
          >
            <span className="engine-code">{item.code}</span>
            <span className="engine-sep" aria-hidden="true" />
            <span className="engine-name">RPG Maker</span>
          </button>
        ))}
      </div>
    </div>
  );
}
