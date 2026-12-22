import { covered, keepShown, offered, tickState, toggle, type Inside, type Ticks } from './choose';
import { el } from './dom';
import type { Item } from './model';

let ticks: Ticks = new Set();
let inside: Inside = new Map();
let enabled = false;
let changed = () => {};

const syncs = new WeakMap<Element, () => void>();

/** `itemsOf` is asked again each time, because a group grows during a scan. */
export function tickBox(attributes: Record<string, string>, itemsOf: () => Item[], alone = false) {
  const input = el('input', { type: 'checkbox', ...attributes });
  const label = el('label', { class: 'tick' }, input);
  const sync = () => {
    const items = itemsOf();
    const offer = offered(items, alone);
    const state = tickState(items, offer, covered(ticks, inside));
    label.hidden = offer.length === 0 && state === 'none';
    input.disabled = !enabled;
    input.checked = state === 'all';
    input.indeterminate = state === 'some';
  };
  input.addEventListener('change', () => {
    const items = itemsOf();
    ticks = toggle(items, offered(items, alone), ticks, inside);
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

/** Drops the ticks of everything that is not shown, because nobody would see that it goes. */
export function limitTicks(shown: Item[], nextInside: Inside, canTick: boolean) {
  inside = nextInside;
  enabled = canTick;
  ticks = canTick ? keepShown(ticks, shown) : new Set();
}

export function clearTicks() {
  ticks = new Set();
}

export const currentTicks = () => ticks;
export const packagesOf = (item: Item) => inside.get(item.id) ?? [];
export const onTick = (callback: () => void) => {
  changed = callback;
};
