import { expect, test } from 'vitest';
import en from './locales/en.json';
import type { Item, Spot } from './model';
import { canGo, elsewhere } from './space-model';

const spot = (path: string, bytes = 0): Spot => ({ name: '', path, bytes, parts: [], hint: null });

const item = (path: string, bytes: number, more: Partial<Item> = {}): Item => ({
  id: 0,
  kind: 'packages',
  name: '',
  copy: null,
  project: '',
  projectPath: '',
  path,
  bytes,
  count: 0,
  newFiles: 0,
  extras: [],
  lastChanged: Date.now(),
  projectChanged: null,
  app: null,
  keep: null,
  ...more,
});

test('a place counts only what is in it and could go with one tick', () => {
  const items = [
    item('C:\\Projects\\app\\node_modules', 1),
    item('c:\\projects\\APP\\target', 2),
    item('C:\\Projects\\app', 4, { kind: 'copies' }),
    // Another project whose name only starts the same.
    item('C:\\Projects\\app-2\\target', 1000),
    item('C:\\Projects\\app\\kept', 1000, { keep: 'busy' }),
    item('C:\\Projects\\app\\look', 1000, { newFiles: 1 }),
    item('C:\\Projects\\app\\chats', 1000, { kind: 'chats' }),
    item('C:\\$Recycle.Bin\\S-1\\$R1', 1000, { kind: 'recycled' }),
  ];
  expect(canGo(spot('C:\\Projects\\app'), items)).toBe(7);
  expect(canGo(spot('C:\\'), items)).toBe(1007);
  expect(canGo(spot('D:\\'), items)).toBe(0);
});

test('the rest is never less than nothing', () => {
  expect(elsewhere([spot('a', 3), spot('b', 4)], 10)).toBe(3);
  expect(elsewhere([spot('a', 11)], 10)).toBe(0);
});

test('no words about big disks lead to losing them', () => {
  const { docker, linux, android } = en.space.hints;
  for (const hint of [docker, linux]) expect(hint).toContain('Never delete it yourself.');
  for (const hint of [docker, linux, android]) expect(hint).not.toMatch(/purge|prune|unregister|sparse|sync|reset/i);
});
