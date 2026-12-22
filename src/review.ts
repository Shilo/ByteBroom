import { bytesOf, type Plan } from './choose';
import { action, el, factsOf, type Child } from './dom';
import { plural, size } from './format';
import { t } from './i18n';
import { icon } from './icons';
import { longList } from './long-list';
import type { Item } from './model';
import { itemName, lookNames, notInGitLine, onlyBin, someNames, whereLine } from './text';

/** The path is written out here, because this is the last look before it goes. */
export const nameRow = (item: Item, ...more: Child[]) =>
  el(
    'li',
    { class: 'named' },
    el('span', { class: 'name' }, itemName(item)),
    factsOf([size(item.bytes), ...whereLine(item), ...(item.kind === 'branches' ? [] : [item.path])]),
    ...more,
  );

const names = (title: string, items: Item[]) =>
  items.length === 0
    ? null
    : el('details', {}, el('summary', {}, title, icon('arrow')), ...longList(items, (item) => nameRow(item)));

export const part = (kind: string, title: string, amount: string | null, ...children: Child[]) =>
  el(
    'section',
    { class: `part ${kind}` },
    el('h2', {}, el('span', {}, title), amount && el('span', { class: 'size' }, amount)),
    ...children,
  );

export const line = (text: string) => el('p', {}, text);

/** What needed a look first is named again in the open. */
const warning = (title: string, items: Item[]) =>
  items.length === 0
    ? null
    : el(
        'div',
        { class: 'warning' },
        el('p', { class: 'look-head' }, icon('warning'), el('span', {}, title)),
        ...longList(items, (item) => {
          const names = someNames(lookNames(item));
          return nameRow(item, line(item.kind === 'copies' ? t('review.newFiles', { ...plural(item.newFiles), names }) : names));
        }),
      );

export function reviewPage(plan: Plan): HTMLElement {
  const { packages, copies, temp, branches, lookPackages, lookCopies, rebuild, along } = plan;
  const binned = [...copies, ...temp];
  const secret = notInGitLine(plan);
  return el(
    'div',
    { class: 'parts' },
    packages.length === 0
      ? null
      : part(
          'gone',
          t('review.forGood'),
          size(bytesOf(packages)),
          line([...(rebuild > 0 ? [t('review.rebuild', plural(rebuild))] : []), t('review.byHand')].join(' ')),
          along > 0 ? line(t('review.along')) : null,
          warning(t('review.finished'), lookPackages),
          names(t('review.packages', plural(packages.length)), packages),
        ),
    binned.length === 0
      ? null
      : part(
          'bin',
          t('review.toBin'),
          size(bytesOf(binned)),
          line(t('review.restore')),
          secret ? line(secret) : null,
          warning(t('review.look', plural(lookCopies.length)), lookCopies),
          names(t('review.copies', plural(copies.length)), copies),
          names(t('review.temp', plural(temp.length)), temp),
        ),
    branches.length === 0
      ? null
      : part(
          'merged',
          t('groups.branches.name'),
          size(bytesOf(branches)),
          line(t('review.branches')),
          names(t('counts.branches', plural(branches.length)), branches),
        ),
  );
}

/** Both buttons are away from where "Review" was, so a double click there hits neither. */
export function reviewBar(plan: Plan, goBack: () => void, confirm: () => void) {
  const back = action({ class: 'button' }, goBack, t('review.goBack'));
  const go = onlyBin(plan)
    ? action({ class: 'button main' }, confirm, t('review.confirmBin'))
    : action({ class: 'button danger' }, confirm, t('review.confirm'));
  return { back, bar: el('div', { class: 'inner stacked' }, back, go) };
}
