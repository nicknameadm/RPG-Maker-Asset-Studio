import type { FileScope, Mode, OutputMode, TargetVersion } from '../api';
import { MODE_DESC } from '../config';
import type { Copy } from '../i18n';
import { Icon } from '../icons';
import { KeyField } from './KeyField';
import { FileScopeSelector } from './FileScopeSelector';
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

export function ControlPanel({
  t,
  mode,
  onModeChange,
  outputMode,
  onOutputModeChange,
  keyValue,
  onKeyChange,
  targetVersion,
  onTargetVersionChange,
  fileScope,
  onFileScopeChange,
  detecting,
  onDetect,
  dragging,
  onPickFolder,
  onPickFiles,
}: ControlPanelProps) {
  return (
    <section className="control-panel" aria-label={t.modeSection}>
      <ModeSelector t={t} mode={mode} onChange={onModeChange} />

      <p className="mode-description">
        <Icon name="info" size={14} />
        <span>{t[MODE_DESC[mode]]}</span>
      </p>

      <KeyField
        t={t}
        value={keyValue}
        onChange={onKeyChange}
        detecting={detecting}
        onDetect={onDetect}
        optional={mode === 'decrypt'}
      />

      <OutputSelector t={t} outputMode={outputMode} onChange={onOutputModeChange} />
      <FileScopeSelector t={t} value={fileScope} onChange={onFileScopeChange} />

      {mode === 'encrypt' && (
        <TargetSelector t={t} targetVersion={targetVersion} onChange={onTargetVersionChange} />
      )}

      <SourceArea
        t={t}
        dragging={dragging}
        onPickFolder={onPickFolder}
        onPickFiles={onPickFiles}
      />
    </section>
  );
}
