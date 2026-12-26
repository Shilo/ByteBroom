import type { ScanEvent } from '../../../src/model';
import { scan as scanSample } from '../../../src/sample';

let firstScan = true;

export async function scan(report: (event: ScanEvent) => void) {
  const initial = firstScan;
  firstScan = false;
  await scanSample(report);
  if (initial) {
    // The app redraws synchronously on the done event. Click its own group control
    // so the selection, byte totals, and Review all use the app's normal logic.
    const packages = document.querySelector<HTMLInputElement>('input[aria-labelledby^="group-packages "]');
    if (packages && !packages.checked && packages.checkVisibility()) packages.click();
  }
}

export {
  clean, stopCleaning, freeSpace, findAdvisers, setKey, askAdviser,
  openFolder, openBin, openTerms, findUpdate, openDownload, inspectScratch,
} from '../../../src/sample';
export { lookAtPrograms, stopPrograms } from '../../../src/programs-sample';

type PreviewWindow = Pick<import('@tauri-apps/api/window').Window, 'toggleMaximize' | 'isMaximized' | 'minimize' | 'close'>;
export const ownWindow = null as PreviewWindow | null;
export async function stopAsking() {}
