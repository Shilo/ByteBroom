import { openBin, openFolder } from './backend';
import { canTick } from './choose';
import { button, el, marked, setText, type Child } from './dom';
import { fullDate, size } from './format';
import { bytesWithPackages, changedAt, looksFirst, type Listed } from './groups';
import { t } from './i18n';
import { icon, sign, type IconName } from './icons';
import type { Item } from './model';
import { MAIN, wholeRow } from './press';
import type { Found } from './search';
import { extrasLine, itemLine, itemName, lookLine, lookNames, NAMES_SHOWN, packagesLine, placeOf, question, reason, someNames } from './text';
import { enabled, packagesOf, tickBox } from './ticks';

export function itemRow(item: Listed, now: number, alike: boolean, found: Found | null): HTMLLIElement {
  const id = `item-${item.id}`;
  const name = itemName(item);
  const look = looksFirst(item);
  const isChat = item.kind === 'chats';
  const problem = el('p', { class: 'problem', role: 'alert' });
  // Where nothing is decided by group, a person has to go and look.
  const place = alike || look || !canTick(item) ? [placeOf(item)] : [];
  const paths = [...new Set([...place, ...(found?.paths(item) ?? [])])];
  const mark = (text: string) => marked(text, found?.marks(text));
  const facts = el(
    'p',
    { class: 'facts', id: `${id}-facts` },
    ...[...packagesLine(packagesOf(item)), ...itemLine(item, now, paths)].map((fact) => el('span', {}, ...mark(fact))),
  );
  const changed = changedAt(item);
  if (changed !== null) facts.title = fullDate(changed);

  const why = reason(item) ?? lookLine(item) ?? extrasLine(item);
  // The warning comes first, because the decision is made at the box, also by somebody who only hears it.
  const said = {
    'aria-labelledby': `${id}-name ${id}-size`,
    'aria-describedby': why ? `${id}-mark ${id}-why ${facts.id}` : facts.id,
  };
  const tick = enabled && canTick(item) ? tickBox({ [MAIN]: '', ...said }, () => [item], true) : null;
  // Tab reaches nothing else in a row without a box, so this has to say why it stays.
  const folder = folderButton(item, problem, tick ? {} : { [MAIN]: '', 'aria-describedby': said['aria-describedby'] });

  const names = look && lookNames(item).length > 0 ? newFiles(item) : null;
  const ask = item.kind === 'copies' && (item.keep || item.newFiles > 0) ? askButton(item, problem) : null;
  const row = el(
    'div',
    { class: 'row' },
    tick?.label ?? null,
    el(
      'div',
      { class: 'text' },
      el(
        'p',
        {},
        el('span', { class: 'name', id: `${id}-name` }, ...mark(name)),
        el('span', { class: 'mark', id: `${id}-mark` }, item.keep && !isChat ? sign('stay', '', t('list.stay')) : look ? sign('warning', 'look', t('list.look')) : null),
      ),
    ),
    el('div', { class: ask || look ? 'acts' : 'acts quiet' }, folder, ask?.element ?? null),
    el('span', { class: 'size', id: `${id}-size` }, size(bytesWithPackages([item], new Map([[item.id, packagesOf(item)]])))),
    el(
      'div',
      { class: 'details' },
      why ? el('p', { class: 'why', id: `${id}-why` }, why) : null,
      names?.first ?? null,
      facts,
      names?.more ?? null,
      ask?.said ?? null,
      problem,
    ),
  );
  if (tick) wholeRow(row, tick.input);
  return el('li', { class: item.keep && !isChat ? 'item kept' : 'item' }, row);
}

const mini = (name: IconName, words: string, said: string, onClick: () => void, attributes: Record<string, string> = {}) =>
  button({ class: 'mini', title: words, 'aria-label': said, ...attributes }, onClick, icon(name));

/** `problem` is where it says that the folder did not open. Only the Recycle Bin itself can show or restore what is in it. */
export const folderButton = (item: Item, problem: HTMLElement, attributes?: Record<string, string>) => {
  const [inBin, vars] = [item.kind === 'recycled', { name: itemName(item) }];
  const [words, said] = inBin ? [t('item.openBin'), t('item.openBinNamed', vars)] : [t('item.openFolder'), t('item.openFolderNamed', vars)];
  return mini(inBin ? 'bin' : 'folder', words, said, async () => {
    try {
      await (inBin ? openBin() : openFolder(item.path));
      setText(problem, '');
    } catch (error) {
      console.error(error);
      setText(problem, t('item.openFailed'));
    }
  }, attributes);
};

/** The first names, and a button for the rest. */
function newFiles(item: Listed): { first: HTMLElement; more: Child } {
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

/** Copies a question that an AI app on this PC can answer by looking into the folder. */
function askButton(item: Item, problem: HTMLElement) {
  const said = el('p', { class: 'why', role: 'status' });
  let reset: ReturnType<typeof setTimeout>;
  const element = mini('ask', t('item.copyQuestion'), t('item.copyQuestionNamed', { name: item.name }), async () => {
    try {
      await navigator.clipboard.writeText(question(item));
      setText(problem, '');
      setText(said, t('item.copied'));
      clearTimeout(reset);
      reset = setTimeout(() => setText(said, ''), 4000);
    } catch (error) {
      console.error(error);
      setText(problem, t('item.copyFailed'));
    }
  });
  return { element, said };
}
