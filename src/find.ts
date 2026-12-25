import { button, el } from './dom';
import { t } from './i18n';
import { icon } from './icons';

/** The search box. `changed` runs after each key. */
export function findBox(changed: () => void) {
  const input = el('input', { type: 'search', 'aria-label': t('search.label'), title: t('search.label'), placeholder: t('search.label') });
  const clear = () => {
    set('');
    input.focus();
    changed();
  };
  const cross = button({ 'aria-label': t('search.clear'), title: t('search.clear') }, clear, icon('clear'));
  const set = (text: string) => {
    input.value = text;
    cross.hidden = text === '';
  };
  set('');
  input.addEventListener('input', () => {
    set(input.value);
    changed();
  });
  input.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || input.value === '') return;
    event.preventDefault();
    clear();
  });
  const element = el('div', { class: 'search', role: 'search' }, icon('search'), input, cross);
  // The placeholder has to fit into a narrow window too.
  new ResizeObserver(() => (input.placeholder = t(element.offsetWidth < 200 ? 'search.short' : 'search.label'))).observe(element);
  // The search of the browser cannot see closed rows, because they do not exist yet.
  document.addEventListener('keydown', (event) => {
    if (event.key.toLowerCase() !== 'f' || !event.ctrlKey || event.altKey || event.shiftKey) return;
    event.preventDefault();
    if (!element.checkVisibility({ visibilityProperty: true })) return;
    input.focus();
    input.select();
  });
  const find = (text: string) => {
    set(text);
    changed();
  };
  return { element, input, clear, find, reset: () => set('') };
}
