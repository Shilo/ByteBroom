import { visible } from './format';

export type Child = Node | string | null;

/**
 * Creates an element. Children are always text or nodes, never HTML, because names come from the disk. For the same
 * reason all text enters the window here or in `setText`, which show hidden characters.
 */
export function el<Tag extends keyof HTMLElementTagNameMap>(
  tag: Tag,
  attributes: Record<string, string> = {},
  ...children: Child[]
): HTMLElementTagNameMap[Tag] {
  const element = document.createElement(tag);
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, visible(value));
  element.append(...children.filter((child) => child !== null).map((child) => (typeof child === 'string' ? visible(child) : child)));
  return element;
}

export function button(attributes: Record<string, string>, onClick: () => void, ...children: Child[]) {
  const element = el('button', { type: 'button', ...attributes }, ...children);
  element.addEventListener('click', () => {
    if (element.getAttribute('aria-disabled') !== 'true') onClick();
  });
  return element;
}

/** A button that leads to another screen. A double click or a held key must not press what comes next. */
export function action(attributes: Record<string, string>, onClick: () => void, ...children: Child[]) {
  const element = button(attributes, onClick, ...children);
  element.addEventListener('click', (event) => event.detail > 1 && event.stopImmediatePropagation(), { capture: true });
  element.addEventListener('keydown', (event) => event.repeat && event.preventDefault());
  return element;
}

/** A name with the parts that a search found. */
export function marked(text: string, marks: [start: number, end: number][] = []): Child[] {
  let done = 0;
  const parts = marks.flatMap(([start, end]) => {
    const before = text.slice(done, start);
    done = end;
    return [before, el('mark', {}, text.slice(start, end))];
  });
  return [...parts, text.slice(done)];
}

/** Runs again each minute, and at once when a person comes back to the window. Time passes also when nobody clicks. */
export function keepCurrent(job: () => void, signal?: AbortSignal) {
  addEventListener('focus', job, { signal });
  const timer = setInterval(job, 60_000);
  signal?.addEventListener('abort', () => clearInterval(timer));
}

/** Leaves the page alone when nothing changed, so a scan does not disturb a text selection or a screen reader. */
export function setText(element: Element, text: string) {
  const shown = visible(text);
  if (element.textContent !== shown) element.textContent = shown;
}

/** Short facts on one line. Each wraps as a whole. */
export const factsOf = (facts: string[]) => el('p', { class: 'facts' }, ...facts.map((fact) => el('span', {}, fact)));
