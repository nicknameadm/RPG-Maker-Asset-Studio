import { Show } from 'solid-js';
import type { FileScope, Mode, OutputMode, TargetVersion } from '../api';
import { MODE_DESC } from '../config';
import type { Copy } from '../i18n';
import { Icon } from '../icons';
import { FileScopeSelector } from './FileScopeSelector';
import { KeyField } from './KeyField';
import { ModeSelector } from './ModeSelector';
import { OutputSelector } from './OutputSelector';
import { SourceArea } from './SourceArea';
import { TargetSelector } from './TargetSelector';

interface ControlPanelProps {
  t: Copy;
  mode: Mode;
  onModeChange: (mode: Mode) => void;
  outputMode: OutputMode;
  onOutputModeChange: (mode: OutputMode) => void;
  keyValue: string;
  onKeyChange: (value: string) => void;
  targetVersion: TargetVersion;
  onTargetVersionChange: (version: TargetVersion) => void;
  fileScope: FileScope;
  onFileScopeChange: (scope: FileScope) => void;
  detecting: boolean;
  onDetect: () => void;
  dragging: boolean;
  onPickFolder: () => void;
  onPickFiles: () => void;
}

export function ControlPanel(props: ControlPanelProps) {
  return (
    <section class="control-panel" aria-label={props.t.modeSection}>
      <ModeSelector t={props.t} mode={props.mode} onChange={(mode) => props.onModeChange(mode)} />

      <p class="mode-description">
        <Icon name="info" size={14} />
        <span>{props.t[MODE_DESC[props.mode]]}</span>
      </p>

      <KeyField
        t={props.t}
        value={props.keyValue}
        onChange={(value) => props.onKeyChange(value)}
        detecting={props.detecting}
        onDetect={() => props.onDetect()}
        optional={props.mode === 'decrypt'}
      />

      <OutputSelector
        t={props.t}
        outputMode={props.outputMode}
        onChange={(mode) => props.onOutputModeChange(mode)}
      />
      <FileScopeSelector
        t={props.t}
        value={props.fileScope}
        onChange={(scope) => props.onFileScopeChange(scope)}
      />

      <Show when={props.mode === 'encrypt'}>
        <TargetSelector
          t={props.t}
          targetVersion={props.targetVersion}
          onChange={(version) => props.onTargetVersionChange(version)}
        />
      </Show>

      <SourceArea
        t={props.t}
        dragging={props.dragging}
        onPickFolder={() => props.onPickFolder()}
        onPickFiles={() => props.onPickFiles()}
      />
    </section>
  );
}
