import { formatDate, formatNumber, intl } from 'whisper-i18n';
import { getLocale } from './i18n';

const MB = 1024 ** 2;
const GB = 1024 ** 3;
const DAY = 24 * 60 * 60 * 1000;

export const number = (value: number) => formatNumber(value, undefined, getLocale());

const unit = (value: number, name: string, digits: number) =>
  formatNumber(
    value,
    { style: 'unit', unit: name, minimumFractionDigits: digits, maximumFractionDigits: digits },
    getLocale(),
  );

/** 1024-based, as File Explorer shows it. */
export function size(bytes: number): string {
  // 1023.5 MB would round to "1,024 MB".
  if (bytes >= 1023.5 * MB) return unit(bytes / GB, 'gigabyte', bytes < 99.95 * GB ? 1 : 0);
  if (bytes >= MB) return unit(bytes / MB, 'megabyte', 0);
  return unit(Math.ceil(bytes / 1024), 'kilobyte', 0);
}

/** For the headline, where a decimal only matters when the number is small. */
export const roundSize = (bytes: number) => (bytes >= 9.95 * GB ? unit(bytes / GB, 'gigabyte', 0) : size(bytes));

/** A name can hold characters that nobody sees, that turn the text around, or that start a new line. */
export const visible = (text: string) =>
  text.replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}\p{Default_Ignorable_Code_Point}\u2800]/gu, '\uFFFD');

/** The number twice: `count` picks singular or plural, `{n}` is what people read. */
export const plural = (value: number) => ({ count: value, n: number(value) });

/** "today", "yesterday", "3 weeks ago". */
export function ago(time: number, now: number): string {
  const midnight = (value: number) => new Date(value).setHours(0, 0, 0, 0);
  // Rounded, because a day is 23 or 25 hours long when the clocks change.
  const days = Math.max(0, Math.round((midnight(now) - midnight(time)) / DAY));
  const [value, name]: [number, Intl.RelativeTimeFormatUnit] =
    days < 14 ? [days, 'day'] : days < 60 ? [days / 7, 'week'] : days < 730 ? [days / 30.44, 'month'] : [days / 365.25, 'year'];
  return intl('RelativeTimeFormat', { numeric: 'auto' }, getLocale()).format(-Math.floor(value), name);
}

export const fullDate = (time: number) => formatDate(time, { dateStyle: 'long', timeStyle: 'short' }, getLocale());

export const monthName = (year: number, month: number) =>
  formatDate(new Date(year, month - 1), { month: 'long', year: 'numeric' }, getLocale());

export const list = (names: string[]) => intl('ListFormat', { type: 'conjunction' }, getLocale()).format(names);
