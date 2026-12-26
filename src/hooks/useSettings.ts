import { createSignal } from 'solid-js';
import type { FileScope, Mode, OutputMode, TargetVersion } from '../api';

export function useSettings() {
  const [mode, setMode] = createSignal<Mode>('decrypt');
  const [outputMode, setOutputMode] = createSignal<OutputMode>('folder');
  const [key, setKey] = createSignal('');
  const [targetVersion, setTargetVersion] = createSignal<TargetVersion>('mv');
  const [fileScope, setFileScope] = createSignal<FileScope>('encrypted');

  return {
    mode,
    setMode,
    outputMode,
    setOutputMode,
    key,
    setKey,
    targetVersion,
    setTargetVersion,
    fileScope,
    setFileScope,
  };
}
