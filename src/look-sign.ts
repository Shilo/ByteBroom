import { el, setText } from './dom';
import { plural, size } from './format';
import { bytesWithPackages, looksFirst, type Listed } from './groups';
import { t } from './i18n';
import { sign } from './icons';
import { leftOut, onSync, packagesOf } from './ticks';

/** How many of these need a look first. Once the rest is ticked, how many of them that left out. */
export function lookSign(itemsOf: () => Listed[], withSize = false): HTMLElement {
  const text = el('span');
  const element = sign('warning', 'look', text);
  return onSync(element, () => {
    const items = itemsOf().filter(looksFirst);
    const left = leftOut(itemsOf());
    const count = plural((left ?? items).length);
    element.hidden = count.count === 0;
    if (left) setText(text, t('list.leftOut', count));
    else if (withSize) {
      const bytes = bytesWithPackages(items, new Map(items.map((item) => [item.id, packagesOf(item)])));
      setText(text, t('list.lookSize', { ...count, size: size(bytes) }));
    } else setText(text, t('list.lookCount', count));
  });
}
