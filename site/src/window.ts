import { getLocale, onLanguage, t } from './i18n';
import './window.css';

const systemTheme = matchMedia('(prefers-color-scheme: dark)');

function currentTheme() {
  const scheme = getComputedStyle(document.documentElement).colorScheme;
  if (scheme === 'light' || scheme === 'dark') return scheme;
  return systemTheme.matches ? 'dark' : 'light';
}

export function createWindow(): HTMLElement {
  const section = document.createElement('section');
  section.className = 'window-demo';
  section.setAttribute('aria-labelledby', 'window-demo-title');
  const header = document.createElement('div');
  header.className = 'window-demo-header';
  const title = document.createElement('h2');
  title.id = 'window-demo-title';
  const note = document.createElement('p');
  note.id = 'window-demo-note';
  const toggle = document.createElement('button');
  toggle.type = 'button';
  toggle.setAttribute('aria-controls', 'window-demo-preview');
  const preview = document.createElement('div');
  preview.id = 'window-demo-preview';
  preview.hidden = true;
  let frame: HTMLIFrameElement | null = null;

  function updateLabels() {
    title.textContent = t('window.title');
    note.textContent = t('window.note');
    toggle.textContent = t(frame ? 'window.close' : 'window.open');
    toggle.setAttribute('aria-expanded', String(Boolean(frame)));
    if (frame) frame.title = t('window.frame');
  }

  function sync(locale?: string) {
    frame?.contentWindow?.postMessage({
      type: 'bytebroom-site:appearance',
      theme: currentTheme(),
      locale,
    }, location.origin);
  }

  const themeObserver = new MutationObserver(() => sync());
  const followSystem = () => sync();
  toggle.addEventListener('click', () => {
    if (frame) {
      frame.remove();
      frame = null;
      preview.hidden = true;
      themeObserver.disconnect();
      systemTheme.removeEventListener('change', followSystem);
      updateLabels();
      return;
    }

    const url = new URL('window.html', document.baseURI);
    url.searchParams.set('lang', getLocale());
    url.searchParams.set('theme', currentTheme());
    frame = document.createElement('iframe');
    frame.src = url.href;
    frame.setAttribute('aria-describedby', note.id);
    frame.setAttribute('sandbox', 'allow-scripts allow-same-origin');
    frame.addEventListener('load', () => sync());
    themeObserver.observe(document.documentElement, { attributes: true });
    systemTheme.addEventListener('change', followSystem);
    preview.hidden = false;
    preview.append(frame);
    updateLabels();
  });

  onLanguage(() => {
    updateLabels();
    sync(getLocale());
  });
  updateLabels();
  header.append(title, note, toggle);
  section.append(header, preview);
  return section;
}
