import { expect, test } from 'vitest';
import { packagesInside, planOf } from './choose';
import type { Item } from './model';
import { chooseAgain, currentTicks, leaveOut, leftOut, limitTicks, showItems } from './ticks';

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

test('a ticked group says what it did not include', () => {
  const plain = item(1);
  const look = item(2, { newFiles: 3 });
  const stays = item(3, { keep: 'busy' });
  const all = [plain, look, stays];
  limitTicks(all, new Map(), true);
  showItems(all, false);
  chooseAgain(new Set());
  expect(leftOut(all)).toBeNull();
  chooseAgain(new Set([1]));
  expect(leftOut(all)).toEqual([look]);
  // Ticked by hand, it is not left out any more.
  chooseAgain(new Set([1, 2]));
  expect(leftOut(all)).toEqual([]);
  // Nothing in it goes without a look, so there is no tick to explain.
  chooseAgain(new Set());
  expect(leftOut([look, stays])).toBeNull();
});
