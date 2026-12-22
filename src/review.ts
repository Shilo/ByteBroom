import { bytesOf, type Plan } from './choose';
import { action, el, factsOf } from './dom';
import { plural, size } from './format';
import { t } from './i18n';
import { longList } from './long-list';
import type { Item } from './model';
import { itemName, whereLine } from './text';

export const nameRow = (item: Item, more: string[] = whereLine(item)) =>
  el('li', { class: 'named' }, el('span', { class: 'name', title: item.path }, itemName(item)), factsOf(more));

const names = (title: string, items: Item[]) =>
  items.length === 0 ? null : el('details', {}, el('summary', {}, title), ...longList(items, (item) => nameRow(item)));

const part = (title: string, amount: string, ...children: (Node | null)[]) =>
  el('section', { class: 'part' }, el('h2', {}, el('span', {}, title), el('span', { class: 'size' }, amount)), ...children);

const line = (text: string) => el('p', {}, text);

export function reviewPage({ packages, copies, temp, branches, look, rebuild, along }: Plan): HTMLElement {
  const binned = [...copies, ...temp];
  return el(
    'div',
    {},
    packages.length === 0
      ? null
      : part(
          t('review.forGood'),
          size(bytesOf(packages)),
          rebuild > 0 ? line(t('review.rebuild', plural(rebuild))) : null,
          line(t('review.byHand')),
          along > 0 ? line(t('review.along')) : null,
          names(t('review.packages', plural(packages.length)), packages),
        ),
    binned.length === 0
      ? null
      : part(
          t('review.toBin'),
          size(bytesOf(binned)),
          line(t('review.restore')),
          look.length === 0
            ? null
            : el(
                'div',
                { class: 'warning' },
                line(t('review.look', plural(look.length))),
                ...longList(look, (item) => nameRow(item, [t('counts.newFiles', plural(item.newFiles)), item.project])),
              ),
          names(t('review.copies', plural(copies.length)), copies),
          names(t('review.temp', plural(temp.length)), temp),
        ),
    branches.length === 0
      ? null
      : part(
          t('groups.branches.name'),
          t('counts.branches', plural(branches.length)),
          line(t('review.branches')),
          names(t('review.names'), branches),
        ),
  );
}

/** Both buttons are away from where "Review" was, so a double click there hits neither. */
export function reviewBar(goBack: () => void, confirm: () => void) {
  const back = action({ class: 'button quiet' }, goBack, t('review.goBack'));
  return { back, bar: el('div', { class: 'inner stacked' }, back, action({ class: 'button danger' }, confirm, t('review.confirm'))) };
}
