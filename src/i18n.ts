import { createWhisper } from 'whisper-i18n';
import { browser } from 'whisper-i18n/browser';
import en from './locales/en.json';

const whisper = createWhisper();
whisper.addDictionary('en', en);
whisper.registerLoader(import.meta.glob(['./locales/*.json', '!./locales/en.json']));
const language = browser(whisper, { persistKey: 'language' });
// Tests have no window, and must not depend on the language of the PC.
await language.init({ fallback: 'en', detect: typeof document !== 'undefined' });

export const { t, getLocale } = whisper;
export const languages = whisper.getLocales();
export const setLanguage = language.setLocale;
