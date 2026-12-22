import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import type { ScanEvent } from './model';

// `import.meta.env.DEV` is false in a build, which drops the sample data from it.
const sample = import.meta.env.DEV && !isTauri() ? await import('./sample') : null;

export async function scan(onEvent: (event: ScanEvent) => void): Promise<void> {
  if (sample) return sample.scan(onEvent);
  await invoke('scan', { events: new Channel(onEvent) });
}

export async function openFolder(path: string): Promise<void> {
  if (sample) return sample.openFolder(path);
  await invoke('open_folder', { path });
}
