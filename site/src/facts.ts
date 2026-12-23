// The numbers that the texts use. All of them come from leftovers.json, so a new measurement needs no new translation.
import { formatNumber } from 'whisper-i18n';
import leftovers from './leftovers.json';

const MB = 1024 ** 2;

/** ByteBroom_0.3.0_x64-setup.exe, as GitHub shows it. The page rounds it, so that small changes do not matter. */
const INSTALLER = 1_758_829;

export const packageBytes = Object.values(leftovers.packages).reduce((sum, bytes) => sum + bytes, 0);

/** As the app shows sizes: 1024-based, as in File Explorer, and a number never ends a line without its unit. */
export function size(bytes: number, locale: string, digits = 0): string {
  const [value, unit] = bytes > 999 * 1024 ? [bytes / MB, 'megabyte'] : [Math.ceil(bytes / 1024), 'kilobyte'];
  const places = unit === 'megabyte' ? digits : 0;
  return formatNumber(value, { style: 'unit', unit, minimumFractionDigits: places, maximumFractionDigits: places }, locale).replace(' ', '\u00a0');
}

/** What `{page}` and the others mean in every text. */
export const facts = (locale: string) => ({
  page: size(leftovers.page, locale),
  copy: size(leftovers.copy, locale),
  packages: size(packageBytes, locale),
  folder: size(packageBytes + leftovers.copy, locale),
  block: size(MB, locale),
  installer: size(INSTALLER, locale),
});
