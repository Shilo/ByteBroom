import { expect, test } from 'vitest';
import type { Item } from './model';
import { busyPc } from './sample';
import { search } from './search';

let nextId = 0;
const item = (name: string, more: Partial<Item> = {}): Item => ({
  id: nextId++,
  kind: 'branches',
  name,
  copy: null,
  project: 'zebra',
  projectPath: 'C:\\Work\\zebra',
  path: `C:\\Work\\zebra\\${name}`,
  bytes: 1,
  count: 0,
  newFiles: 0,
  extras: [],
  lastChanged: null,
  projectChanged: null,
  app: null,
  keep: null,
  ...more,
});

const found = (items: Item[], typed: string) => {
  const result = search(items, typed)!;
  return { similar: result.similar, names: items.filter(({ id }) => result.ids.has(id)).map(({ name }) => name) };
};
const exact = (...names: string[]) => ({ similar: false, names });
const similar = (...names: string[]) => ({ similar: true, names });
const NOTHING = similar();
/** The parts between brackets are marked. */
const marked = (items: Item[], typed: string, text: string) => {
  let shown = text;
  for (const [start, end] of search(items, typed)!.marks(text).reverse())
    shown = `${shown.slice(0, start)}[${shown.slice(start, end)}]${shown.slice(end)}`;
  return shown;
};

test('nothing typed is no search', () => {
  for (const typed of ['', '  ', '-', ' / . ']) expect(search([item('a')], typed)).toBeNull();
});

test('finds by name, project, copy, path, app, and kind', () => {
  const items = [
    item('node_modules', { kind: 'packages', project: 'tidepool', copy: 'dark-mode' }),
    item('fix-login', { kind: 'copies', app: 'codex', path: 'D:\\Elsewhere\\7f3a' }),
    item('old'),
  ];
  expect(found(items, 'tidepool')).toEqual(exact('node_modules'));
  expect(found(items, 'dark-mode')).toEqual(exact('node_modules'));
  expect(found(items, 'elsewhere')).toEqual(exact('fix-login'));
  expect(found(items, 'codex')).toEqual(exact('fix-login'));
  expect(found(items, 'packages')).toEqual(exact('node_modules'));
  expect(found(items, 'Packages and build files')).toEqual(exact('node_modules'));
  expect(found(items, 'copies')).toEqual(exact('fix-login'));
  expect(found(items, 'worktree')).toEqual(exact('fix-login'));
});

test('a kind and an app count only from the start of a word, and "and" is not a kind', () => {
  const items = [
    item('one', { kind: 'packages' }), item('two', { kind: 'copies', app: 'claude' }), item('three', { kind: 'chats' }),
    item('four'),
  ];
  for (const typed of ['age', 'and', 'laud', 'hat', 'ranch']) expect(found(items, typed)).toEqual(NOTHING);
});

test('the names of new files do not count, because the scan lists only some of them', () => {
  expect(found([item('copy', { kind: 'copies', count: 900, extras: ['invoice.pdf'] })], 'invoice')).toEqual(NOTHING);
});

test('letter case, accents, and what stands between words make no difference', () => {
  const items = [item('Café_Menü.app'), item('other')];
  for (const typed of ['cafe-menu', 'CAFÉ MENU app', 'cafe/menu\\app', 'cafe\u0301.menu'])
    expect(found(items, typed)).toEqual(exact('Café_Menü.app'));
  expect(found([item('x', { path: 'C:\\My Work\\x' })], '"C:\\My Work\\x"')).toEqual(exact('x'));
});

test('all words have to match, in any order and each in any place', () => {
  const items = [item('login', { project: 'tidepool' }), item('login', { project: 'mossgarden' })];
  expect([...search(items, 'login tide')!.ids]).toEqual([items[0].id]);
  expect([...search(items, 'moss LOG')!.ids]).toEqual([items[1].id]);
  expect(found(items, 'login kettle')).toEqual(NOTHING);
});

test('similar names show only when no row has the words as typed', () => {
  expect(found([item('tidepool'), item('tidpool')], 'tidpool')).toEqual(exact('tidpool'));
  expect(found([item('tidepool'), item('other')], 'tidpool')).toEqual(similar('tidepool'));
});

test.each([
  ['tidpool', 'tidepool'], ['tidepoool', 'tidepool'], ['itdepool', 'tidepool'], ['tidewool', 'tidepool'],
  ['tagret', 'target'], ['ndoe', 'node_modules'], ['kettel-api', 'kettle-api'], ['quite-metronone', 'quiet-metronome'],
  ['nodemodules', 'node_modules'], ['nodemod', 'node_modules'], ['node-pool', 'nodepool'],
  ['nm', 'node_modules'], ['nm', 'packages/web/node_modules'], ['kapi', 'kettle-api'], ['faf', 'fox-and-ferry'],
  ['lp', 'login-page-12'], ['lp12', 'login-page-12'], ['darkmdoe', 'agent/dark-mode-3'],
])('"%s" is similar to "%s"', (typed, name) => {
  expect(found([item(name), item('unrelated')], typed)).toEqual(similar(name));
});

test.each([
  // Letters scattered over the name.
  ['tdp', 'tidepool'], ['npk', 'packages/web/node_modules'], ['lop', 'login-page'],
  // Words left out.
  ['ff', 'fox-and-ferry'], ['pnm', 'packages/web/node_modules'],
  // Another number is another thing.
  ['login-page-8', 'login-page-7'], ['login-page-13', 'login-page-12'], ['loginpage1', 'login-page-12'], ['lp1', 'login-page-12'],
  // Short words and other words.
  ['tan', 'tin'], ['tiny', 'tin-robot'], ['mode', 'more'], ['model', 'dark-mode'], ['fery', 'ferry'], ['pastry', 'pantry'], ['kettle', 'nettle'], ['guild', 'build'],
])('"%s" is not similar to "%s"', (typed, name) => {
  expect(found([item(name)], typed)).toEqual(NOTHING);
});

test('a path, an app, and a kind are never only similar', () => {
  const items = [item('one', { kind: 'packages', app: 'claude', path: 'C:\\Users\\sam\\AppData\\one' })];
  for (const typed of ['pakcages', 'cluade', 'usres', 'apdpata']) expect(found(items, typed)).toEqual(NOTHING);
  expect(found([item('tidepool', { path: 'C:\\Users\\sam' })], 'tidpool users')).toEqual(similar('tidepool'));
});

test('says which parts match', () => {
  const items = [item('kettle-api'), item('Café-menu'), item('login-page-7')];
  expect(marked(items, 'api ket', 'kettle-api')).toBe('[ket]tle-[api]');
  expect(marked(items, 'cafe', 'Mon Cafe\u0301-menu')).toBe('Mon [Cafe\u0301]-menu');
  expect(marked(items, 'menu', '😀 Café-menu')).toBe('😀 Café-[menu]');
  expect(marked(items, 'login ogin', 'login login')).toBe('[login] [login]');
  expect(marked(items, 'kapi', 'kettle-api')).toBe('[k]ettle-[api]');
  expect(marked(items, 'kettel', 'web/kettle-api')).toBe('web/[kettle]-api');
  expect(marked(items, 'loginpa', 'login-page-7')).toBe('[login-pa]ge-7');
  expect(marked(items, 'kapi', 'zebra')).toBe('zebra');
});

test('names the path when only the path has a word', () => {
  const row = item('dist', { path: 'D:\\Copies\\ab\\dist', projectPath: 'C:\\Archive\\zebra' });
  const paths = (typed: string) => search([row], typed)!.paths(row);
  expect(paths('dist')).toEqual([]);
  expect(paths('copies dist')).toEqual(['D:\\Copies\\ab\\dist']);
  expect(paths('archive')).toEqual(['C:\\Archive\\zebra']);
  expect(paths('archive ab')).toEqual(['D:\\Copies\\ab\\dist', 'C:\\Archive\\zebra']);
});

test('a path with a slash at the end finds what is in that folder and nothing else', () => {
  const inside = [item('app', { path: 'C:\\My Work\\app' }), item('target', { path: 'c:\\my work\\APP\\target' })];
  const items = [
    ...inside,
    item('target', { path: 'C:\\My Work\\app-2\\target' }),
    item('work', { path: 'D:\\my\\work\\app', projectPath: 'C:\\My Work\\app' }),
    // It was there, and now it is in the bin.
    item('old', { kind: 'recycled', path: 'C:\\$Recycle.Bin\\S-1\\$R1', projectPath: 'C:\\My Work\\app' }),
  ];
  const ids = (typed: string) => [...search(items, typed)!.ids];
  expect(ids('C:\\My Work\\app\\')).toEqual(inside.map(({ id }) => id));
  expect(ids('"c:\\my work\\app\\"')).toEqual(inside.map(({ id }) => id));
  expect(ids('C:\\')).toHaveLength(3);
  expect(search(items, 'C:\\Nowhere\\')).toMatchObject({ similar: false, ids: new Set() });
  const found = search(items, 'C:\\My Work\\app\\')!;
  expect(found.paths(inside[1])).toEqual([inside[1].path]);
  expect(found.marks(inside[1].path)).toEqual([[0, 15]]);
});

test('everyday words that are nowhere on a busy PC find nothing', () => {
  const items = busyPc();
  const words = `about apple banana bicycle birthday bottle breakfast bridge butter camera candle carpet castle chicken
    coffee computer dance doctor dragon elephant engine family finger flower forest friend guitar hammer holiday hospital
    husband island jacket journey kitchen ladder library machine market mirror money monkey mountain museum music number
    office orange painting paper-boat parent pencil people picture pillow planet pocket police potato queen question rabbit
    railway river school shadow shoulder silver sister soldier spider spring station strawberry street student summer
    sunday teacher theater thunder ticket tomato tractor travel umbrella vacation village violin water wedding window
    winter woman wonder yellow xyzzy qwerty asdf zz`.split(/\s+/);
  expect(words.filter((word) => search(items, word)!.ids.size > 0)).toEqual([]);
});

test('similar names on a busy PC stay with their project', () => {
  const items = busyPc();
  for (const [typed, project] of [['tidpool', 'tidepool'], ['kapi', 'kettle-api'], ['mossgraden', 'mossgarden']]) {
    const { ids, similar } = search(items, typed)!;
    expect(similar).toBe(true);
    expect(ids).toEqual(new Set(items.filter((own) => own.project === project || own.name.startsWith(project)).map(({ id }) => id)));
  }
});
