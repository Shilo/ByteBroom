import { button, el, marked, setFacts, setText, type Child } from './dom';
import { isBig, plural } from './format';
import { looksFirst, sameNames, type Group, type Project } from './groups';
import { t } from './i18n';
import { icon } from './icons';
import { itemRow } from './item-row';
import { longList } from './long-list';
import type { Item, Kind } from './model';
import { isOpen, setOpen } from './opened';
import { MAIN, wholeRow } from './press';
import { amount, emptyLine, groupLine, happensLine, projectLine, type View } from './text';
import { tickBox } from './ticks';

type Heading = 'h2' | 'h3' | 'h4';

let ids = 0;

/**
 * A row that opens. The whole row is the button, and its content is built only when it opens, because a busy PC has
 * thousands of items. `key` remembers whether it is open.
 */
function opener(heading: Heading, key: string, name: Child[], itemsOf: (() => Item[]) | null, build: () => Child[]) {
  const id = `row-${ids++}`;
  const size = el('span', { class: 'size', id: `${id}-size`, 'aria-hidden': 'true' });
  const facts = el('p', { class: 'facts', id: `${id}-facts` });
  const body = el('div', { class: 'body', id: `${id}-body`, hidden: '' });
  // It fills the row behind the text. The text stays outside, because no browser lets a drag select text in a button.
  const toggle = button(
    {
      class: 'toggle',
      [MAIN]: '',
      'aria-expanded': 'false',
      'aria-controls': body.id,
      'aria-labelledby': `${id}-name ${id}-size`,
      'aria-describedby': facts.id,
    },
    () => {
      const top = row.getBoundingClientRect().top;
      const open = toggle.getAttribute('aria-expanded') !== 'true';
      setOpen(key, open);
      draw(open);
      // A row that stuck to the top while its content scrolled by would now be somewhere above the window.
      if (!open) scrollBy(0, Math.min(0, row.getBoundingClientRect().top - top));
    },
  );
  const tick = itemsOf && tickBox({ 'aria-labelledby': `${id}-name ${id}-size` }, itemsOf).label;
  const row = el(
    'div',
    { class: 'row' },
    tick,
    el(
      'div',
      { class: 'text' },
      // Hidden only because the button says it already.
      el(heading, {}, toggle, el('span', { class: 'name', id: `${id}-name`, 'aria-hidden': 'true' }, ...name)),
      facts,
    ),
    size,
    icon('arrow'),
  );
  wholeRow(row, toggle);

  function draw(open: boolean) {
    body.replaceChildren(...(open ? build() : []).filter((child) => child !== null));
    body.hidden = !open;
    row.parentElement!.classList.toggle('open', open);
    toggle.setAttribute('aria-expanded', String(open));
  }
  return { row, toggle, size, facts, body, draw };
}

/** "3 have to stay" */
function keptRows(heading: Heading, key: string, items: Item[], draw: (item: Item) => HTMLElement, full?: string) {
  const kept = opener(heading, `${key}/kept`, [t('list.kept', plural(items.length))], null, () =>
    longList(items, draw, full && `${full}/kept`),
  );
  const element = el('div', { class: 'kept-part' }, kept.row, kept.body);
  kept.draw(isOpen(`${key}/kept`));
  return element;
}

/** The items of one project: what can go, what needs a look first, and what has to stay. */
function itemsOf(kind: Kind, key: string, { items }: Project, heading: 'h3' | 'h4', view: View): Child[] {
  const now = Date.now();
  const alike = kind === 'branches' ? new Set() : sameNames(items);
  const draw = (item: Item) => itemRow(item, now, alike.has(item), view.search);
  // A search draws the list again after each key, so it starts with short lists.
  const full = view.search ? undefined : key;
  // Nothing here can go, so nothing "has to stay" either.
  if (kind === 'chats') return longList(items, draw, full);
  const free = items.filter((item) => item.keep === null && !looksFirst(item));
  const look = items.filter(looksFirst);
  const kept = items.filter((item) => item.keep !== null);
  // The row above says already that everything has to stay.
  if (kept.length === items.length) return longList(items, draw, full);
  return [
    ...(free.length === 0 ? [] : longList(free, draw, full)),
    look.length === 0
      ? null
      : el(
          'div',
          { class: 'look-part' },
          el('div', { class: 'look-head' }, icon('warning'), el(heading, {}, t('list.lookHeading')), el('p', {}, t('list.lookHint'))),
          ...longList(look, draw, full && `${full}/look`),
        ),
    kept.length === 0 ? null : keptRows(heading, key, kept, draw, full),
  ];
}

function projectRow(kind: Kind, project: Project, view: View) {
  const key = `${kind}/${project.key}`;
  const row = opener('h3', key, marked(project.name, view.search?.marks(project.name)), () => project.items, () =>
    itemsOf(kind, key, project, 'h4', view),
  );
  setText(row.size, amount(kind, project));
  row.size.classList.toggle('big', isBig(project.bytes) && kind !== 'chats');
  setFacts(row.facts, projectLine(kind, project));
  const element = el('li', { class: 'project' }, row.row, row.body);
  row.draw(isOpen(key));
  return element;
}

export function groupRow(kind: Kind) {
  let group: Group | undefined;
  let view: View;
  /** The only project of the group, also before a search. A level that adds no choice is left out. */
  let only: Project | undefined;

  const row = opener('h2', kind, [t(`groups.${kind}.name`)], () => group?.items ?? [], () => {
    const about = [...(group ? happensLine(group) : []), ...(only ? [t('list.onlyProject', { project: only.name })] : [])];
    return [
      view.search || about.length === 0 ? null : el('p', { class: 'about' }, about.join(' ')),
      ...(only
        ? itemsOf(kind, `${kind}/${only.key}`, only, 'h3', view)
        : longList(group?.projects ?? [], (project) => projectRow(kind, project, view), kind)),
    ];
  });
  const element = el('li', { class: `group ${kind}` }, row.row, row.body);
  // The rows of the projects stick right under it, however many lines it has.
  new ResizeObserver(() => element.style.setProperty('--under', `${row.row.offsetHeight}px`)).observe(row.row);

  /** `all` is the same group without the search. */
  function update(next: Group, all: Group, nextView: View) {
    group = next;
    view = nextView;
    only = all.projects.length === 1 ? group.projects[0] : undefined;
    const empty = group.items.length === 0;
    // What a search leaves out would only be in the way.
    element.hidden = empty && view.search !== null;
    element.classList.toggle('empty', empty);
    // The order is not final before the scan ends, and rows must not move under the mouse.
    const still = empty || view.phase === 'scanning';
    row.row.classList.toggle('still', still);
    row.row.classList.toggle('press', !still);
    row.toggle.setAttribute('aria-disabled', String(still));
    setText(row.size, empty ? emptyLine(kind, view) : amount(kind, group));
    row.size.classList.toggle('big', isBig(group.bytes) && kind !== 'chats');
    setFacts(row.facts, empty ? [] : groupLine(group));
    row.draw(!still && isOpen(kind));
  }

  return { element, update };
}
