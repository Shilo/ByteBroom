import { createWhisper } from 'whisper-i18n';
import en from './locales/en.json';

const whisper = createWhisper();
whisper.addDictionary('en', en);
await whisper.init({ fallback: 'en' });

export const { t, getLocale } = whisper;
