import { localeName } from 'whisper-i18n';
import { el } from './dom';
import { getLocale, languages, setLanguage, t } from './i18n';

/** Windows says which language to start with, so few people need this. */
export function languageBox(): HTMLElement {
  const options = languages.map((id) => el('option', { value: id, lang: id }, localeName(id)));
  const select = el('select', { class: 'button' }, ...options);
  select.value = getLocale();
  select.addEventListener('change', async () => {
    // Every text is drawn once, so the window starts again. That also scans again.
    if (await setLanguage(select.value)) location.reload();
    else select.value = getLocale();
  });
  return el('label', { class: 'language' }, t('language'), select);
}
