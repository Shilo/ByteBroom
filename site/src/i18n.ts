import { createWhisper, type WhisperKeys } from 'whisper-i18n';
import { browser } from 'whisper-i18n/browser';
import type appEnglish from '../../src/locales/en.json';
import english from '../locales/en.json';
import { facts } from './facts';

const site = createWhisper<typeof english>();
site.addDictionary('en', english);
site.registerLoader(import.meta.glob(['../locales/*.json', '!../locales/en.json']));
const language = browser(site, { persistKey: 'bytebroom-site-language' });

/** The app's own words, so that the page and the app say the same. */
const window = createWhisper<typeof appEnglish>();
window.registerLoader(import.meta.glob('../../src/locales/*.json'));

export type Key = WhisperKeys<typeof english>;
export type AppKey = WhisperKeys<typeof appEnglish>;

const listeners = new Set<() => void>();

/** Both files arrive before anything changes, so no text is ever in two languages. */
async function follow() {
  await window.setLocale(site.getLocale());
  for (const listener of listeners) listener();
}

export async function start() {
  // A slow network must not keep the page empty.
  const ready = language.init({ fallback: 'en' }).then(follow);
  await Promise.race([ready, new Promise((done) => setTimeout(done, 1500))]);
}

export const getLocale = site.getLocale;
export const languages = site.getLocales();
/** `undefined` while the page follows the browser. */
export const chosenLanguage = language.getChoice;

export async function setLanguage(id: string | undefined) {
  if (id === undefined) await language.resetLocale();
  else if (!(await language.setLocale(id))) return;
  await follow();
}

/** Runs after every change of the language. */
export const onLanguage = (listener: () => void) => void listeners.add(listener);

/** A text of the site. The measured sizes are always there for it. */
export const t: typeof site.t = (key, more) => site.t(key, { ...facts(site.getLocale()), ...more });

/** A text of the app: `app('keep.edits')`. */
export const app = (key: AppKey, more?: Record<string, unknown>) => window.t(key, more);
