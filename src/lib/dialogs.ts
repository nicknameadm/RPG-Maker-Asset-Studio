import { open } from '@tauri-apps/plugin-dialog';

export async function pickSourcePaths(directory: boolean): Promise<string[]> {
  const picked = await open({ multiple: true, directory });
  if (Array.isArray(picked)) return picked;
  return typeof picked === 'string' ? [picked] : [];
}

export async function pickDetectionFile(): Promise<string | null> {
  const picked = await open({
    title: '选择 System.json',
    multiple: false,
    directory: false,
    filters: [{ name: 'System.json', extensions: ['json'] }],
  });
  return typeof picked === 'string' ? picked : null;
}

export async function pickOutputPath(): Promise<string | null> {
  const picked = await open({
      title: '选择输出位置',
      directory: true,
      multiple: false,
    });
  return typeof picked === 'string' ? picked : null;
}
