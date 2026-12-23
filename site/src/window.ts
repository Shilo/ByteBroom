import files from 'virtual:window-previews';
import { button, el } from '../../src/dom';
import { getLocale, onLanguage, t } from './i18n';
import { onTheme, theme } from './theme';
import './window.css';

export function createWindow(): HTMLElement {
  const section = el('section', { class: 'window-demo', 'aria-labelledby': 'window-demo-title' });
  const header = el('div', { class: 'window-demo-header' });
  const title = el('h2', { id: 'window-demo-title' });
  const note = el('p', { id: 'window-demo-note' });
  const toggle = button({ class: 'window-demo-toggle', 'aria-controls': 'window-demo-preview' }, showOrClose);
  const image = el('img', { width: '1100', height: '760', loading: 'lazy', decoding: 'async' });
  const preview = el('div', { id: 'window-demo-preview', class: 'window-demo-preview' }, image);
  let frame: HTMLIFrameElement | null = null;

  function updateLabels() {
    title.textContent = t('window.title');
    note.textContent = t('window.note');
    toggle.textContent = t(frame ? 'window.close' : 'window.open');
    toggle.setAttribute('aria-expanded', String(Boolean(frame)));
    image.alt = t('window.picture');
    if (frame) frame.title = t('window.frame');
  }

  function showPicture() {
    const localized = `${getLocale()}-${theme()}.webp`;
    const chosen = files.includes(localized) ? localized : `en-${theme()}.webp`;
    const source = new URL(`app/${chosen}`, document.baseURI).href;
    if (image.src !== source) image.src = source;
  }

  function sync(locale?: string) {
    if (!frame) {
      showPicture();
      return;
    }
    frame.contentWindow?.postMessage({
      type: 'bytebroom-site:appearance',
      theme: theme(),
      locale,
    }, location.origin);
  }

  function showOrClose() {
    if (frame) {
      frame = null;
      showPicture();
      preview.replaceChildren(image);
      updateLabels();
      return;
    }

    const url = new URL('window.html', document.baseURI);
    url.searchParams.set('lang', getLocale());
    url.searchParams.set('theme', theme());
    frame = el('iframe', {
      src: url.href,
      'aria-describedby': note.id,
      sandbox: 'allow-scripts allow-same-origin',
    });
    frame.addEventListener('load', () => sync());
    preview.replaceChildren(frame);
    updateLabels();
  }

  onTheme(() => sync());
  onLanguage(() => {
    updateLabels();
    sync(getLocale());
  });
  updateLabels();
  showPicture();
  header.append(title, note, toggle);
  section.append(header, preview);
  return section;
}
