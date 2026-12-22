import { button, el, setFacts, setText } from './dom';
import { sameNames, type Group, type Project } from './groups';
import { number } from './format';
import { t } from './i18n';
import { itemRow } from './item-row';
import type { Item, Kind } from './model';
import { amount, groupLine, projectLine, type View } from './text';

const FIRST = 10;

/** The biggest come first and are most of the space, so a long rest waits behind a button. */
function longList<T>(values: T[], row: (value: T, index: number) => HTMLElement): Node[] {
  const list = el('ul', {}, ...values.slice(0, FIRST).map(row));
  if (values.length <= FIRST) return [list];
  const more = button({ class: 'link more' }, () => {
    const rest = values.slice(FIRST).map((value, index) => row(value, FIRST + index));
    list.append(...rest);
    more.remove();
    rest[0].querySelector('button')?.focus();
  }, t('list.showMore', { n: number(values.length) }));
  return [list, more];
}

/** A row that opens. Its content is built only then, because a busy PC has thousands of items. */
function expander(id: string, title: string, about: string | null, build: () => Node[]) {
  const size = el('span', { class: 'size', id: `${id}-size` });
  const facts = el('span', { class: 'facts', id: `${id}-facts` });
  const body = el('div', { class: 'body', id: `${id}-body`, hidden: '' });
  const toggle = button(
    {
      class: 'toggle',
      'aria-expanded': 'false',
      'aria-controls': body.id,
      'aria-labelledby': `${id}-name ${id}-size`,
      'aria-describedby': about ? `${id}-about ${id}-facts` : `${id}-facts`,
    },
    () => (body.hidden ? open() : close()),
    el('span', { class: 'name', id: `${id}-name` }, title),
    size,
    about ? el('span', { class: 'about', id: `${id}-about` }, about) : null,
    facts,
  );

  function open() {
    body.replaceChildren(...build());
    body.hidden = false;
    toggle.setAttribute('aria-expanded', 'true');
  }
  function close() {
    body.hidden = true;
    body.replaceChildren();
    toggle.setAttribute('aria-expanded', 'false');
  }
  return { toggle, size, facts, body, open, close };
}

function projectRow(kind: Kind, id: string, first: Project) {
  let project = first;
  const row = expander(id, project.name, null, () => {
    const now = Date.now();
    const alike = kind === 'branches' ? new Set() : sameNames(project.items);
    const draw = (item: Item) => itemRow(item, now, alike.has(item));
    const free = project.items.filter((item) => item.keep === null);
    const kept = project.items.filter((item) => item.keep !== null);
    return [
      ...longList(free, draw),
      ...(kept.length
        ? [el('h4', {}, t('list.keptHeading')), ...longList(kept, draw)]
        : []),
    ];
  });
  const update = (next: Project) => {
    project = next;
    setText(row.size, amount(kind, project));
    row.size.classList.toggle('none', project.freeCount === 0);
    setFacts(row.facts, projectLine(kind, project));
  };
  update(first);
  return { ...row, update, element: el('li', { class: 'project' }, el('h3', {}, row.toggle), row.body) };
}

export function groupRow(kind: Kind) {
  let group: Group;
  let scanning = true;
  /** Opened during a scan, so projects found later are missing and the order is not final. */
  let partial = false;
  let projects = new Map<string, ReturnType<typeof projectRow>>();
  const notice = el('div', { class: 'notice' });

  const row = expander(kind, t(`groups.${kind}.name`), t(`groups.${kind}.about`), () => {
    partial = scanning;
    projects = new Map();
    drawNotice();
    const addRow = (project: Project, index: number) => {
      const row = projectRow(kind, `${kind}-${index}`, project);
      projects.set(project.key, row);
      return row.element;
    };
    return [notice, ...longList(group.projects, addRow)];
  });

  /** Rows never move by themselves: after the scan, a person asks for the full list. */
  function drawNotice() {
    if (!partial) notice.replaceChildren();
    else if (scanning) notice.replaceChildren(el('p', {}, t('list.stillLooking')));
    else notice.replaceChildren(button({ class: 'link' }, () => { refresh(); row.toggle.focus(); }, t('list.showFull')));
  }

  /** Draws the open list again and keeps the open projects open. */
  function refresh() {
    if (row.body.hidden) return;
    const wasOpen = [...projects].filter(([, project]) => !project.body.hidden).map(([key]) => key);
    row.open();
    for (const key of wasOpen) projects.get(key)?.open();
  }

  function update(next: Group, view: View) {
    group = next;
    const ended = scanning && view.phase !== 'scanning';
    scanning = view.phase === 'scanning';
    const empty = group.items.length === 0;
    if (empty) row.close();
    row.toggle.setAttribute('aria-disabled', String(empty));
    setText(row.size, amount(kind, group));
    row.size.classList.toggle('none', group.freeCount === 0);
    setFacts(row.facts, groupLine(group, view));
    if (row.body.hidden) return;
    for (const project of group.projects) projects.get(project.key)?.update(project);
    if (ended) drawNotice();
  }

  return { ...row, update, refresh, element: el('li', { class: 'group' }, el('h2', {}, row.toggle), row.body) };
}
