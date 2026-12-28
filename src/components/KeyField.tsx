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

export function KeyField(props: KeyFieldProps) {
  const optional = () => props.optional ?? true;
  return (
    <div class="field-group">
      <div class="label-row">
        <label for="key-input" class="field-label">
          {props.t.keyLabel}
          <span class={`optional-tag${optional() ? '' : ' is-required'}`}>
            {optional() ? props.t.optional : props.t.required}
          </span>
        </label>
        <button
          type="button"
          class="detect-button"
          onClick={() => props.onDetect()}
          disabled={props.detecting}
        >
          <Icon name="scan" size={14} />
          <span>{props.detecting ? props.t.detecting : props.t.detect}</span>
        </button>
      </div>
      <div class="input-shell">
        <Icon name="key" size={16} />
        <input
          id="key-input"
          value={props.value}
          onInput={(event) => props.onChange(event.currentTarget.value)}
          placeholder={props.t.keyPlaceholder}
          spellcheck="false"
          autocomplete="off"
          autocapitalize="off"
          aria-required={optional() ? 'false' : 'true'}
        />
      </div>
    </div>
  );
}
