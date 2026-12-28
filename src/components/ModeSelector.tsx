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

// MODES 是静态常量：用普通 map 只创建一次按钮，选中状态由细粒度 class / aria 绑定就地更新。
export function ModeSelector(props: ModeSelectorProps) {
  return (
    <div class="field-group">
      <span class="field-label" id="mode-label">
        {props.t.modeSection}
      </span>
      <div
        class="mode-tabs"
        role="tablist"
        aria-labelledby="mode-label"
        onKeyDown={(event) => handleChoiceKeyDown(event)}
      >
        {MODES.map((item) => (
          <button
            type="button"
            role="tab"
            aria-selected={props.mode === item.id ? 'true' : 'false'}
            tabindex={props.mode === item.id ? 0 : -1}
            class={props.mode === item.id ? 'active' : ''}
            onClick={() => props.onChange(item.id)}
          >
            <Icon name={item.icon} size={17} />
            <span>{props.t[item.id]}</span>
          </button>
        ))}
      </div>
    </div>
  );
}
