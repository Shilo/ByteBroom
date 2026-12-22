import { looksFirst } from './groups';
import type { Cleaned, Item, Keep } from './model';

/** The packages inside each copy, by the number of the copy. They go when it goes. */
export type Inside = ReadonlyMap<number, Item[]>;
/** What a person ticked. The packages that go along with a copy are only in `covered`. */
export type Ticks = ReadonlySet<number>;

const isInside = (item: Item, copy: Item) => item.path.startsWith(`${copy.path}\\`);

export function packagesInside(items: Item[]): Inside {
  const packages = items.filter((item) => item.kind === 'packages');
  return new Map(
    items
      .filter((item) => item.kind === 'copies')
      .map((copy) => [copy.id, packages.filter((item) => isInside(item, copy))]),
  );
}

/** A copy goes whole or not at all, so it also stays when packages in it have to. */
export const holdCopies = (items: Item[], inside: Inside): Item[] =>
  items.map((item) => {
    const held = item.keep === null && inside.get(item.id)?.find(({ keep }) => keep !== null);
    return held ? { ...item, keep: held.keep } : item;
  });

const canTick = (item: Item) => item.keep === null && item.kind !== 'chats';

/**
 * What one tick adds. Copies to look at first are ticked one by one only, and so is everything while a search shows
 * `similar` names, because a similar name can be the wrong one.
 */
export const offered = (items: Item[], alone: boolean, similar: boolean) =>
  items.filter((item) => canTick(item) && (alone || (!similar && !looksFirst(item))));

export function covered(ticks: Ticks, inside: Inside): Ticks {
  const all = new Set(ticks);
  for (const id of ticks) for (const { id: own } of inside.get(id) ?? []) all.add(own);
  return all;
}

export type TickState = 'none' | 'some' | 'all';

export function tickState(items: Item[], offer: Item[], all: Ticks): TickState {
  if (offer.length > 0 && offer.every(({ id }) => all.has(id))) return 'all';
  return items.some(({ id }) => all.has(id)) ? 'some' : 'none';
}

export function toggle(items: Item[], offer: Item[], ticks: Ticks, inside: Inside): Ticks {
  const next = new Set(ticks);
  const state = tickState(items, offer, covered(ticks, inside));
  if (state !== 'all' && offer.length > 0) {
    for (const { id } of offer) next.add(id);
    return next;
  }
  const off = new Set(items.map(({ id }) => id));
  for (const id of off) next.delete(id);
  // A copy cannot go without its packages.
  for (const id of ticks) if (inside.get(id)?.some((item) => off.has(item.id))) next.delete(id);
  return next;
}

/** `allowed` is what the age filter leaves, never what a search shows. */
export const keepAllowed = (ticks: Ticks, allowed: Item[]): Ticks =>
  new Set(allowed.filter(({ id }) => ticks.has(id)).map(({ id }) => id));

export const bytesOf = (items: Item[]) => items.reduce((sum, item) => sum + item.bytes, 0);

/** What happens to the chosen items. Every item is in one list only, so no byte counts twice. */
export interface Plan {
  items: Item[];
  packages: Item[];
  copies: Item[];
  temp: Item[];
  branches: Item[];
  /** Chosen copies with files that may exist nowhere else. */
  look: Item[];
  /** Projects that stay and lose packages. */
  rebuild: number;
  /** Packages that go only because their copy goes. */
  along: number;
  /** Chosen items that the search hides. The row of a copy names its packages, so they do not count while it shows. */
  hidden: number;
}

/** `allowed` is everything that may go, also what a search hides. `shown` is what the search leaves of it. */
export function planOf(allowed: Item[], shown: Item[], ticks: Ticks, inside: Inside): Plan {
  const all = covered(ticks, inside);
  const visible = covered(new Set(shown.filter(({ id }) => all.has(id)).map(({ id }) => id)), inside);
  const items = allowed.filter(({ id }) => all.has(id));
  const of = (kind: Item['kind']) => items.filter((item) => item.kind === kind).sort((a, b) => b.bytes - a.bytes);
  const [packages, copies] = [of('packages'), of('copies')];
  const leaving = new Set(copies.flatMap(({ id }) => inside.get(id) ?? []).map(({ id }) => id));
  const staying = packages.filter(({ id }) => !leaving.has(id));
  return {
    items,
    packages,
    copies,
    temp: of('temp'),
    branches: of('branches'),
    look: copies.filter(looksFirst),
    rebuild: new Set(staying.map((item) => item.projectPath || item.project)).size,
    along: packages.filter(({ id }) => !ticks.has(id)).length,
    hidden: items.filter(({ id }) => !visible.has(id)).length,
  };
}

/** Closing a program or emptying the bin solves these, so the item can be ticked again. */
const PASSING: Keep[] = ['inUse', 'binFull'];

/** The copy is in the bin, but Git could not forget it. */
const stillListed = ({ keep, binned }: Cleaned) => keep === 'refused' && binned > 0;
const isGone = (result: Cleaned) => result.keep === null || stillListed(result);

/** The list after a cleanup, without a new scan. */
export function afterCleaning(items: Item[], results: Cleaned[], inside: Inside): Item[] {
  const byId = new Map(results.map((result) => [result.id, result]));
  const gone = new Set(results.filter(isGone).map(({ id }) => id));
  const leftovers = covered(gone, inside);
  return items
    .filter(({ id }) => !leftovers.has(id))
    .map((item) => {
      const result = byId.get(item.id);
      if (!result || (!result.left && PASSING.includes(result.keep!))) return item;
      return { ...item, keep: result.keep, path: result.left ?? item.path };
    });
}

export interface Outcome {
  freed: number;
  binned: number;
  gone: number;
  /** What stayed, by reason. */
  stayed: Map<Keep, { item: Item; left: string | null }[]>;
  stayedCount: number;
  /** Copies in the bin that Git still lists. */
  stillListed: number;
  /** Chosen, but not reached before the cleanup ended. */
  untouched: number;
}

export function outcomeOf(chosen: Item[], results: Cleaned[]): Outcome {
  const byId = new Map(chosen.map((item) => [item.id, item]));
  const stayed: Outcome['stayed'] = new Map();
  const kept = results.filter((result) => !isGone(result)).map((result) => ({ ...result, item: byId.get(result.id)! }));
  const keptCopies = kept.filter(({ item }) => item.kind === 'copies');
  let [freed, binned, stayedCount] = [0, 0, 0];
  for (const result of results) {
    // A copy that stays can still have lost its packages.
    freed += result.freed;
    binned += result.binned;
  }
  for (const { item, keep, left } of kept) {
    // One open file keeps the packages and the copy around them. That is one problem, so it shows once.
    if (keptCopies.some((copy) => copy.keep === keep && isInside(item, copy.item))) continue;
    stayedCount++;
    stayed.set(keep!, [...(stayed.get(keep!) ?? []), { item, left }]);
  }
  return {
    freed,
    binned,
    stayed,
    stayedCount,
    stillListed: results.filter(stillListed).length,
    gone: results.length - kept.length,
    untouched: chosen.length - results.length,
  };
}
