import { button, el, setText, type Child } from './dom';
import { icon } from './icons';
import { isOpen, setOpen } from './opened';
import { MAIN, wholeRow } from './press';

interface Parts {
  /** Remembers whether it is open, also when the list is drawn again. */
  key?: string;
  /** Whether it is open as long as nobody touched it. */
  open?: boolean;
  heading: 'h3' | 'h4';
  name: Child[];
  /** Beside the name. */
  notes: Child[];
  size: string;
  /** Gets the ids of what it stands for. */
  tick?: (labelledBy: string) => HTMLElement;
  build: () => Child[];
}

let ids = 0;

/**
 * A row that opens. The whole row is the button, and its content is built only when it opens, because a busy PC has
 * thousands of items.
 */
export function openRow({ key, open = false, heading, name, notes, size, tick, build }: Parts): HTMLLIElement {
  const id = `row-${ids++}`;
  const body = el('div', { class: 'body', id: `${id}-body` });
  const said = `${id}-name ${id}-size`;
  // It fills the row behind the text. The text stays outside, because no browser lets a drag select text in a button.
  const toggle = button(
    { class: 'toggle', [MAIN]: '', 'aria-controls': body.id, 'aria-labelledby': said, 'aria-describedby': `${id}-notes` },
    () => {
      const top = row.getBoundingClientRect().top;
      const on = toggle.getAttribute('aria-expanded') !== 'true';
      if (key) setOpen(key, on);
      draw(on);
      // A row that stuck to the top while its content scrolled by would now be somewhere above the list.
      if (!on) row.closest('.list')?.scrollBy(0, Math.min(0, row.getBoundingClientRect().top - top));
    },
  );
  const total = el('span', { class: 'size', id: `${id}-size`, 'aria-hidden': 'true' });
  setText(total, size);
  const row = el(
    'div',
    { class: 'row' },
    icon('arrow'),
    tick?.(said) ?? null,
    el(
      'div',
      { class: 'text' },
      // Hidden only because the button says it already.
      el(heading, {}, toggle, el('span', { class: 'name', id: `${id}-name`, 'aria-hidden': 'true' }, ...name)),
      el('div', { class: 'notes', id: `${id}-notes` }, ...notes),
    ),
    total,
  );
  wholeRow(row, toggle);
  const element = el('li', { class: 'openable' }, row, body);

  function draw(on: boolean) {
    body.replaceChildren(...(on ? build() : []).filter((child) => child !== null));
    body.hidden = !on;
    element.classList.toggle('open', on);
    toggle.setAttribute('aria-expanded', String(on));
  }
  draw(key ? isOpen(key, open) : open);
  return element;
}
