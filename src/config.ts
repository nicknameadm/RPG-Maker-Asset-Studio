import type { FileScope, Mode, OutputMode, TargetVersion } from './api';
import type { IconName } from './icons';

export const MODES: ReadonlyArray<{ id: Mode; icon: IconName }> = [
  { id: 'decrypt', icon: 'lockOpen' },
  { id: 'encrypt', icon: 'lock' },
];

export const MODE_ICON: Record<Mode, IconName> = {
  decrypt: 'lockOpen',
  encrypt: 'lock',
};

export const MODE_DESC: Record<Mode, 'decryptDesc' | 'encryptDesc'> = {
  decrypt: 'decryptDesc',
  encrypt: 'encryptDesc',
};

export const OUTPUTS: ReadonlyArray<{ id: OutputMode; icon: IconName; label: 'folder' | 'zip' }> = [
  { id: 'folder', icon: 'folder', label: 'folder' },
  { id: 'zip', icon: 'archive', label: 'zip' },
];

export const TARGETS: ReadonlyArray<{ id: TargetVersion; code: string }> = [
  { id: 'mv', code: 'MV' },
  { id: 'mz', code: 'MZ' },
];

export interface SourceSettings {
  mode: Mode;
  outputMode: OutputMode;
  key: string;
  targetVersion: TargetVersion;
  fileScope: FileScope;
}
