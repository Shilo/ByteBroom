import { afterEach, expect, test } from 'vitest';
import { getLocale, languages, setLanguage, t } from './i18n';
import type { Item } from './model';
import { search } from './search';

afterEach(() => setLanguage('en'));

const copy = { id: 1, kind: 'copies', name: 'x', copy: null, project: 'y', projectPath: 'C:\\y', path: 'C:\\y', app: null } as Item;

test('a test starts in English, whatever the language of the PC', () => {
  expect(getLocale()).toBe('en');
});

test('every language can be chosen', async () => {
  expect(languages).toHaveLength(10);
  for (const id of languages) expect(await setLanguage(id), id).toBe(true);
});

test('the search knows the name of a group in every language, and "worktree" in all of them', async () => {
  for (const id of languages) {
    await setLanguage(id);
    for (const typed of [t('groups.copies.name'), 'worktree']) expect(search([copy], typed)?.ids.size, `${id}: ${typed}`).toBe(1);
  }
  await setLanguage('ja');
  expect(search([copy], 'コピー')?.ids.size).toBe(1);
  await setLanguage('zh-Hans');
  expect(search([copy], '副本')?.ids.size).toBe(1);
});
