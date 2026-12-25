import files from 'virtual:window-previews';
import { button, el } from '../../src/dom';
import { getLocale, onLanguage, t } from './i18n';
import { onTheme, theme } from './theme';
import './window.css';

function blocks(): SVGSVGElement {
  const ns = 'http://www.w3.org/2000/svg';
  const art = document.createElementNS(ns, 'svg');
  art.setAttribute('viewBox', '0 0 72 44');
  art.setAttribute('class', 'thing window-demo-art');
  art.setAttribute('aria-hidden', 'true');
  for (const [x, y, color, angle] of [[2, 29, 'v', -29], [11, 16, 'l', 22], [18, 32, 'v3', 0], [33, 31, 'v2', 10], [53, 32, 'v', 0]] as const) {
    const block = document.createElementNS(ns, 'rect');
    block.setAttribute('x', String(x));
    block.setAttribute('y', String(y));
    block.setAttribute('width', '12');
    block.setAttribute('height', '12');
    block.setAttribute('rx', '2.4');
    block.setAttribute('class', color);
    block.setAttribute('transform', `rotate(${angle} ${x + 6} ${y + 6})`);
    art.append(block);
  }
  return art;
}

export function createWindow(): HTMLElement {
  const title = el('h2', { id: 'window-demo-title' });
  const note = el('p', { id: 'window-demo-note' });
  const toggle = button({ class: 'button go window-demo-toggle', 'aria-controls': 'window-demo-preview' }, showOrClose);
  const toolbar = el('div', { class: 'window-demo-toolbar' }, note, toggle);
  const image = el('img', { width: '1100', height: '760', loading: 'lazy', decoding: 'async' });
  const preview = el('div', { id: 'window-demo-preview', class: 'window-demo-preview' }, image);
  const layout = el('div', { class: 'window-demo-layout' }, toolbar, preview, blocks());
  const section = el('section', { class: 'window-demo', 'aria-labelledby': title.id }, title, layout);
  let frame: HTMLIFrameElement | null = null;

  function updateLabels() {
    title.textContent = t('window.title');
    note.textContent = t('window.note');
    toggle.textContent = t(frame ? 'window.close' : 'window.open');
    toggle.classList.toggle('go', !frame);
    toggle.setAttribute('aria-expanded', String(Boolean(frame)));
    section.toggleAttribute('data-open', Boolean(frame));
    image.alt = t('window.picture');
    if (frame) frame.title = t('window.frame');
  }

  function showPicture() {
    const localized = `${getLocale()}-${theme()}.avif`;
    const chosen = files.includes(localized) ? localized : `en-${theme()}.avif`;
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
  return section;
}
