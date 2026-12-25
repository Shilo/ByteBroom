import { bytesOf, type Plan } from './choose';
import { el, factsOf, type Child } from './dom';
import { list, plural, size } from './format';
import { sentences } from './frame';
import { looksFirst, projectName, type Listed } from './groups';
import { t } from './i18n';
import { icon, sign, type IconName } from './icons';
import { longList } from './long-list';
import type { Item } from './model';
import { openRow } from './open-row';
import { exactLine, itemName, lookNames, notInGit, notInGitLine, someNames, whereLine } from './text';

export const line = (text: string, kind = '') => el('p', { class: kind }, text);

/** The path is written out here, because this is the last look before it goes. */
export const nameRow = (item: Item, ...more: Child[]) =>
  el(
    'li',
    { class: 'named' },
    el('span', { class: 'name' }, itemName(item)),
    factsOf([size(item.bytes), ...whereLine(item), ...exactLine(item)]),
    ...more,
  );

/** How much is gone for good and how much can come back, and what to know before that. */
export function reviewHead(plan: Plan): Child[] {
  const { packages, branches, caches, recycled, copies, temp, downloads, look } = plan;
  const total = (name: 'gone' | 'bin', words: string, items: Item[]) =>
    items.length === 0 ? null : el('span', { class: `total ${name}` }, icon(name), el('span', {}, words), el('span', { class: 'size' }, size(bytesOf(items))));
  const secret = notInGitLine(plan);
  return [
    el(
      'div',
      { class: 'totals' },
      total('gone', t('fate.good'), [...recycled, ...packages, ...caches, ...branches]),
      total('bin', t('fate.bin'), [...copies, ...temp, ...downloads]),
    ),
    look.length > 0 ? sign('warning', 'look', t('review.look', plural(look.length))) : null,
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
    const names = lookNames(item);
    if (names.length > 0) return line(someNames(names), 'files');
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
    build: () => isSaid ? [el('div', { class: 'named' }, about(only), factsOf(exactLine(only)))] : longList([...look, ...items.filter((item) => !looksFirst(item))], (item) => nameRow(item, about(item))),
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
  return [...all.values()].map((own) => ({ name: projectName(own[0]), note: note(own.length), items: own }));
}

const part = (name: IconName, title: string, ...children: Child[]) =>
  el('section', { class: `part ${name}` }, el('h3', {}, icon(name), el('span', {}, title)), ...children);

export function reviewParts(plan: Plan): HTMLElement[] {
  const { packages, copies, temp, branches, caches, downloads, recycled, rebuild, along } = plan;
  const single = [...copies, ...temp].map((item) => ({ name: itemName(item), note: projectName(item), items: [item] }));
  const itemCount = (count: number) => t('counts.items', plural(count));
  return [
    // First, because nothing can bring these back.
    recycled.length === 0
      ? null
      : part(
          'gone',
          t('review.forGood'),
          line(t('review.recycled', plural(recycled.length))),
          ...rows(byProject(recycled, itemCount)),
        ),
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
    caches.length === 0
      ? null
      : part('gone', t('review.forGood'), line(t('review.caches', plural(caches.length))), ...rows(byProject(caches, itemCount))),
    branches.length === 0
      ? null
      : part(
          'gone',
          t('review.forGood'),
          line(sentences(t('counts.branches', plural(branches.length)), t('review.branches'))),
          ...rows(byProject(branches, (count) => t('counts.branches', plural(count)))),
        ),
    single.length + downloads.length === 0
      ? null
      : part(
          'bin',
          t('review.toBin'),
          line(
            sentences(
              list([
                ...(copies.length > 0 ? [t('review.copies', plural(copies.length))] : []),
                ...(temp.length > 0 ? [t('review.temp', plural(temp.length))] : []),
                ...(downloads.length > 0 ? [t('review.downloads', plural(downloads.length))] : []),
              ]),
              t('review.restore'),
            ),
          ),
          // Downloads can be hundreds of single files.
          ...rows([...single, ...byProject(downloads, itemCount)]),
        ),
  ].filter((own) => own !== null);
}
