import { createWhisper } from 'whisper-i18n';
import en from '../../../src/locales/en.json';

const whisper = createWhisper();
whisper.addDictionary('en', en);
whisper.registerLoader(import.meta.glob(['../../../src/locales/*.json', '!../../../src/locales/en.json']));

export const { t, getLocale } = whisper;
export const languages = whisper.getLocales();

const initial = new URL(location.href);
const embedded = document.documentElement.hasAttribute('data-window-demo');
if (embedded) {
  const locale = initial.searchParams.get('lang');
  if (locale && languages.includes(locale)) await whisper.setLocale(locale);
  paint(initial.searchParams.get('theme'));
}

function paint(theme: unknown) {
  document.documentElement.lang = getLocale();
  document.documentElement.style.colorScheme = theme === 'light' || theme === 'dark' ? theme : 'light dark';
}

// Settings changes only this preview's URL. Its existing reload then redraws every app string.
export async function setLanguage(locale: string) {
  if (!languages.includes(locale) || locale === getLocale()) return false;
  const next = new URL(location.href);
  next.searchParams.set('lang', locale);
  history.replaceState(null, '', next);
  return true;
}

addEventListener('message', (event) => {
  if (!embedded || event.source !== parent || event.origin !== location.origin) return;
  if (event.data?.type !== 'bytebroom-site:appearance') return;
  paint(event.data.theme);
  const next = new URL(location.href);
  if (event.data.theme === 'light' || event.data.theme === 'dark') next.searchParams.set('theme', event.data.theme);
  if (languages.includes(event.data.locale) && event.data.locale !== getLocale()) {
    next.searchParams.set('lang', event.data.locale);
    location.replace(next);
  } else if (next.href !== location.href) {
    history.replaceState(null, '', next);
  }
});
