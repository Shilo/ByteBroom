export {
  scan, clean, stopCleaning, findAdvisers, setKey, askAdviser,
  openFolder, openTerms, findUpdate, openDownload,
} from '../../../src/sample';
export { lookAtPrograms, stopPrograms } from '../../../src/programs-sample';

type PreviewWindow = Pick<import('@tauri-apps/api/window').Window, 'toggleMaximize' | 'isMaximized' | 'minimize' | 'close'>;
export const ownWindow = null as PreviewWindow | null;
export async function stopAsking() {}
