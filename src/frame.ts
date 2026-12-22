import { el, setFacts, setText } from './dom';

/** Every step uses the same window: the broom, the page, and sometimes a bar at the bottom. */
interface Screen {
  title: string;
  hint?: string;
  facts?: string[];
  /** The one button in the header. */
  action?: HTMLElement;
  page: HTMLElement;
  bar?: HTMLElement;
  /** The broom sweeps. */
  busy?: 'scanning' | 'cleaning';
}

const title = el('h1', { tabindex: '-1' });
const hint = el('p', { class: 'hint' });
const facts = el('p', { class: 'facts' });
const action = el('div', { class: 'action' });
const main = el('main', { class: 'inner' });
const bar = el('div', { class: 'bar' });
const announcer = el('p', { class: 'visually-hidden', role: 'status' });

document.querySelector('#app')!.append(
  el('header', {}, el('div', { class: 'inner' }, title, hint, facts, action), el('div', { class: 'bristles' })),
  main,
  bar,
  announcer,
);

/** Putting the same element in again would take the focus out of it. */
function put(parent: HTMLElement, child?: HTMLElement) {
  if (child && parent.firstElementChild === child) return;
  parent.replaceChildren(...(child ? [child] : []));
}

export function show(screen: Screen) {
  document.body.className = screen.busy ?? '';
  setText(title, screen.title);
  setText(hint, screen.hint ?? '');
  hint.hidden = !screen.hint;
  setFacts(facts, screen.facts ?? []);
  put(action, screen.action);
  put(main, screen.page);
  put(bar, screen.bar);
  bar.hidden = !screen.bar;
}

export const announce = (text: string) => setText(announcer, text);
export const announceHeader = () =>
  announce(
    [title, hint, ...facts.children]
      .map(({ textContent }) => textContent)
      .filter(Boolean)
      .map((text) => (/[.?!]$/.test(text) ? text : `${text}.`))
      .join(' '),
  );

export const focusTitle = () => title.focus({ preventScroll: true });
