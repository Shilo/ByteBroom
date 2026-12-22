import { el, setText } from './dom';
import { roundSize } from './format';
import type { MinDays } from './groups';
import { t } from './i18n';

/** The safest comes first. */
export const AGES: MinDays[] = [30, 7, 0];

/** How old something has to be, each choice with what it would free. */
export function ageFilter(change: (days: MinDays) => void) {
  const choices = AGES.map((days) => {
    const radio = el('input', { type: 'radio', name: 'age', value: String(days) });
    radio.checked = days === AGES[0];
    radio.addEventListener('change', () => change(days));
    const size = el('span', { class: 'size' });
    const label = el('label', { class: 'age' }, radio, el('span', {}, days === 0 ? t('filter.any') : t('filter.days', { days })), size);
    return { days, radio, size, label };
  });
  return {
    element: el('fieldset', { class: 'ages', 'aria-label': t('filter.label') }, ...choices.map(({ label }) => label)),
    /** `free` in the order of `AGES`. */
    update: (free: number[]) => choices.forEach(({ size }, index) => setText(size, roundSize(free[index]))),
    pick(days: MinDays) {
      const { radio } = choices.find((choice) => choice.days === days)!;
      radio.checked = true;
      change(days);
    },
  };
}
