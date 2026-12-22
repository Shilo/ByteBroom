import { expect, test } from 'vitest';
import { packagesInside, planOf } from './choose';
import type { Item } from './model';
import { chooseAgain, currentTicks, leaveOut, limitTicks } from './ticks';

const item = (id: number, more: Partial<Item> = {}): Item => ({
  id,
  kind: 'copies',
  name: `item-${id}`,
  copy: null,
  project: 'tidepool',
  projectPath: 'C:\\tidepool',
  path: `C:\\copies\\${id}`,
  bytes: 1,
  count: 0,
  newFiles: 0,
  extras: [],
  lastChanged: 0,
  projectChanged: null,
  app: null,
  keep: null,
  ...more,
});

test('a copy that a person keeps also keeps its packages', () => {
  const copy = item(1);
  const packages = item(2, { kind: 'packages', path: 'C:\\copies\\1\\node_modules' });
  const other = item(3);
  const all = [copy, packages, other];
  const inside = packagesInside(all);
  const left = () => planOf(all, all, currentTicks(), inside).items.map(({ id }) => id);
  limitTicks(all, inside, true);
  chooseAgain(new Set([1, 2, 3]));
  expect(left().sort()).toEqual([1, 2, 3]);
  leaveOut([copy]);
  expect(left()).toEqual([3]);

  // A copy cannot go without its packages.
  chooseAgain(new Set([1, 2, 3]));
  leaveOut([packages]);
  expect(left()).toEqual([3]);
});
