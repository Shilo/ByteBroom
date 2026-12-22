import { button, el, setFacts, setText } from './dom';
import { looksFirst, sameNames, type Group, type Project } from './groups';
import { t } from './i18n';
import { itemRow } from './item-row';
import { longList } from './long-list';
import type { Item, Kind } from './model';
import type { Found } from './search';
import { amount, groupLine, projectLine, type View } from './text';
import { tickBox } from './ticks';

/** A row that opens. Its content is built only then, because a busy PC has thousands of items. */
function expander(
  heading: 'h2' | 'h3',
  id: string,
  title: string,
  about: string | null,
  itemsOf: () => Item[],
  build: () => (Node | string)[],
) {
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
  const tick = tickBox({ 'aria-labelledby': `${id}-name ${id}-size` }, itemsOf);
  const line = el('div', { class: 'row' }, tick, el(heading, {}, toggle));
  return { line, toggle, size, facts, body, open, close };
}

function projectRow(kind: Kind, id: string, first: Project, found: Found | null) {
  let project = first;
  const row = expander('h3', id, project.name, null, () => project.items, () => {
    const now = Date.now();
    const alike = kind === 'branches' ? new Set() : sameNames(project.items);
    const draw = (item: Item) => itemRow(item, now, alike.has(item), found);
    const part = (heading: string | null, items: Item[]) =>
      items.length ? [heading ? el('h4', {}, heading) : '', ...longList(items, draw)] : [];
    return [
      ...part(null, project.items.filter((item) => item.keep === null && !looksFirst(item))),
      ...part(t('list.lookHeading'), project.items.filter(looksFirst)),
      ...part(t('list.keptHeading'), project.items.filter((item) => item.keep !== null)),
    ];
  });
  const update = (next: Project) => {
    project = next;
    setText(row.size, amount(kind, project));
    row.size.classList.toggle('none', project.freeCount === 0);
    setFacts(row.facts, projectLine(kind, project));
  };
  update(first);
  return { ...row, update, element: el('li', { class: 'project' }, row.line, row.body) };
}

export function groupRow(kind: Kind) {
  let group: Group | undefined;
  let scanning = true;
  let found: Found | null = null;
  /** Opened during a scan, so projects found later are missing and the order is not final. */
  let partial = false;
  let projects = new Map<string, ReturnType<typeof projectRow>>();
  const notice = el('div', { class: 'notice' });

  const row = expander('h2', kind, t(`groups.${kind}.name`), t(`groups.${kind}.about`), () => group?.items ?? [], () => {
    partial = scanning;
    projects = new Map();
    drawNotice();
    const addRow = (project: Project, index: number) => {
      const row = projectRow(kind, `${kind}-${index}`, project, found);
      projects.set(project.key, row);
      return row.element;
    };
    return [notice, ...longList(group?.projects ?? [], addRow)];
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
    found = view.search;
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

  return { ...row, update, refresh, element: el('li', { class: 'group' }, row.line, row.body) };
}
