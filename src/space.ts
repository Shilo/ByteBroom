import { openFolder } from './backend';
import { action, button, el, setText } from './dom';
import { roundSize, size } from './format';
import { announceTitle, page, show } from './frame';
import { nothing } from './group-page';
import type { Listed } from './groups';
import { t } from './i18n';
import { icon } from './icons';
import type { Space, Spot } from './model';
import { openRow } from './open-row';
import { MAIN } from './press';
import { line } from './review';
import { canGo, elsewhere, folderOf } from './space-model';

/**
 * Where the space went: the places with the most new files, and the biggest ones. It ignores the age that is chosen,
 * because that hides everything new, and it only shows. `showAt` leads to what can go in a folder.
 */
export function space(open: () => void, showAt: (path: string) => void, goBack: () => void, openScratch: () => void) {
  const way = button({ class: 'way', id: 'space', 'data-page': 'space', [MAIN]: '', 'aria-describedby': 'space-size space-state' }, open, t('space.title'));
  const amount = el('span', { class: 'size soft', id: 'space-size' });
  const state = el('div', { class: 'notes', id: 'space-state' });
  const entry = el('div', { class: 'entry' }, way, amount, icon('arrow'), state);
  let now: Space | null = null;
  let items: Listed[] = [];
  let waits = '';

  /** `words` stand there until a scan says where the space went. */
  function update(next: Space | null, list: Listed[], words: string) {
    [now, items, waits] = [next, list, words];
    setText(amount, now ? t('space.new', { size: roundSize(now.newBytes) }) : '');
    setText(state, now ? t('space.recent', { days: now.days }) : waits);
    if (page === 'space') showPage();
  }

  const showPage = () =>
    show({
      name: 'space',
      title: t('space.title'),
      head: [line(t('space.about'), 'about'), action({ class: 'link', id: 'open-scratch' }, openScratch, t('scratch.title'))],
      list: now ? pageOf(now) : el('div', {}, nothing(waits)),
      back: goBack,
    });

  function openPage() {
    showPage();
    announceTitle(t('space.about'));
  }

  const pageOf = (own: Space) =>
    el(
      'div',
      { class: 'space' },
      ...part('new', t('space.recent', { days: own.days }), t('space.newHint'), own.new, own.newBytes),
      ...part('biggest', t('space.biggest'), '', own.biggest, own.bytes),
    );

  function part(key: string, title: string, about: string, spots: Spot[], total: number) {
    const rest = elsewhere(spots, total);
    return [
      el('div', { class: 'space-head' }, el('h3', {}, title), el('span', { class: 'size' }, size(total))),
      about ? line(about, 'soft small') : null,
      spots.length === 0 ? nothing(t('space.none')) : el('ul', {}, ...spots.map((spot) => spotRow(key, spot))),
      spots.length > 0 && rest > 0
        ? el('p', { class: 'space-rest soft' }, el('span', {}, t('space.elsewhere')), el('span', { class: 'size' }, size(rest)))
        : null,
    ].filter((child) => child !== null);
  }

  function spotRow(key: string, spot: Spot) {
    const { name, path, bytes, hint, parts } = spot;
    const free = canGo(spot, items);
    const problem = el('p', { class: 'problem', role: 'alert' });
    // What only its own app can make smaller has no way to its files, because deleting them there loses everything.
    const folder = hint
      ? null
      : button({ class: 'link', 'aria-label': t('item.openFolderNamed', { name }) }, async () => {
          try {
            await openFolder(path);
            setText(problem, '');
          } catch (error) {
            console.error(error);
            setText(problem, t('item.openFailed'));
          }
        }, t('item.openFolder'));
    return openRow({
      key: `space/${key}/${path}`,
      heading: 'h4',
      name: [name],
      notes: [free > 0 ? el('span', {}, t('space.canGo', { size: size(free) })) : null, el('span', { class: 'where' }, path)],
      size: size(bytes),
      build: () => [
        hint ? line(t(`space.hints.${hint}`)) : null,
        parts.length > 0
          ? el('ul', { class: 'space-parts' }, ...parts.map((own) => el('li', {}, el('span', {}, own.name), el('span', { class: 'size' }, size(own.bytes)))))
          : null,
        el(
          'div',
          { class: 'space-acts' },
          free > 0 ? button({ class: 'link', 'aria-label': t('space.showNamed', { name }) }, () => showAt(folderOf(spot)), t('space.show')) : null,
          folder,
        ),
        problem,
      ],
    });
  }

  return { entry, update, openPage };
}
