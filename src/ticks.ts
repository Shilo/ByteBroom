import { covered, droppedCopies, keepAllowed, offered, tickState, toggle, type Inside, type Ticks } from './choose';
import { el } from './dom';
import type { Item } from './model';

let ticks: Ticks = new Set();
/** With the packages that go along. Kept, because each box in the window asks for it. */
let all: Ticks = ticks;
let inside: Inside = new Map();
/** What the age filter and the search leave, as it is now. */
let shown: ReadonlyMap<number, Item> = new Map();
let similar = false;
export let enabled = false;
let changed: (copies: number) => void = () => {};

function setTicks(next: Ticks) {
  ticks = next;
  all = covered(ticks, inside);
}

const syncs = new WeakMap<Element, () => void>();

/**
 * `itemsOf` is asked again each time, because a group grows during a scan. A box covers only what is shown, so a row
 * that the window did not draw again can never tick something else.
 */
export function tickBox(attributes: Record<string, string>, itemsOf: () => Item[], alone = false) {
  const current = () => itemsOf().flatMap(({ id }) => shown.get(id) ?? []);
  const input = el('input', { type: 'checkbox', ...attributes });
  const label = el('label', { class: 'tick' }, input);
  const sync = () => {
    const items = current();
    const offer = offered(items, alone, similar);
    const state = tickState(items, offer, all);
    label.hidden = !enabled || (offer.length === 0 && state === 'none');
    input.checked = state === 'all';
    input.indeterminate = state === 'some';
  };
  input.addEventListener('change', () => {
    const items = current();
    const before = ticks;
    setTicks(toggle(items, offered(items, alone, similar), ticks, inside));
    syncTicks();
    changed(droppedCopies(before, ticks, items, inside));
  });
  syncs.set(input, sync);
  sync();
  return { label, input };
}

/** Draws every box again. Works only on boxes that are in the window. */
export function syncTicks() {
  for (const input of document.querySelectorAll('.tick > input')) syncs.get(input)?.();
}

/** Drops the ticks of what the age filter hides. What a search hides keeps them, so never pass its rows here. */
export function limitTicks(allowed: Item[], nextInside: Inside, canTick: boolean) {
  inside = nextInside;
  enabled = canTick;
  setTicks(canTick ? keepAllowed(ticks, allowed) : new Set());
}

/** Call it before the rows are drawn. `nextSimilar`: the search found only similar names. */
export function showItems(items: Item[], nextSimilar: boolean) {
  shown = new Map(items.map((item) => [item.id, item]));
  similar = nextSimilar;
}

export const chooseAgain = (next: Ticks) => setTicks(next);
export const clearTicks = () => setTicks(new Set());

/** Takes them off, with the packages inside them, and also the copies that cannot go without them. */
export const leaveOut = (items: Item[]) =>
  setTicks(toggle([...items, ...items.flatMap(packagesOf)], [], ticks, inside));

export const currentTicks = () => ticks;
export const packagesOf = (item: Item) => inside.get(item.id) ?? [];
/** `copies` lost their tick because their packages did. */
export const onTick = (callback: (copies: number) => void) => {
  changed = callback;
};
