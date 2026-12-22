import logo from '../scripts/brand/icon-16.svg';
import { ownWindow } from './backend';
import { button, el, setText, type Child } from './dom';
import { t } from './i18n';
import { icon } from './icons';

/** What stands beside the sidebar. */
interface Page {
  /** Its name. An element with the same `data-page` in the frame, the way to it, is marked. */
  name: string;
  title: string;
  /** Under the title. It never scrolls away. */
  head?: Child[];
  /** The part that scrolls. */
  list: HTMLElement;
  /** Without it, there is no way back. */
  back?: () => void;
}

const app = document.querySelector<HTMLElement>('#app')!;
const title = el('h2', { tabindex: '-1' });
const head = el('div', { class: 'under' });
const announcer = el('p', { class: 'visually-hidden', role: 'status' });
let goBack: (() => void) | undefined;
const back = button({ class: 'back' }, () => goBack?.(), icon('back'), el('span', {}, t('back')));
const pane = el('main', {}, el('header', { class: 'head' }, back, title, head));

/** What does nothing to the open page. While a cleanup runs, none of it can be used. */
export const tools = el('div', { class: 'tools' });
export const side = el('section', { class: 'side' });
export const foot = el('footer');

/** "deep": also a press on the words in it moves the window. */
const DRAG = { 'data-tauri-drag-region': 'deep' };

app.append(
  el('div', { class: 'brand', ...DRAG }, el('img', { src: logo, alt: '', width: '16', height: '16' }), el('span', {}, 'ByteBroom')),
  el('header', { class: 'bar', ...DRAG }, tools, caption()),
  side,
  pane,
  foot,
  announcer,
);

/** As in every Windows app, Tab does not go there. Alt+F4 and the Windows key do the same. */
function caption() {
  const own = (name: 'minimize' | 'maximize' | 'close', act: () => Promise<void> | undefined) => {
    const words = t(`window.${name}`);
    return button({ class: name, tabindex: '-1', title: words, 'aria-label': words }, () => void act(), icon(name === 'close' ? 'clear' : name));
  };
  const maximize = own('maximize', () => ownWindow?.toggleMaximize());
  addEventListener('resize', async () => {
    const isBig = (await ownWindow?.isMaximized()) ?? false;
    const words = t(isBig ? 'window.restore' : 'window.maximize');
    maximize.replaceChildren(icon(isBig ? 'restore' : 'maximize'));
    maximize.title = words;
    maximize.setAttribute('aria-label', words);
  });
  return el('div', { class: 'caption' }, own('minimize', () => ownWindow?.minimize()), maximize, own('close', () => ownWindow?.close()));
}

/** The name of the open page. */
export let page = '';
let shown = new AbortController();

/** Opens a page in the place of the one before. The signal ends when another one takes its place. */
export function show(next: Page): AbortSignal {
  shown.abort();
  shown = new AbortController();
  // The same page drawn again stays where it was.
  const top = next.name === page ? pane.querySelector('.list')?.scrollTop : 0;
  page = next.name;
  app.dataset.page = page;
  setText(title, next.title);
  head.replaceChildren(...(next.head ?? []).filter((child) => child !== null));
  goBack = next.back;
  back.hidden = !goBack;
  next.list.classList.add('list');
  pane.replaceChildren(pane.firstElementChild!, next.list);
  next.list.scrollTop = top ?? 0;
  for (const way of app.querySelectorAll('[data-page]')) {
    if (way.getAttribute('data-page') === page) way.setAttribute('aria-current', 'page');
    else way.removeAttribute('aria-current');
  }
  for (const part of [tools, side, foot]) part.inert = page === 'cleaning';
  return shown.signal;
}

document.addEventListener('keydown', (event) => {
  // Not every page has a button for it in a wide window.
  if (event.key === 'Escape' && !event.defaultPrevented && back.checkVisibility()) goBack?.();
});

/** A narrow window shows either the sidebar or the page. */
export const showPage = (on: boolean) => app.classList.toggle('paged', on);
export const isPaged = () => app.classList.contains('paged');
export const isNarrow = () => !side.checkVisibility() || !pane.checkVisibility();

let soon: ReturnType<typeof setTimeout> | undefined;

/** Takes the place of what waits to be said. */
export function announce(text: string) {
  clearTimeout(soon);
  setText(announcer, text);
}

/** Once, after the last key. */
export function announceSoon(text: string) {
  clearTimeout(soon);
  soon = setTimeout(() => setText(announcer, text), 500);
}

/** One after another, with a pause between them. */
export const sentences = (...texts: (string | null | undefined)[]) =>
  texts
    .filter((text) => !!text)
    .map((text) => (/[.?!\u3002\uff01\uff1f]$/.test(text!) ? text : `${text}.`))
    .join(' ');

/** `more` is for what a person sees under it. */
export const announceTitle = (...more: (string | null | undefined)[]) => announce(sentences(title.textContent, ...more));

export const focusTitle = () => title.focus({ preventScroll: true });
