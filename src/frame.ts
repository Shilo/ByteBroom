import { el, setFacts, setText } from './dom';

/** Every step uses the same window: a title, the page, and a bar at the bottom. */
interface Screen {
  title: string;
  hint?: string;
  facts?: string[];
  /** The one button beside the title. */
  action?: HTMLElement;
  page: HTMLElement;
  bar?: HTMLElement;
}

const title = el('h1', { tabindex: '-1' });
const hint = el('p', { class: 'hint' });
const facts = el('p', { class: 'facts' });
const action = el('div', { class: 'action' });
const main = el('main', { class: 'inner' });
const bar = el('div', { class: 'bar' });
const announcer = el('p', { class: 'visually-hidden', role: 'status' });

document.querySelector('#app')!.append(
  el('header', { class: 'inner' }, title, action, hint, facts),
  main,
  bar,
  announcer,
);

// The second press of a double click lands where the next bar has no button, and would take the focus out of the one
// that has it now, "Go back" for example.
bar.addEventListener('mousedown', (event) => event.detail > 1 && event.preventDefault());

/** Putting the same element in again would take the focus out of it. */
function put(parent: HTMLElement, child?: HTMLElement) {
  if (child && parent.firstElementChild === child) return;
  parent.replaceChildren(...(child ? [child] : []));
}

export function show(screen: Screen) {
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

/** One after another, with a pause between them. */
export const sentences = (...texts: (string | null)[]) =>
  texts
    .filter((text) => !!text)
    .map((text) => (/[.?!\u3002\uff01\uff1f]$/.test(text!) ? text : `${text}.`))
    .join(' ');

/** `more` is for what a person sees further down. */
export const announceHeader = (...more: string[]) =>
  announce(sentences(...[title, hint, ...facts.children].map(({ textContent }) => textContent), ...more));

export const focusTitle = () => title.focus({ preventScroll: true });
