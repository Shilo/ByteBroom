import { button, el, setText } from '../../src/dom';
import { onLanguage, t } from './i18n';

/** The address without a place on the page, so that the link opens at the start. */
const link = () => location.href.split('#')[0];

/** Phones cannot run ByteBroom. These buttons bring the page to a PC. */
export function createShare(): HTMLElement {
  const said = el('span', { class: 'said', role: 'status' });
  let timer: ReturnType<typeof setTimeout> | undefined;
  /** The button itself says how it went, for a while. */
  const say = (key: 'start.copied' | 'start.notCopied') => {
    copy.style.minWidth = `${copy.offsetWidth}px`;
    setText(copy, t(key));
    setText(said, t(key));
    clearTimeout(timer);
    timer = setTimeout(() => {
      setText(said, '');
      copy.style.minWidth = '';
      write();
    }, 3000);
  };
  const copy = button({ class: 'button go' }, async () => {
    try {
      await navigator.clipboard.writeText(link());
      say('start.copied');
    } catch {
      say('start.notCopied');
    }
  });
  const share = button({ class: 'button go' }, async () => {
    try {
      await navigator.share({ title: 'ByteBroom', url: link() });
    } catch (error) {
      // Closing the sheet of the phone is no failure.
      if ((error as Error).name === 'AbortError') return;
      [share.hidden, copy.hidden] = [true, false];
      copy.click();
    }
  });
  // The phone's own sheet can copy too, so there is only one button.
  share.hidden = !('share' in navigator);
  copy.hidden = !share.hidden;
  const write = () => {
    setText(share, t('start.share'));
    setText(copy, t('start.copyLink'));
  };
  onLanguage(write);
  write();
  return el('div', { class: 'share' }, share, copy, said);
}
