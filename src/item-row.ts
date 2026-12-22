import { openFolder } from './backend';
import { button, el, setFacts, setText } from './dom';
import { fullDate, size } from './format';
import { t } from './i18n';
import type { Item } from './model';
import { extrasLine, itemLine, itemName, question, reason } from './text';

export function itemRow(item: Item, now: number, where: boolean): HTMLLIElement {
  const name = itemName(item);
  const why = reason(item);
  const extras = extrasLine(item);
  const problem = el('p', { class: 'problem', role: 'alert' });
  const facts = el('p', { class: 'facts' });
  setFacts(facts, itemLine(item, now, where));
  if (item.lastChanged !== null) facts.title = fullDate(item.lastChanged);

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
    el('span', { class: 'name', title: item.path }, name),
    // A branch frees nothing worth showing.
    item.kind === 'branches' ? null : el('span', { class: 'size' }, size(item.bytes)),
    why ? el('p', { class: 'why' }, why) : null,
    extras ? el('p', {}, extras) : null,
    facts,
    el('div', { class: 'actions' }, item.kind === 'copies' && why ? copyButton(item, problem) : null, open),
    problem,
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
