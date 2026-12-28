import type { TargetVersion } from '../api';
import { TARGETS } from '../config';
import type { Copy } from '../i18n';
import { handleChoiceKeyDown } from '../lib/choices';

interface TargetSelectorProps {
  t: Copy;
  targetVersion: TargetVersion;
  onChange: (version: TargetVersion) => void;
}

export function TargetSelector(props: TargetSelectorProps) {
  return (
    <div class="field-group">
      <span class="field-label" id="target-label">
        {props.t.target}
      </span>
      <div
        class="choice-group"
        role="radiogroup"
        aria-labelledby="target-label"
        onKeyDown={(event) => handleChoiceKeyDown(event)}
      >
        {TARGETS.map((item) => (
          <button
            type="button"
            role="radio"
            aria-checked={props.targetVersion === item.id ? 'true' : 'false'}
            tabindex={props.targetVersion === item.id ? 0 : -1}
            class={`engine-choice${props.targetVersion === item.id ? ' active' : ''}`}
            onClick={() => props.onChange(item.id)}
          >
            <span class="engine-code">{item.code}</span>
            <span class="engine-sep" aria-hidden="true" />
            <span class="engine-name">RPG Maker</span>
          </button>
        ))}
      </div>
    </div>
  );
}
