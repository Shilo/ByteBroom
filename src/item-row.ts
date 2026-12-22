import { openFolder } from './backend';
import { button, el, marked, setFacts, setText } from './dom';
import { fullDate, plural, size } from './format';
import { changedAt, looksFirst } from './groups';
import { t } from './i18n';
import type { Item } from './model';
import type { Found } from './search';
import { extrasLine, itemLine, itemName, NAMES_SHOWN, packagesLine, question, reason } from './text';
import { packagesOf, tickBox } from './ticks';

/** The scan names no more than this. */
const MOST_NAMES = 200;

export function itemRow(item: Item, now: number, alike: boolean, found: Found | null): HTMLLIElement {
  const name = itemName(item);
  const why = reason(item);
  const look = looksFirst(item);
  const extras = look ? null : extrasLine(item);
  const id = `item-${item.id}`;
  const problem = el('p', { class: 'problem', role: 'alert' });
  const facts = el('p', { class: 'facts', id: `${id}-facts` });
  const paths = [...new Set([...(alike ? [item.path] : []), ...(found?.paths(item) ?? [])])];
  setFacts(facts, [...packagesLine(item, packagesOf(item)), ...itemLine(item, now, paths)]);
  const changed = changedAt(item);
  if (changed !== null) facts.title = fullDate(changed);

  const open = button({ class: 'link', 'aria-label': t('item.openFolderNamed', { name }) }, async () => {
    try {
      await openFolder(item.path);
      setText(problem, '');
    } catch (error) {
      console.error(error);
      setText(problem, t('item.openFailed'));
    }
  }, t('item.openFolder'));

  return el(
    'li',
    { class: why ? 'item kept' : 'item' },
    tickBox({ id, 'aria-describedby': facts.id }, () => [item], true),
    el(why ? 'span' : 'label', { class: 'name', title: item.path, ...(why ? {} : { for: id }) }, ...marked(name, found?.marks(name))),
    // A branch frees nothing worth showing.
    item.kind === 'branches' ? null : el('span', { class: 'size' }, size(item.bytes)),
    why ? el('p', { class: 'why' }, why) : null,
    extras ? el('p', {}, extras) : null,
    look ? newFiles(item) : null,
    facts,
    el('div', { class: 'actions' }, item.kind === 'copies' && (why || look) ? copyButton(item, problem) : null, open),
    problem,
  );
}

function newFiles({ newFiles, extras }: Item) {
  const row = (name: string) => el('li', {}, name);
  // The new files come first in `extras`, and only those belong under this sentence.
  const first = Math.min(NAMES_SHOWN, newFiles);
  const names = el('ul', { class: 'files' }, ...extras.slice(0, first).map(row));
  const more = button({ class: 'link' }, () => {
    names.replaceChildren(...extras.map(row), extras.length < MOST_NAMES ? '' : row(t('item.moreFiles')));
    more.remove();
    // It scrolls now, so the keyboard has to reach it.
    names.classList.add('all');
    names.tabIndex = 0;
    names.focus({ preventScroll: true });
  }, t('item.showNames'));
  return el(
    'div',
    { class: 'new-files' },
    el('p', {}, t('item.newFiles', plural(newFiles))),
    names,
    extras.length > first ? more : null,
  );
}

function copyButton(item: Item, problem: HTMLElement) {
  const label = el('span', { 'aria-live': 'polite' }, t('item.copyQuestion'));
  let reset: ReturnType<typeof setTimeout>;
  const copy = button({ class: 'link', title: t('item.copyQuestionNamed', { name: item.name }) }, async () => {
    try {
      await navigator.clipboard.writeText(question(item));
      setText(problem, '');
      // Keeps "Open folder" in place while the shorter text shows.
      copy.style.minWidth = `${copy.offsetWidth}px`;
      setText(label, t('item.copied'));
      clearTimeout(reset);
      reset = setTimeout(() => setText(label, t('item.copyQuestion')), 4000);
    } catch (error) {
      console.error(error);
      setText(problem, t('item.copyFailed'));
    }
  }, label);
  return copy;
}
