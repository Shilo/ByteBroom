import { findUpdate, openDownload } from './backend';
import { button, el, setText } from './dom';
import { t } from './i18n';
import { icon } from './icons';

/** Tells about a newer version. It takes no room until there is one, also when nobody could be asked. */
export function updateLine() {
  const text = el('p', { id: 'update' });
  const download = button({ class: 'link' }, openDownload, t('update.open'), icon('out'));
  // A region with a name, so that a screen reader can list it and go there.
  const element = el('section', { class: 'update', 'aria-labelledby': 'update' }, text, download);
  element.hidden = true;

  async function look() {
    try {
      const version = await findUpdate();
      if (version === null) return;
      setText(text, t('update.available', { version }));
      element.hidden = false;
    } catch (error) {
      console.error(error);
    }
  }

  return { element, text, look };
}
