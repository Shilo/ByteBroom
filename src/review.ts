import { bytesOf, type Plan } from './choose';
import { el, factsOf, type Child } from './dom';
import { list, plural, size } from './format';
import { sentences } from './frame';
import { looksFirst, type Listed } from './groups';
import { t } from './i18n';
import { icon, sign, type IconName } from './icons';
import { longList } from './long-list';
import type { Item } from './model';
import { openRow } from './open-row';
import { itemName, lookNames, notInGit, notInGitLine, someNames, whereLine } from './text';

export const line = (text: string, kind = '') => el('p', { class: kind }, text);

const pathOf = (item: Item) => (item.kind === 'branches' ? [] : [item.path]);

/** The path is written out here, because this is the last look before it goes. */
export const nameRow = (item: Item, ...more: Child[]) =>
  el(
    'li',
    { class: 'named' },
    el('span', { class: 'name' }, itemName(item)),
    factsOf([size(item.bytes), ...whereLine(item), ...pathOf(item)]),
    ...more,
  );

/** How much is gone for good and how much can come back, and what to know before that. */
export function reviewHead(plan: Plan): Child[] {
  const { packages, branches, copies, temp, lookPackages, lookCopies } = plan;
  const total = (name: 'gone' | 'bin', words: string, items: Item[]) =>
    items.length === 0 ? null : el('span', { class: `total ${name}` }, icon(name), el('span', {}, words), el('span', { class: 'size' }, size(bytesOf(items))));
  const look = lookPackages.length + lookCopies.length;
  const secret = notInGitLine(plan);
  return [
    el(
      'div',
      { class: 'totals' },
      total('gone', t('fate.good'), [...packages, ...branches]),
      total('bin', t('fate.bin'), [...copies, ...temp]),
    ),
    look > 0 ? sign('warning', 'look', t('review.look', plural(look))) : null,
    secret ? sign('warning', 'look', secret) : null,
  ];
}

interface Entry {
  name: string;
  note: string;
  items: Item[];
}

/** What it is, the part to look at first in the open, and everything else one press away. */
function entryRow({ name, note, items }: Entry) {
  const look = items.filter(looksFirst);
  const mark = look.length > 0 ? sign('warning', 'look', t('list.look')) : items.some(notInGit) ? sign('warning', 'look', t('review.notInGitMark')) : null;
  const about = (item: Listed) => {
    if (looksFirst(item)) return line(someNames(lookNames(item)), 'files');
    return notInGit(item) ? line(someNames(item.extras, item.count), 'files') : null;
  };
  const [only] = items;
  // The row itself says the rest.
  const isSaid = items.length === 1 && itemName(only) === name;
  return openRow({
    open: look.length > 0,
    heading: 'h4',
    name: [name],
    notes: [mark, el('span', { class: 'where' }, note)],
    size: size(bytesOf(items)),
    build: () => isSaid ? [el('div', { class: 'named' }, about(only), factsOf(pathOf(only)))] : longList([...look, ...items.filter((item) => !looksFirst(item))], (item) => nameRow(item, about(item))),
  });
}

/** What holds something special comes first, then the biggest. */
const rank = ({ items }: Entry) => (items.some(looksFirst) ? 0 : items.some(notInGit) ? 1 : 2);
const rows = (entries: Entry[]) =>
  longList(entries.sort((a, b) => rank(a) - rank(b) || bytesOf(b.items) - bytesOf(a.items)), entryRow);

function byProject(items: Item[], note: (count: number) => string): Entry[] {
  const all = new Map<string, Item[]>();
  for (const item of items) {
    const key = item.projectPath || item.project;
    all.set(key, [...(all.get(key) ?? []), item]);
  }
  return [...all.values()].map((own) => ({ name: own[0].project, note: note(own.length), items: own }));
}

const part = (name: IconName, title: string, ...children: Child[]) =>
  el('section', { class: `part ${name}` }, el('h3', {}, icon(name), el('span', {}, title)), ...children);

export function reviewParts(plan: Plan): HTMLElement[] {
  const { packages, copies, temp, branches, rebuild, along } = plan;
  const binned = [...copies, ...temp];
  return [
    packages.length === 0
      ? null
      : part(
          'gone',
          t('review.forGood'),
          line(t('review.byHand')),
          line(
            sentences(
              t('review.packages', plural(packages.length)),
              along > 0 ? t('review.along') : null,
              rebuild > 0 ? t('review.rebuild', plural(rebuild)) : null,
            ),
            'soft',
          ),
          ...rows(byProject(packages, (count) => t('counts.folders', plural(count)))),
        ),
    branches.length === 0
      ? null
      : part(
          'gone',
          t('review.forGood'),
          line(sentences(t('counts.branches', plural(branches.length)), t('review.branches'))),
          ...rows(byProject(branches, (count) => t('counts.branches', plural(count)))),
        ),
    binned.length === 0
      ? null
      : part(
          'bin',
          t('review.toBin'),
          line(
            sentences(
              list([
                ...(copies.length > 0 ? [t('review.copies', plural(copies.length))] : []),
                ...(temp.length > 0 ? [t('review.temp', plural(temp.length))] : []),
              ]),
              t('review.restore'),
            ),
          ),
          ...rows(binned.map((item) => ({ name: itemName(item), note: item.project, items: [item] }))),
        ),
  ].filter((own) => own !== null);
}
