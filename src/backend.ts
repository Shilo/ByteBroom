import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import type { App, CleanEvent, Review, ScanEvent } from './model';
import type { Shown, Stopped } from './programs-model';

// `import.meta.env.DEV` is false in a build, which drops the sample data from it.
const sample = import.meta.env.DEV && !isTauri() ? { ...(await import('./sample')), ...(await import('./programs-sample')) } : null;

export async function scan(onEvent: (event: ScanEvent) => void): Promise<void> {
  if (sample) return sample.scan(onEvent);
  await invoke('scan', { events: new Channel(onEvent) });
}

export async function clean(ids: number[], onEvent: (event: CleanEvent) => void): Promise<void> {
  if (sample) return sample.clean(ids, onEvent);
  await invoke('clean', { ids, events: new Channel(onEvent) });
}

export async function stopCleaning(): Promise<void> {
  if (sample) return sample.stopCleaning();
  await invoke('stop_cleaning');
}

/** The AI apps on this PC that can give a second opinion. */
export async function findAdvisers(): Promise<App[]> {
  return sample ? sample.findAdvisers() : invoke('find_advisers');
}

/** Only a `full` review sends what is in files. `language` is the one to answer in. */
export async function askAdviser(app: App, ids: number[], full: boolean, language: string): Promise<Review> {
  return sample ? sample.askAdviser(app, ids, full) : invoke('ask_adviser', { app, ids, full, language });
}

export async function stopAsking(): Promise<void> {
  if (!sample) await invoke('stop_asking');
}

export async function openFolder(path: string): Promise<void> {
  if (sample) return sample.openFolder(path);
  await invoke('open_folder', { path });
}

export async function lookAtPrograms(): Promise<Shown> {
  return sample ? sample.lookAtPrograms() : invoke('look_at_programs');
}

/** `ids` are those of the last look. */
export async function stopPrograms(ids: number[]): Promise<Stopped[]> {
  return sample ? sample.stopPrograms(ids) : invoke('stop_programs', { ids });
}
