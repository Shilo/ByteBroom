import { button, el, setText } from './dom';
import { fate } from './fates';
import type { Group } from './groups';
import { t } from './i18n';
import { icon, sign } from './icons';
import { lookSign } from './look-sign';
import type { Kind } from './model';
import { MAIN } from './press';
import { allKept, amount, emptyLine, type View } from './text';
import { tickBox } from './ticks';

/** A group in the sidebar: a box for all of it, what a delete does to it, and the way to what is in it. */
export function groupEntry(kind: Kind, open: () => void, ticked: () => void) {
  let group: Group | undefined;
  const itemsOf = () => group?.items ?? [];
  const id = `group-${kind}`;
  const said = `${id} ${id}-size`;
  const size = el('span', { class: 'size', id: `${id}-size` });
  const state = el('span', { class: 'state' });
  const notes = el('div', { class: 'notes', id: `${id}-notes` }, state, lookSign(itemsOf));
  const { label, input } = tickBox({ 'aria-labelledby': said, 'aria-describedby': notes.id }, itemsOf);
  input.addEventListener('change', ticked);
  const way = button({ class: 'way', id, 'data-page': kind, [MAIN]: '', 'aria-describedby': `${size.id} ${notes.id}` }, open, t(`groups.${kind}.name`));
  const element = el('div', { class: 'entry' }, label, way, size, icon('arrow'), notes);

  /** What `state` shows now. Drawn again only when it changes, because a scan updates it many times. */
  let now = '';

  function update(next: Group, view: View) {
    group = next;
    const empty = group.items.length === 0;
    setText(size, empty ? '' : amount(kind, group));
    const words = empty ? emptyLine(kind, view) : allKept(kind, group) ? t('list.keptAll') : '';
    if (now === `${empty} ${words}` && state.hasChildNodes()) return;
    now = `${empty} ${words}`;
    state.replaceChildren(empty ? el('span', { class: 'sign' }, words) : words ? sign('stay', '', words) : fate(kind));
  }

  return { element, way, update };
}
