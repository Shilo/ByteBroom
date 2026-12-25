import { expect, test } from 'vitest';
import {
  afterCleaning, bytesOf, covered, droppedCopies, holdCopies, keepAllowed, offered, outcomeOf, packagesInside, planOf, stillChosen, tickState, toggle,
  type Ticks,
} from './choose';
import { filterByAge, freeBytes, groupItems, looksFirst } from './groups';
import type { Cleaned, Item } from './model';

const DAY = 24 * 60 * 60 * 1000;
const NOW = 1_000 * DAY;

const item = (id: number, more: Partial<Item> = {}): Item => ({
  id,
  kind: 'copies',
  name: `item-${id}`,
  copy: null,
  project: 'tidepool',
  projectPath: 'C:\\tidepool',
  path: `C:\\copies\\${id}`,
  bytes: 10,
  count: 0,
  newFiles: 0,
  extras: [],
  lastChanged: NOW - 40 * DAY,
  projectChanged: null,
  app: null,
  keep: null,
  ...more,
});

const own = (id: number, copy: number, more: Partial<Item> = {}) =>
  item(id, { kind: 'packages', bytes: 100, path: `C:\\copies\\${copy}\\node_modules-${id}`, ...more });

/** Copy 1 with two packages, copy 2 to look at first with one, copy 10 with none, and packages of the project itself. */
const items = [
  item(1), own(11, 1), own(12, 1),
  item(2, { newFiles: 3 }), own(21, 2),
  item(10),
  item(3, { kind: 'packages', path: 'C:\\tidepool\\node_modules', bytes: 1000 }),
];
const inside = packagesInside(items);
const copies = items.filter(({ kind }) => kind === 'copies');
const packages = items.filter(({ kind }) => kind === 'packages');
const ids = (ticks: Ticks) => [...ticks].sort((a, b) => a - b);
const press = (own: Item[], ticks: Ticks, alone = false) => toggle(own, offered(own, alone, false), ticks, inside);
const state = (own: Item[], ticks: Ticks, alone = false) => tickState(own, offered(own, alone, false), covered(ticks, inside));

test('packages belong to the copy whose folder they are in, not to one with a similar name', () => {
  expect(inside.get(1)!.map(({ id }) => id)).toEqual([11, 12]);
  expect(packagesInside([item(1), own(5, 10)]).get(1)).toEqual([]);
});

test('ticking a group leaves out what needs a look first, what has to stay, and chats', () => {
  const group = [...copies, item(4, { keep: 'edits' }), item(5, { kind: 'chats' })];
  expect(ids(press(group, new Set()))).toEqual([1, 10]);
  expect(state(group, new Set([1, 10]))).toBe('all');
  expect(ids(press([copies[1]], new Set(), true))).toEqual([2]);
  expect(press([item(4, { keep: 'edits' })], new Set(), true).size).toBe(0);
});

test('a box is half-ticked when only some are ticked, and a press then ticks the rest', () => {
  expect(state(copies, new Set())).toBe('none');
  expect(state(copies, new Set([1]))).toBe('some');
  expect(ids(press(copies, new Set([1])))).toEqual([1, 10]);
  expect(press(copies, new Set([1, 2, 10])).size).toBe(0);
  // Only a copy to look at first: a press can take its tick away, never set it.
  expect(state([copies[1]], new Set([2]))).toBe('some');
  expect(press([copies[1]], new Set([2])).size).toBe(0);
  expect(press([copies[1]], new Set()).size).toBe(0);
});

test('a copy shows its packages as ticked, and gives them back when it is unticked', () => {
  const ticked = press([copies[0]], new Set(), true);
  expect(state(packages, ticked)).toBe('some');
  expect(state([packages[0]], ticked, true)).toBe('all');
  expect(press([copies[0]], ticked, true).size).toBe(0);
  // Packages that were ticked by themselves stay ticked.
  expect(ids(press([copies[0]], new Set([1, 11]), true))).toEqual([11]);
});

test('unticking packages also unticks the copy that would take them', () => {
  expect(press([packages[0]], new Set([1]), true).size).toBe(0);
  expect(ids(press([packages[0]], new Set([1, 10, 12]), true))).toEqual([10, 12]);
});

test('no byte counts twice when a copy and its packages are both ticked', () => {
  const both = planOf(items, items, new Set([1, 11, 12]), inside);
  expect(bytesOf(both.items)).toBe(210);
  expect([both.packages, both.copies].map(bytesOf)).toEqual([200, 10]);
  expect(both.along).toBe(0);
  const alone = planOf(items, items, new Set([1]), inside);
  expect(alone.items).toEqual(both.items);
  expect(alone.along).toBe(2);
});

test('a tick on a row chooses exactly the size on that row', () => {
  const inner = item(7, { path: 'C:\\copies\\1\\inner', project: 'kettle-api', projectPath: 'C:\\kettle-api' });
  const list = [...items, inner, own(71, 1, { path: 'C:\\copies\\1\\inner\\target' }), item(4), own(41, 4, { keep: 'linked' }), item(5), own(51, 5, { newFiles: 1 })];
  const nested = packagesInside(list);
  const held = holdCopies(list, nested);
  const group = groupItems(held, held, nested)[1];
  const chosen = (own: Item[]) => bytesOf(planOf(held, held, toggle(own, offered(own, false, false), new Set(), nested), nested).items);
  // Copies 1, 7, and 10 with three packages. Copies 2 and 5 need a look first, and copy 4 has to stay.
  expect([group.bytes, chosen(group.items)]).toEqual([330, 330]);
  for (const project of group.projects) expect(chosen(project.items)).toBe(project.bytes);
  // The headline still counts each byte once.
  expect(freeBytes(held)).toBe(bytesOf(held.filter((own) => own.keep === null && !looksFirst(own))));
});

test('the review counts only projects that stay as needing a new install', () => {
  expect(planOf(items, items, new Set([1]), inside).rebuild).toBe(0);
  expect(planOf(items, items, new Set([1, 3]), inside).rebuild).toBe(1);
  expect(planOf(items, items, new Set([1, 2]), inside).look.map(({ id }) => id)).toEqual([2]);
});

test('a copy stays when packages in it have to stay', () => {
  const list = [item(1), own(11, 1, { keep: 'linked' }), item(10)];
  expect(holdCopies(list, packagesInside(list)).map(({ keep }) => keep)).toEqual(['linked', 'linked', null]);
});

test('the filter unticks what it hides, and hides a copy with newer packages', () => {
  const list = [item(1), own(11, 1, { lastChanged: NOW }), item(10), item(6, { lastChanged: NOW })];
  const shown = filterByAge(list, 30, NOW, packagesInside(list));
  expect(shown.map(({ id }) => id)).toEqual([10]);
  expect(ids(keepAllowed(new Set([1, 6, 10]), shown))).toEqual([10]);
});

test('after Stop, a copy whose packages have to stay is not chosen any more', () => {
  const list = [item(1), own(11, 1), item(10)];
  const ticks = new Set([1, 10]);
  const results = [{ id: 11, freed: 0, binned: 0, keep: 'changed', left: null } as Cleaned];
  const after = afterCleaning(list, results, packagesInside(list), null);
  const held = holdCopies(after, packagesInside(after));
  expect(ids(keepAllowed(stillChosen(ticks, results, list, after), held))).toEqual([10]);
});

const result = (id: number, more: Partial<Cleaned> = {}): Cleaned => ({
  id, freed: 0, binned: 0, keep: null, left: null, ...more,
});

test('cleaned items leave the list, a copy with its packages', () => {
  expect(afterCleaning(items, [result(1)], inside, null).map(({ id }) => id)).toEqual([2, 21, 10, 3]);
});

test('what stayed shows why, except when trying again can work', () => {
  const [one, two, ten] = afterCleaning(
    copies, [result(1, { keep: 'inUse' }), result(2, { keep: 'changed' }), result(10, { keep: 'inUse', left: 'C:\\x' })], inside, null,
  );
  expect(one.keep).toBeNull();
  expect(two.keep).toBe('changed');
  expect(ten).toMatchObject({ keep: 'inUse', path: 'C:\\x' });
});

test('the outcome adds up what is free, also from a copy that stayed', () => {
  const results = [result(3, { freed: 1000 }), result(1, { freed: 200, keep: 'inUse' }), result(10, { binned: 10 })];
  const outcome = outcomeOf(items, results);
  expect(outcome).toMatchObject({ freed: 1200, binned: 10, gone: 2, stayedCount: 1, untouched: 4 });
  expect(outcome.stayed.get('inUse')).toEqual([{ item: items[0], left: null }]);
});

test('one problem in a copy and its packages shows once', () => {
  const [copy, own] = [item(1), item(2, { kind: 'packages', path: 'C:\\copies\\1\\node_modules' })];
  const both = outcomeOf([copy, own], [result(2, { keep: 'inUse' }), result(1, { keep: 'inUse' })]);
  expect(both).toMatchObject({ gone: 0, stayedCount: 1 });
  expect([...both.stayed.values()]).toEqual([[{ item: copy, left: null }]]);
  const each = outcomeOf([copy, own], [result(2, { keep: 'failed' }), result(1, { keep: 'inUse' })]);
  expect(each).toMatchObject({ gone: 0, stayedCount: 2 });
});

test('a copy in the bin is gone, also when Git still lists it', () => {
  const results = [result(10, { keep: 'refused', binned: 10 }), result(1, { keep: 'refused' })];
  expect(outcomeOf(items, results)).toMatchObject({ binned: 10, gone: 1, stayedCount: 1 });
  const ids = afterCleaning(items, results, inside, null).map(({ id }) => id);
  expect(ids).not.toContain(10);
  expect(ids).toContain(1);
});

test('while a search shows only similar names, each row is ticked by itself', () => {
  expect(offered(items, false, true)).toEqual([]);
  expect(offered([items[0]], true, true)).toEqual([items[0]]);
  expect(offered([copies[1]], true, true)).toEqual([copies[1]]);
  // A group with something ticked can still give it back, never add to it.
  expect(ids(toggle(copies, offered(copies, false, true), new Set([1]), inside))).toEqual([]);
  expect(toggle(copies, offered(copies, false, true), new Set(), inside).size).toBe(0);
});

test('a tick on a group covers only the rows that the search shows', () => {
  const found = [items[0], items[1]];
  expect(ids(press(found, new Set([3])))).toEqual([1, 3, 11]);
  // Taking it away again leaves what is hidden.
  expect(ids(press(found, new Set([1, 3, 10, 11])))).toEqual([3, 10]);
});

test('the search drops no tick, and the plan says how many it hides', () => {
  const ticks = new Set([1, 3, 10]);
  expect(keepAllowed(ticks, items)).toEqual(ticks);
  const plan = planOf(items, [items[5]], ticks, inside);
  expect(plan.items.map(({ id }) => id)).toEqual([1, 11, 12, 10, 3]);
  expect(plan.hidden).toBe(4);
  expect(planOf(items, items, ticks, inside)).toEqual({ ...plan, hidden: 0 });
  expect(planOf(items, [], ticks, inside)).toEqual({ ...plan, hidden: 5 });
});

test('packages that go with a visible copy do not count as hidden', () => {
  expect(planOf(items, [items[0]], new Set([1]), inside)).toMatchObject({ along: 2, hidden: 0 });
  expect(planOf(items, [items[0]], new Set([1, 11]), inside)).toMatchObject({ along: 1, hidden: 0 });
  // The copy is visible, but nobody chose it, so its row says nothing about them.
  expect(planOf(items, [items[0]], new Set([11]), inside).hidden).toBe(1);
  // The other way round: only the packages show, and the copy that takes them is hidden.
  expect(planOf(items, [items[1]], new Set([1]), inside)).toMatchObject({ hidden: 2 });
});

test('unticking visible packages also gives back a hidden copy', () => {
  expect(ids(press([items[1]], new Set([1, 10])))).toEqual([10]);
});

test('a copy needs a look first when packages in it do, and the review names those packages', () => {
  const list = [item(1), own(11, 1, { newFiles: 2 }), own(12, 1), item(10)];
  const within = packagesInside(list);
  const held = holdCopies(list, within);
  expect(held.map(looksFirst)).toEqual([true, true, false, false]);
  expect(held[0].lookInside).toEqual([list[1]]);
  // A tick on a group never takes such a copy along.
  expect(offered(held, false, false).map(({ id }) => id)).toEqual([12, 10]);
  const plan = planOf(held, held, new Set([1]), within);
  expect(plan.look.map(({ id }) => id)).toEqual([11]);
});

test('counts the copies that lose their tick only because their packages stay', () => {
  const before = new Set([1, 2, 3, 10]);
  expect(droppedCopies(before, press([packages[0]], before), [packages[0]], inside)).toBe(1);
  expect(droppedCopies(before, press(packages, press(packages, before)), packages, inside)).toBe(2);
  expect(droppedCopies(before, press([copies[0]], before, true), [copies[0]], inside)).toBe(0);
});

test('what a cleanup did not reach or could not take yet stays ticked', () => {
  const results = [
    result(1), result(2, { keep: 'inUse' }), result(3, { keep: 'binFull' }), result(4, { keep: 'changed' }),
    result(5, { keep: 'inUse', left: 'C:\\x' }), result(7, { keep: 'tooBig' }),
  ];
  expect(ids(stillChosen(new Set([1, 2, 3, 4, 5, 6, 7]), results, [], []))).toEqual([2, 3, 6]);
});

test('what stays ticked in the Recycle Bin gets the new number of the same thing', () => {
  const inBin = (id: number, name: string, more: Partial<Item> = {}) => item(id, { kind: 'recycled', name, path: `C:\\$Recycle.Bin\\${name}`, ...more });
  const before = [inBin(1, '$RA'), inBin(2, '$RB'), inBin(3, '$RC'), inBin(4, '$RD'), inBin(5, '$RE')];
  // B is in use, C was not reached, D is something else now, nobody chose E, and F is new.
  const now = [inBin(22, '$RB'), inBin(23, '$RC'), inBin(24, '$RD', { lastChanged: NOW }), inBin(25, '$RE'), inBin(26, '$RF')];
  const results = [result(1), result(2, { keep: 'inUse' })];
  const chosen = keepAllowed(stillChosen(new Set([1, 2, 3, 4]), results, before, now), now);
  expect(ids(chosen)).toEqual([22, 23]);
  // The same place, day, and size, but somebody has to look at it again.
  for (const more of [{ newFiles: 1, extras: ['app'] }, { name: 'photos' }, { projectPath: 'D:\\' }, { count: 2 }]) {
    const other = [inBin(22, '$RB', more), inBin(23, '$RC')];
    expect(ids(keepAllowed(stillChosen(new Set([2, 3]), results, before, other), other))).toEqual([23]);
  }
});

test('what is in the Recycle Bin after a cleanup takes the place of what was there before', () => {
  const [old, other, now] = [item(7, { kind: 'recycled' }), item(8, { kind: 'recycled' }), item(9, { kind: 'recycled' })];
  const list = [item(10), old, other];
  expect(afterCleaning(list, [result(7)], new Map(), [now]).map(({ id }) => id)).toEqual([10, 9]);
  expect(afterCleaning(list, [result(7)], new Map(), []).map(({ id }) => id)).toEqual([10]);
  // A cleanup that failed says nothing about the bin.
  expect(afterCleaning(list, [result(7)], new Map(), null).map(({ id }) => id)).toEqual([10, 8]);
});

test('no group box ticks a Git project in the Recycle Bin or what may be the only copy in Downloads', () => {
  for (const kind of ['recycled', 'downloads'] as const) {
    const own = [item(7, { kind }), item(8, { kind, newFiles: 1 })];
    expect(offered(own, false, false)).toEqual([own[0]]);
    expect(offered([own[1]], true, false)).toEqual([own[1]]);
    expect(planOf(own, own, new Set([7, 8]), new Map())).toMatchObject({ [kind]: own, look: [own[1]] });
  }
});
