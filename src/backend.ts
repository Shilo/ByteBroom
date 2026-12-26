import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { Adviser, CleanEvent, Drive, Review, ScanEvent, ScratchReport } from './model';
import type { Shown, Stopped } from './programs-model';

// `import.meta.env.DEV` is false in a build, which drops the sample data from it.
const sample = import.meta.env.DEV && !isTauri() ? { ...(await import('./sample')), ...(await import('./programs-sample')) } : null;

/** `null` in a normal browser. Closing it this way still waits for a cleanup to end. */
export const ownWindow = isTauri() ? getCurrentWindow() : null;

export async function scan(onEvent: (event: ScanEvent) => void): Promise<void> {
  if (sample) return sample.scan(onEvent);
  await invoke('scan', { events: new Channel(onEvent) });
}

export async function inspectScratch(path: string): Promise<ScratchReport> {
  return sample ? sample.inspectScratch(path) : invoke('inspect_scratch', { path });
}

export async function clean(ids: number[], onEvent: (event: CleanEvent) => void): Promise<void> {
  if (sample) return sample.clean(ids, onEvent);
  await invoke('clean', { ids, events: new Channel(onEvent) });
}

export async function stopCleaning(): Promise<void> {
  if (sample) return sample.stopCleaning();
  await invoke('stop_cleaning');
}

/** `null` while nobody can see the window. */
export async function freeSpace(): Promise<Drive[] | null> {
  return sample ? sample.freeSpace() : invoke('free_space');
}

/** Those that can give a second opinion now. */
export async function findAdvisers(): Promise<Adviser[]> {
  return sample ? sample.findAdvisers() : invoke('find_advisers');
}

/** Saves the API key of a service. `null` removes it. */
export async function setKey(adviser: Adviser, key: string | null): Promise<void> {
  if (sample) return sample.setKey(adviser, key);
  await invoke('set_key', { adviser, key });
}

/** Only a `full` review sends what is in files. `language` is the one to answer in. */
export async function askAdviser(adviser: Adviser, ids: number[], full: boolean, language: string): Promise<Review> {
  return sample ? sample.askAdviser(adviser, ids, full) : invoke('ask_adviser', { adviser, ids, full, language });
}

export async function stopAsking(): Promise<void> {
  if (!sample) await invoke('stop_asking');
}

export async function openFolder(path: string): Promise<void> {
  if (sample) return sample.openFolder(path);
  await invoke('open_folder', { path });
}

/** Shows the Recycle Bin of Windows, where things can be looked at and restored. */
export async function openBin(): Promise<void> {
  if (sample) return sample.openBin();
  await invoke('open_bin');
}

export async function openTerms(): Promise<void> {
  if (sample) return sample.openTerms();
  await invoke('open_terms');
}

/** The number of a newer version, if there is one. */
export async function findUpdate(): Promise<string | null> {
  return sample ? sample.findUpdate() : invoke('find_update');
}

export async function openDownload(): Promise<void> {
  if (sample) return sample.openDownload();
  await invoke('open_download');
}

export async function lookAtPrograms(): Promise<Shown> {
  return sample ? sample.lookAtPrograms() : invoke('look_at_programs');
}

/** `ids` are those of the last look. */
export async function stopPrograms(ids: number[]): Promise<Stopped[]> {
  return sample ? sample.stopPrograms(ids) : invoke('stop_programs', { ids });
}
