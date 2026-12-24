import { useState } from 'react';
import type { FileScope, Mode, OutputMode, TargetVersion } from '../api';

export function useSettings() {
  const [mode, setMode] = useState<Mode>('decrypt');
  const [outputMode, setOutputMode] = useState<OutputMode>('folder');
  const [key, setKey] = useState('');
  const [targetVersion, setTargetVersion] = useState<TargetVersion>('mv');
  const [fileScope, setFileScope] = useState<FileScope>('encrypted');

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
