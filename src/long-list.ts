import { button, el } from './dom';
import { number } from './format';
import { t } from './i18n';

const FIRST = 10;

/** The biggest come first and are most of the space, so a long rest waits behind a button. */
export function longList<T>(values: T[], row: (value: T, index: number) => HTMLElement): Node[] {
  const list = el('ul', {}, ...values.slice(0, FIRST).map(row));
  if (values.length <= FIRST) return [list];
  const more = button({ class: 'link more' }, () => {
    const rest = values.slice(FIRST).map((value, index) => row(value, FIRST + index));
    list.append(...rest);
    more.remove();
    rest[0].querySelector<HTMLElement>('.tick:not([hidden]) > input, button')?.focus();
  }, t('list.showMore', { n: number(values.length) }));
  return [list, more];
}
