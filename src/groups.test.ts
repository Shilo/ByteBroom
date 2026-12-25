import { expect, test } from 'vitest';
import { filterByAge, freeBytes, groupItems, isOnDrive, KINDS, sameNames } from './groups';
import type { Item } from './model';

const DAY = 24 * 60 * 60 * 1000;
const NOW = 1_000 * DAY;

const item = (more: Partial<Item>): Item => ({
  id: 0,
  kind: 'copies',
  name: 'copy',
  copy: null,
  project: 'tidepool',
  projectPath: 'C:\\Projects\\tidepool',
  path: 'C:\\Projects\\tidepool\\copy',
  bytes: 10,
  count: 0,
  newFiles: 0,
  extras: [],
  lastChanged: NOW,
  projectChanged: null,
  app: null,
  keep: null,
  ...more,
});

test('groups always come in the same order, also when empty', () => {
  expect(groupItems([]).map((group) => group.kind)).toEqual(KINDS);
  expect(groupItems([item({ kind: 'chats' })]).map((group) => group.items.length)).toEqual([0, 0, 0, 0, 0, 0, 0, 1]);
});

test('an item that has to stay is counted but never as free space', () => {
  const copies = groupItems([item({ bytes: 5 }), item({ bytes: 900, keep: 'edits' })])[1];
  expect(copies).toMatchObject({ free: 5, freeCount: 1, keptCount: 1 });
});

test('a copy to look at first counts apart, and comes before what has to stay', () => {
  const copies = groupItems([
    item({ bytes: 900, keep: 'edits', newFiles: 2, name: 'stays' }),
    item({ bytes: 70, newFiles: 1, name: 'look' }),
    item({ bytes: 5, name: 'free' }),
  ])[1];
  expect(copies).toMatchObject({ free: 5, freeCount: 1, lookCount: 1, keptCount: 1 });
  expect(copies.projects[0].items.map(({ name }) => name)).toEqual(['free', 'look', 'stays']);
});

test('projects are sorted by what they would free, and items with kept ones last', () => {
  const copies = groupItems([
    item({ project: 'kept', projectPath: 'k', bytes: 999, keep: 'busy' }),
    item({ project: 'small', projectPath: 's', bytes: 1 }),
    item({ project: 'big', projectPath: 'b', bytes: 50, name: 'less' }),
    item({ project: 'big', projectPath: 'b', bytes: 800, name: 'stays', keep: 'locked' }),
    item({ project: 'big', projectPath: 'b', bytes: 60, name: 'more' }),
  ])[1];
  expect(copies.projects.map((project) => project.name)).toEqual(['big', 'small', 'kept']);
  expect(copies.projects[0].items.map(({ name }) => name)).toEqual(['more', 'less', 'stays']);
});

test('two projects with the same name stay apart and show where they are', () => {
  const { projects } = groupItems([
    item({ projectPath: 'C:\\a' }),
    item({ projectPath: 'D:\\a' }),
    item({ project: 'other', projectPath: 'C:\\b' }),
  ])[1];
  expect(projects.map(({ where }) => where).sort()).toEqual(['C:\\a', 'D:\\a', null]);
});

test('only rows with the same name need their folder', () => {
  const [a, b, c] = [item({ path: 'a' }), item({ path: 'b' }), item({ name: 'other' })];
  expect([...sameNames([a, b, c])]).toEqual([a, b]);
  expect(sameNames([item({ copy: 'one' }), item({ copy: 'two' })]).size).toBe(0);
});

test('the age filter leaves out items whose age is not known', () => {
  const items = [0, 8, 31].map((age) => item({ lastChanged: NOW - age * DAY })).concat(item({ lastChanged: null }));
  expect([0, 7, 30].map((days) => filterByAge(items, days as 0 | 7 | 30, NOW, new Map()).length)).toEqual([4, 2, 1]);
});

test('downloads of tools show at every age', () => {
  const cache = item({ kind: 'caches' });
  expect(filterByAge([cache, item({})], 30, NOW, new Map())).toEqual([cache]);
});

test('packages are as new as the project they are in', () => {
  const old = { kind: 'packages', lastChanged: NOW - 90 * DAY } as const;
  const items = [item({ ...old, projectChanged: NOW - DAY }), item({ ...old, projectChanged: NOW - 60 * DAY })];
  expect(filterByAge(items, 30, NOW, new Map())).toEqual([items[1]]);
  expect(filterByAge(items, 0, NOW, new Map())).toEqual(items);
});

test('a project keeps its place when the search hides the one with the same name', () => {
  const [a, b] = [item({ projectPath: 'C:\\a' }), item({ projectPath: 'D:\\a' })];
  expect(groupItems([a], [a, b])[1].projects.map(({ where }) => where)).toEqual(['C:\\a']);
  expect(groupItems([a], [a, { ...b, kind: 'temp' }])[1].projects[0].where).toBeNull();
});

test('copies are sorted by the size with their packages', () => {
  const [big, small] = [item({ id: 1, bytes: 50, name: 'big' }), item({ id: 2, bytes: 5, name: 'small', project: 'p', projectPath: 'p' })];
  const packages = item({ kind: 'packages', bytes: 100 });
  const [, copies] = groupItems([big, small], [big, small], new Map([[1, []], [2, [packages]]]));
  expect(copies).toMatchObject({ free: 55, bytes: 155 });
  expect(copies.projects.map(({ name }) => name)).toEqual(['p', 'tidepool']);
  const [, one] = groupItems([big, { ...small, project: big.project, projectPath: big.projectPath }], undefined, new Map([[2, [packages]]]));
  expect(one.projects[0].items.map(({ name }) => name)).toEqual(['small', 'big']);
});

test('chats, private things, what has to stay, and what needs a look first are not free', () => {
  const others = [{ keep: 'edits' }, { newFiles: 1 }, { kind: 'chats' }, { kind: 'recycled' }, { kind: 'downloads' }, { kind: 'caches' }] as const;
  expect(freeBytes([item({ bytes: 5 }), ...others.map(item)])).toBe(5);
});

test('a drive has only what lies on it, however its letter is written', () => {
  const items = ['C:\\a', 'c:\\b', 'D:\\C:\\c', 'CC:\\d'].map((path) => item({ path }));
  expect(items.filter((own) => isOnDrive(own, 'C:')).map(({ path }) => path)).toEqual(['C:\\a', 'c:\\b']);
});

test('Downloads has a heading for each group that the core knows', () => {
  const downloads = ['installers', 'archives', 'other'].map((project, index) =>
    item({ kind: 'downloads', project, projectPath: '', bytes: 30 - index }));
  const names = groupItems(downloads).find(({ kind }) => kind === 'downloads')!.projects.map(({ name }) => name);
  expect(names).toEqual(['Installers and programs', 'Archives', 'Other files and folders']);
});

test('what an unknown program left in Temp has a heading', () => {
  const [, , temp] = groupItems([item({ kind: 'temp', project: '', projectPath: '', newFiles: 1 })]);
  expect(temp.projects.map(({ name }) => name)).toEqual(['Made by an unknown program']);
});

test('a project with something big to look at first is not hidden at the end', () => {
  const small = item({ project: 'small', projectPath: 's', bytes: 5 });
  const big = item({ project: 'big', projectPath: 'b', bytes: 900, newFiles: 1 });
  const [packages] = groupItems([small, big].map((own) => ({ ...own, kind: 'packages' as const })));
  expect(packages.projects.map(({ name }) => name)).toEqual(['big', 'small']);
  expect(packages).toMatchObject({ bytes: 5, lookBytes: 900 });
});
