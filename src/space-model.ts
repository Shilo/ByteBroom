import { bytesOf, canTick } from './choose';
import { looksFirst, type Listed } from './groups';
import type { Spot } from './model';
import { isIn } from './search';

/** What finds all that is in a place. Only a drive has the slash already. */
export const folderOf = ({ path }: Spot) => `${path.replace(/\\$/, '')}\\`;

/** What one tick could choose in a place, whatever its age is. */
export const canGo = (spot: Spot, items: Listed[]) =>
  bytesOf(items.filter((item) => canTick(item) && !looksFirst(item) && isIn(item, folderOf(spot))));

/** What is in none of these places. */
export const elsewhere = (spots: Spot[], total: number) => Math.max(0, total - spots.reduce((sum, { bytes }) => sum + bytes, 0));
