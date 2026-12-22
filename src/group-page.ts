import { el, marked, type Child } from './dom';
import { wholeFate } from './fates';
import { looksFirst, sameNames, type Group, type Project } from './groups';
import { t } from './i18n';
import { sign } from './icons';
import { itemRow } from './item-row';
import { longList } from './long-list';
import { lookSign } from './look-sign';
import type { Item, Kind } from './model';
import { openRow } from './open-row';
import { allKept, amount, emptyLine, projectLine, type View } from './text';
import { tickBox } from './ticks';

/** Groups with so few items show all of them right away. */
const FEW = 8;

/** The items of one project: what can go, what needs a look first, and what has to stay. */
function itemsOf(kind: Kind, key: string, { items }: Project, view: View): Child[] {
  const now = Date.now();
  const alike = kind === 'branches' ? new Set() : sameNames(items);
  // A search draws the list again after each key, so it starts with short lists.
  const rows = (own: Item[], part: string) =>
    own.length === 0 ? [] : longList(own, (item) => itemRow(item, now, alike.has(item), view.search), view.search ? undefined : `${key}/${part}`);
  return [
    ...rows(items.filter((item) => item.keep === null && !looksFirst(item)), 'free'),
    ...rows(items.filter(looksFirst), 'look'),
    ...rows(items.filter((item) => item.keep !== null), 'kept'),
  ];
}

function projectRow(kind: Kind, project: Project, view: View, heading: 'h3' | 'h4', open: boolean) {
  const key = `${kind}/${project.key}`;
  const { items, freeCount, lookCount } = project;
  const facts = projectLine(kind, project);
  return openRow({
    key,
    open,
    heading,
    name: marked(project.name, view.search?.marks(project.name)),
    notes: [
      ...facts.map((fact) => el('span', {}, fact)),
      freeCount === 0 && lookCount > 0 ? el('span', {}, t('list.oneByOne')) : null,
      allKept(kind, project) ? sign('stay', '', t('list.keptAll')) : null,
      lookCount > 0 ? lookSign(() => items, true) : null,
    ],
    size: amount(kind, project),
    tick: (labelledBy) => tickBox({ 'aria-labelledby': labelledBy }, () => items).label,
    build: () => itemsOf(kind, key, project, view),
  });
}

function projectRows({ kind, projects, items }: Group, view: View, heading: 'h3' | 'h4') {
  const open = items.length <= FEW || projects.length === 1;
  return longList(projects, (project) => projectRow(kind, project, view, heading, open), view.search ? undefined : kind);
}

export const nothing = (text: string, ...more: Child[]) => el('p', { class: 'nothing' }, text, ...more);

/** One group closely. `showNewer` makes a button that shows what the age filter hides. */
export function groupPage(group: Group, view: View, showNewer: () => HTMLElement) {
  const { kind, items } = group;
  const isEmpty = items.length === 0;
  const isHidden = isEmpty && view.found.has(kind);
  // During a scan, a group can still get its first items.
  const signs = isEmpty && view.phase !== 'scanning' ? [] : allKept(kind, group) ? [sign('stay', '', t('list.keptAll'))] : wholeFate(kind);
  return {
    name: kind,
    title: t(`groups.${kind}.name`),
    head: [
      el('p', { class: 'about' }, t(`groups.${kind}.about`)),
      signs.length > 0 ? el('div', { class: 'signs' }, ...signs) : null,
    ],
    list: el(
      'div',
      {},
      // The order is not final before the scan ends, and rows must not move under the mouse.
      ...(view.phase === 'scanning'
        ? [nothing(t('choose.scanning'))]
        : view.phase === 'done' && view.found.size === 0
          ? [nothing(t('empty'))]
          : isEmpty
            ? [nothing(emptyLine(kind, view), ...(isHidden && view.days > 0 ? [' ', showNewer()] : []))]
            : projectRows(group, view, 'h3')),
    ),
  };
}

/** All that a search found, whatever group it is in. */
export function searchPage(title: string, groups: Group[], view: View, notes: Child[]) {
  return {
    name: 'search',
    title,
    head: notes,
    list: el(
      'div',
      {},
      ...groups
        .filter(({ items }) => items.length > 0)
        .map((group) =>
          el(
            'section',
            { class: 'found' },
            el('div', { class: 'found-head' }, el('h3', {}, t(`groups.${group.kind}.name`)), ...wholeFate(group.kind)),
            ...projectRows(group, view, 'h4'),
          ),
        ),
    ),
  };
}
