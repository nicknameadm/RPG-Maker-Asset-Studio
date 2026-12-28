import type { FileScope } from '../api';
import type { Copy } from '../i18n';
import { handleChoiceKeyDown } from '../lib/choices';

interface FileScopeSelectorProps {
  t: Copy;
  value: FileScope;
  onChange: (value: FileScope) => void;
}

export function FileScopeSelector(props: FileScopeSelectorProps) {
  return (
    <div class="field-group">
      <span class="field-label" id="file-scope-label">
        {props.t.fileScope}
      </span>
      <div
        class="choice-group"
        role="radiogroup"
        aria-labelledby="file-scope-label"
        onKeyDown={(event) => handleChoiceKeyDown(event)}
      >
        <button
          type="button"
          role="radio"
          aria-checked={props.value === 'encrypted' ? 'true' : 'false'}
          tabindex={props.value === 'encrypted' ? 0 : -1}
          class={props.value === 'encrypted' ? 'active' : ''}
          onClick={() => props.onChange('encrypted')}
        >
          {props.t.encryptedOnly}
        </button>
        <button
          type="button"
          role="radio"
          aria-checked={props.value === 'all' ? 'true' : 'false'}
          tabindex={props.value === 'all' ? 0 : -1}
          class={props.value === 'all' ? 'active' : ''}
          onClick={() => props.onChange('all')}
        >
          {props.t.allFiles}
        </button>
      </div>
      <p class="field-hint">
        {props.value === 'all' ? props.t.allFilesHint : props.t.encryptedOnlyHint}
      </p>
    </div>
  );
}
