import { freeSpace } from './backend';
import { el } from './dom';
import { sign } from './icons';
import type { Drive } from './model';
import { driveLine, isAlmostFull } from './text';

/** The free space of each drive, as it is right now. Not announced, because it changes all the time. */
export const drives = el('ul', { class: 'drives' });
let drawn = '';

function draw(now: Drive[]) {
  const rows = now.map((drive) => ({ line: driveLine(drive), isFull: isAlmostFull(drive), used: (100 * (1 - drive.free / drive.total)).toFixed(1) }));
  if (JSON.stringify(rows) === drawn) return;
  drawn = JSON.stringify(rows);
  drives.replaceChildren(
    ...rows.map(({ line, isFull, used }) => {
      const bar = el('span', {});
      bar.style.width = `${used}%`;
      return el('li', { class: isFull ? 'full' : '' }, isFull ? sign('warning', 'look', line) : el('span', {}, line), el('span', { class: 'used' }, bar));
    }),
  );
}

/** Asks again only after an answer, so that a drive that hangs is asked once. An old number must not look like a new one. */
export async function followDrives() {
  try {
    for (;;) {
      const late = setTimeout(draw, 10_000, []);
      const now = await freeSpace();
      clearTimeout(late);
      if (now) draw(now);
      await new Promise((done) => setTimeout(done, 2000));
    }
  } catch (error) {
    console.error(error);
    draw([]);
  }
}
