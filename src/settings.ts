import { localeName } from 'whisper-i18n';
import { version } from '../package.json';
import { advisers, lookAgain, SERVICES } from './advisers';
import { findUpdate, openDownload, openTerms, setKey } from './backend';
import { button, el, setText, type Child } from './dom';
import { announce } from './frame';
import { getLocale, languages, setLanguage, t } from './i18n';
import { icon } from './icons';
import type { Adviser } from './model';
import { adviserName } from './text';

const row = (what: Child, control: Child, about: Child = null) =>
  el('div', { class: 'setting' }, el('div', { class: 'text' }, what, about), control);

/**
 * What few people need, away from everything else. `newer` gets the words about a newer version, if there is one, and
 * they stand here too.
 */
export function settings(newer: (words: string) => void) {
  const options = languages.map((id) => el('option', { value: id, lang: id }, localeName(id)));
  const language = el('select', { class: 'button', id: 'language', 'aria-describedby': 'language-note' }, ...options);
  language.value = getLocale();
  language.addEventListener('change', async () => {
    // Every text is drawn once, so the window starts again. That also scans again.
    if (await setLanguage(language.value)) location.reload();
    else language.value = getLocale();
  });
  const note = el('p', { class: 'soft small', id: 'language-note' });

  const available = el('p', { class: 'newer' });
  const download = button({ class: 'button' }, openDownload, t('settings.download'), icon('out'));
  available.hidden = download.hidden = true;
  async function lookForUpdate() {
    try {
      const found = await findUpdate();
      if (found === null) return;
      setText(available, t('settings.newer', { version: found }));
      available.hidden = download.hidden = false;
      newer(available.textContent!);
    } catch (error) {
      console.error(error);
    }
  }

  const list = el(
    'div',
    { class: 'settings' },
    el('section', {}, row(el('h3', {}, el('label', { for: 'language' }, t('settings.language'))), language, note)),
    el(
      'section',
      { 'aria-labelledby': 'keys' },
      row(el('h3', { id: 'keys' }, t('settings.keys')), null, el('p', { class: 'soft small' }, t('settings.keysAbout'))),
      ...SERVICES.map(keyRow),
    ),
    el('section', {}, row(el('h3', {}, t('settings.version', { version })), download, available)),
    el('section', {}, row(el('h3', {}, t('settings.terms')), button({ class: 'button', 'aria-label': t('settings.terms') }, openTerms, t('settings.read'), icon('out')))),
  );

  return {
    list,
    lookForUpdate,
    /** Another language starts a new scan, and only one can run. */
    allowLanguage(on: boolean) {
      language.disabled = !on;
      setText(note, on ? '' : t('choose.scanning'));
    },
  };
}

/** The key for one service: a button to add it, then a form, then a button to remove it. */
function keyRow(service: Adviser): HTMLElement {
  const app = { app: adviserName(service) };
  const id = `key-${service}`;
  const element = el('div', { class: 'key' });
  const problem = el('p', { id: `${id}-problem`, class: 'problem' });

  const draw = (...children: Child[]) => {
    setText(problem, '');
    element.replaceChildren(...children.filter((child) => child !== null), problem);
  };
  const failed = (error: unknown, what: string) => {
    console.error(error);
    setText(problem, what);
    announce(what);
  };
  const change = async (key: string | null) => {
    await setKey(service, key);
    void lookAgain();
    if (key === null) empty();
    else saved();
    // Never a button. A key that is still down would press it.
    element.querySelector<HTMLElement>('.name')!.focus();
    announce(t(key === null ? 'settings.keyRemoved' : 'settings.keySaved', app));
  };
  const name = (text: string) => el('span', { class: 'name', tabindex: '-1' }, text);

  function empty() {
    draw(name(app.app), button({ class: 'button', 'aria-label': t('settings.addKeyFor', app) }, form, t('settings.addKey')));
  }
  function saved() {
    const remove = button(
      { class: 'button', 'aria-label': t('settings.removeKeyOf', app) },
      () => void change(null).catch((error) => failed(error, t('settings.keyNotRemoved'))),
      t('settings.removeKey'),
    );
    draw(name(t('settings.keySaved', app)), remove);
  }
  function form() {
    const input = el('input', { id, type: 'password', autocomplete: 'off', spellcheck: 'false' });
    const save = el('button', { class: 'button main', 'aria-label': t('settings.saveKeyOf', app) }, t('settings.saveKey'));
    const own = el('form', {}, el('label', { for: id }, app.app), input, save);
    // A held key would save again and again.
    own.addEventListener('keydown', (event) => event.repeat && event.key === 'Enter' && event.preventDefault());
    own.addEventListener('submit', (event) => {
      event.preventDefault();
      change(input.value).catch((error) => {
        failed(error, t('settings.keyNotSaved'));
        input.setAttribute('aria-invalid', 'true');
        input.setAttribute('aria-describedby', problem.id);
        input.focus();
      });
    });
    draw(own);
    input.focus();
  }

  empty();
  void advisers().then((ready) => ready.includes(service) && saved());
  return element;
}
