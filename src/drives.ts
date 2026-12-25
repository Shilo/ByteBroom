import { freeSpace } from './backend';
import { el } from './dom';
import { freeBytes, isOnDrive } from './groups';
import { sign } from './icons';
import type { Drive, Item } from './model';
import { driveLine, isAlmostFull } from './text';

/** The free space of each drive, as it is right now. Not announced, because it changes all the time. */
export const drives = el('ul', { class: 'drives' });
let now: Drive[] = [];
let items: Item[] = [];
let drawn = '';

function draw() {
  const rows = now.map((drive) => {
    const percent = (bytes: number) => ((100 * bytes) / drive.total).toFixed(1);
    const used = drive.total - drive.free;
    const canGo = Math.min(used, freeBytes(items.filter((item) => isOnDrive(item, drive.name))));
    return { line: driveLine(drive), isFull: isAlmostFull(drive), stays: percent(used - canGo), canGo: percent(canGo) };
  });
  if (JSON.stringify(rows) === drawn) return;
  drawn = JSON.stringify(rows);
  drives.replaceChildren(
    ...rows.map(({ line, isFull, stays, canGo }) => {
      const part = (name: string, percent: string) => {
        const element = el('span', { class: name });
        element.style.width = `${percent}%`;
        return element;
      };
      const level = el('span', { class: 'level' }, part('stays', stays), Number(canGo) > 0 ? part('can-go', canGo) : null);
      return el('li', { class: isFull ? 'full' : '' }, isFull ? sign('warning', 'look', line) : el('span', {}, line), level);
    }),
  );
}

/** Colors what the chosen age can free on each drive. The same amount stands beside that age, in the same color. */
export function showLeftovers(allowed: Item[]) {
  items = allowed;
  draw();
}

function update(next: Drive[]) {
  now = next;
  draw();
}

/** Asks again only after an answer, so that a drive that hangs is asked once. An old number must not look like a new one. */
export async function followDrives() {
  try {
    for (;;) {
      const late = setTimeout(update, 10_000, []);
      const next = await freeSpace();
      clearTimeout(late);
      if (next) update(next);
      await new Promise((done) => setTimeout(done, 2000));
    }
  } catch (error) {
    console.error(error);
    update([]);
  }
}
