import { button, el } from '../../src/dom';
import { icon, type IconName } from './icons';

export interface Choice {
  value: string;
  name: string;
  /** The language of the name. */
  lang?: string;
  /** Stands at the end of the row, like a size in the app. */
  note?: string;
  icon?: IconName;
}

interface Words {
  /** What is chosen here, such as "Language". */
  label: string;
  choices: Choice[];
  value: string;
  /** What the button shows. `short` is for narrow pages. */
  icon: IconName;
  text?: string;
  short?: string;
  /** A line under the list. */
  hint?: string;
}

/** A button that opens a list with one choice, like the lists of the app. `words` is asked again at every `update`. */
export function createMenu(words: () => Words, choose: (value: string) => void) {
  const id = `menu-${Math.random().toString(36).slice(2)}`;
  const opener = button({ class: 'opener', 'aria-haspopup': 'listbox', 'aria-expanded': 'false', 'aria-controls': id }, () => (panel.hidden ? open() : close(true)));
  const list = el('ul', { role: 'listbox', id, tabindex: '-1' });
  const hint = el('p', { class: 'hint' });
  const panel = el('div', { class: 'panel' }, list, hint);
  panel.hidden = true;
  const element = el('div', { class: 'menu' }, opener, panel);
  const rows = () => [...list.children] as HTMLElement[];
  let typed = '', typedAt = 0;

  function open(last = false) {
    panel.hidden = false;
    opener.setAttribute('aria-expanded', 'true');
    const chosen = rows().find((row) => row.getAttribute('aria-selected') === 'true');
    const row = last ? rows().at(-1) : chosen;
    (row ?? rows()[0]).focus({ preventScroll: true });
    row?.scrollIntoView({ block: 'nearest' });
  }

  function close(back: boolean) {
    if (panel.hidden) return;
    panel.hidden = true;
    opener.setAttribute('aria-expanded', 'false');
    if (back) opener.focus({ preventScroll: true });
  }

  function pick(row: HTMLElement) {
    close(true);
    choose(row.dataset.value!);
  }

  function update() {
    const { label, choices, value, icon: sign, text, short, hint: under } = words();
    const shown = choices.find((choice) => choice.value === value)!;
    opener.setAttribute('aria-label', `${label}: ${text ?? shown.name}`);
    opener.title = label;
    opener.replaceChildren(
      icon(sign),
      ...(text ? [el('span', { class: 'long' }, text)] : []),
      ...(short ? [el('span', { class: 'short' }, short)] : []),
      ...(text ? [icon('arrow')] : []),
    );
    list.setAttribute('aria-label', label);
    list.replaceChildren(
      ...choices.map((choice) => {
        const row = el(
          'li',
          { role: 'option', tabindex: '-1', 'data-value': choice.value, 'aria-selected': String(choice.value === value) },
          icon('check'),
          ...(choice.icon ? [icon(choice.icon)] : []),
          el('span', { class: 'name', ...(choice.lang ? { lang: choice.lang } : {}) }, choice.name),
          ...(choice.note ? [el('span', { class: 'size', 'aria-hidden': 'true' }, choice.note)] : []),
        );
        row.addEventListener('click', () => pick(row));
        return row;
      }),
    );
    hint.textContent = under ?? '';
    hint.hidden = !under;
  }

  opener.addEventListener('keydown', (event) => {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    open(event.key === 'ArrowUp');
  });

  panel.addEventListener('keydown', (event) => {
    const all = rows();
    const now = all.indexOf(document.activeElement as HTMLElement);
    const go = (index: number) => {
      event.preventDefault();
      all[(index + all.length) % all.length].focus();
    };
    if (event.key === 'ArrowDown') go(now + 1);
    else if (event.key === 'ArrowUp') go(now - 1);
    else if (event.key === 'Home') go(0);
    else if (event.key === 'End') go(all.length - 1);
    else if (event.key === 'Escape' || event.key === 'Tab') {
      if (event.key === 'Escape') event.preventDefault();
      close(true);
    } else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      if (now >= 0) pick(all[now]);
    } else if (event.key.length === 1 && !event.ctrlKey && !event.altKey && !event.metaKey) {
      typed = event.timeStamp - typedAt < 700 ? typed + event.key : event.key;
      typedAt = event.timeStamp;
      const found = all.findIndex((row) => row.querySelector('.name')!.textContent!.toLocaleLowerCase().startsWith(typed.toLocaleLowerCase()));
      if (found >= 0) go(found);
    }
  });

  document.addEventListener('pointerdown', (event) => !element.contains(event.target as Node) && close(false));
  element.addEventListener('focusout', (event) => event.relatedTarget && !element.contains(event.relatedTarget as Node) && close(false));

  update();
  return { element, update };
}
