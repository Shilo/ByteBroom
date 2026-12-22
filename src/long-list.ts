import { button, el } from './dom';
import { number } from './format';
import { t } from './i18n';
import { MAIN } from './press';

const FIRST = 10;

/** The lists that a person asked to see in full. They stay so when the list is drawn again. */
const full = new Set<string>();

/**
 * The biggest come first and are most of the space, so a long rest waits behind a button. Without a `key`, the list is
 * short again when it is drawn again.
 */
export function longList<T>(values: T[], row: (value: T) => HTMLElement, key?: string): Node[] {
  const all = values.length <= FIRST + 1 || (key !== undefined && full.has(key));
  const list = el('ul', {}, ...(all ? values : values.slice(0, FIRST)).map(row));
  if (all) return [list];
  const more = button({ class: 'link more' }, () => {
    if (key) full.add(key);
    const rest = values.slice(FIRST).map(row);
    list.append(...rest);
    more.remove();
    // A row in the review holds no control, and the focus must not fall to nothing.
    const next = rest[0].querySelector<HTMLElement>(`[${MAIN}]`) ?? rest[0];
    if (next === rest[0]) next.tabIndex = -1;
    next.focus();
  }, t('list.showMore', { n: number(values.length) }));
  return [list, more];
}
