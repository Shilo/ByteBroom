import { covered, keepAllowed, offered, tickState, toggle, type Inside, type Ticks } from './choose';
import { el } from './dom';
import type { Item } from './model';

let ticks: Ticks = new Set();
let inside: Inside = new Map();
/** What the age filter and the search leave, as it is now. */
let shown: ReadonlyMap<number, Item> = new Map();
let similar = false;
let enabled = false;
let changed = () => {};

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
    const state = tickState(items, offer, covered(ticks, inside));
    label.hidden = offer.length === 0 && state === 'none';
    input.disabled = !enabled;
    input.checked = state === 'all';
    input.indeterminate = state === 'some';
  };
  input.addEventListener('change', () => {
    const items = current();
    ticks = toggle(items, offered(items, alone, similar), ticks, inside);
    syncTicks();
    changed();
  });
  syncs.set(input, sync);
  sync();
  return label;
}

/** Draws every box again. Works only on boxes that are in the window. */
export function syncTicks() {
  for (const input of document.querySelectorAll('.tick > input')) syncs.get(input)?.();
}

/** Drops the ticks of what the age filter hides. What a search hides keeps them, so never pass its rows here. */
export function limitTicks(allowed: Item[], nextInside: Inside, canTick: boolean) {
  inside = nextInside;
  enabled = canTick;
  ticks = canTick ? keepAllowed(ticks, allowed) : new Set();
}

/** Call it before the rows are drawn. `nextSimilar`: the search found only similar names. */
export function showItems(items: Item[], nextSimilar: boolean) {
  shown = new Map(items.map((item) => [item.id, item]));
  similar = nextSimilar;
}

export function clearTicks() {
  ticks = new Set();
}

export const currentTicks = () => ticks;
export const packagesOf = (item: Item) => inside.get(item.id) ?? [];
export const onTick = (callback: () => void) => {
  changed = callback;
};
