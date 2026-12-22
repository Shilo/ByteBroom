import { button, el } from './dom';
import { t } from './i18n';
import { icon } from './icons';

/** The search box. `changed` runs after each key. */
export function findBox(changed: () => void) {
  const input = el('input', { type: 'search', 'aria-label': t('search.label'), placeholder: t('search.label') });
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
    if (event.key !== 'Escape') return;
    event.preventDefault();
    clear();
  });
  const element = el('div', { class: 'search', role: 'search' }, icon('search'), input, cross);
  // The search of the browser cannot see closed groups, because their rows do not exist yet.
  document.addEventListener('keydown', (event) => {
    if (event.key.toLowerCase() !== 'f' || !event.ctrlKey || event.altKey || event.shiftKey || !element.checkVisibility()) return;
    event.preventDefault();
    input.focus();
    input.select();
  });
  return { element, input, clear, reset: () => set('') };
}
