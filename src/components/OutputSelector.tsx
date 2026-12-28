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

export function OutputSelector(props: OutputSelectorProps) {
  return (
    <div class="field-group">
      <span class="field-label" id="output-label">
        {props.t.output}
      </span>
      <div
        class="choice-group"
        role="radiogroup"
        aria-labelledby="output-label"
        onKeyDown={(event) => handleChoiceKeyDown(event)}
      >
        {OUTPUTS.map((item) => (
          <button
            type="button"
            role="radio"
            aria-checked={props.outputMode === item.id ? 'true' : 'false'}
            tabindex={props.outputMode === item.id ? 0 : -1}
            class={props.outputMode === item.id ? 'active' : ''}
            onClick={() => props.onChange(item.id)}
          >
            <Icon name={item.icon} size={15} />
            <span>{props.t[item.label]}</span>
          </button>
        ))}
      </div>
      <p class="field-hint">{props.t.outputHint}</p>
    </div>
  );
}
