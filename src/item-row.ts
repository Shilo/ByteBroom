import { openFolder } from './backend';
import { canTick } from './choose';
import { button, el, marked, setText } from './dom';
import { fullDate, isBig, size } from './format';
import { bytesWithPackages, changedAt, looksFirst, type Listed } from './groups';
import { t } from './i18n';
import { icon } from './icons';
import type { Item } from './model';
import { MAIN, wholeRow } from './press';
import type { Found } from './search';
import { extrasLine, itemLine, itemName, lookLine, lookNames, NAMES_SHOWN, packagesLine, question, reason, someNames } from './text';
import { enabled, packagesOf, tickBox } from './ticks';

export function itemRow(item: Listed, now: number, alike: boolean, found: Found | null): HTMLLIElement {
  const id = `item-${item.id}`;
  const name = itemName(item);
  const look = looksFirst(item);
  const problem = el('p', { class: 'problem', role: 'alert' });
  // Where nothing is decided by group, a person has to go and look. The review shows all other paths.
  const place = alike || look || !canTick(item) ? [item.path] : [];
  const bytes = bytesWithPackages([item], new Map([[item.id, packagesOf(item)]]));
  const paths = [...new Set([...place, ...(found?.paths(item) ?? [])])];
  const mark = (text: string) => marked(text, found?.marks(text));
  const facts = el(
    'p',
    { class: 'facts', id: `${id}-facts` },
    ...[...packagesLine(packagesOf(item)), ...itemLine(item, now, paths)].map((fact) => el('span', {}, ...mark(fact))),
  );
  const changed = changedAt(item);
  if (changed !== null) facts.title = fullDate(changed);

  const strong = reason(item) ?? lookLine(item);
  const why = strong ?? extrasLine(item);
  // The warning comes first, because the decision is made at the box, also by somebody who only hears it.
  const said = {
    'aria-labelledby': `${id}-name ${id}-size`,
    'aria-describedby': why ? `${id}-why ${facts.id}` : facts.id,
  };
  const tick = enabled && canTick(item) ? tickBox({ [MAIN]: '', ...said }, () => [item], true) : null;
  // Tab reaches nothing else in a row without a box, so this has to say why it stays.
  const folder = folderButton(item, problem, tick ? {} : { [MAIN]: '', 'aria-describedby': said['aria-describedby'] });

  const names = look ? newFiles(item) : null;
  const copy = item.kind === 'copies' && (item.keep || item.newFiles > 0) ? copyButton(item, problem) : null;
  const row = el(
    'div',
    { class: 'row' },
    tick?.label ?? null,
    el(
      'div',
      { class: 'text' },
      el('span', { class: 'name', id: `${id}-name` }, ...mark(name)),
      why ? el('p', { class: strong ? '' : 'small', id: `${id}-why` }, why) : null,
      names?.first ?? null,
      facts,
      names?.more || copy ? el('div', { class: 'links' }, names?.more ?? null, copy) : null,
      problem,
    ),
    el('span', { class: isBig(bytes) ? 'size big' : 'size', id: `${id}-size` }, size(bytes)),
    folder,
  );
  if (tick) wholeRow(row, tick.input);
  return el('li', { class: `item${item.keep ? ' kept' : ''}${tick ? '' : ' plain'}` }, row);
}

/** `problem` is where it says that the folder did not open. */
export const folderButton = (item: Item, problem: HTMLElement, attributes: Record<string, string> = {}) =>
  button(
    {
      class: 'open-folder',
      title: t('item.openFolder'),
      'aria-label': t('item.openFolderNamed', { name: itemName(item) }),
      ...attributes,
    },
    async () => {
      try {
        await openFolder(item.path);
        setText(problem, '');
      } catch (error) {
        console.error(error);
        setText(problem, t('item.openFailed'));
      }
    },
    icon('folder'),
  );

/** The first names, and a button for the rest. */
function newFiles(item: Listed) {
  const all = lookNames(item);
  const first = el('p', { class: 'files' }, someNames(all));
  if (all.length <= NAMES_SHOWN) return { first, more: null };
  const more = button({ class: 'link' }, () => {
    const rows = [...all, ...(item.newFiles > all.length ? [t('item.moreFiles')] : [])];
    // It scrolls, so the keyboard has to reach it.
    const full = el('ul', { class: 'files all', tabindex: '0' }, ...rows.map((name) => el('li', {}, name)));
    first.replaceWith(full);
    more.remove();
    full.focus({ preventScroll: true });
  }, t('item.showNames'));
  return { first, more };
}

function copyButton(item: Item, problem: HTMLElement) {
  const label = el('span', { 'aria-live': 'polite' }, t('item.copyQuestion'));
  let reset: ReturnType<typeof setTimeout>;
  return button({ class: 'link', title: t('item.copyQuestionNamed', { name: item.name }) }, async () => {
    try {
      await navigator.clipboard.writeText(question(item));
      setText(problem, '');
      setText(label, t('item.copied'));
      clearTimeout(reset);
      reset = setTimeout(() => setText(label, t('item.copyQuestion')), 4000);
    } catch (error) {
      console.error(error);
      setText(problem, t('item.copyFailed'));
    }
  }, label);
}
