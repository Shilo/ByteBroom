import { formatDate, formatNumber, intl } from 'whisper-i18n';
import { getLocale } from './i18n';

const MB = 1024 ** 2;
const GB = 1024 ** 3;
const TB = 1024 ** 4;
const MINUTE = 60 * 1000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

export const number = (value: number) => formatNumber(value, undefined, getLocale());

/** A number never stands at the end of a line without its unit. */
const unit = (value: number, name: string, digits: number) =>
  formatNumber(
    value,
    { style: 'unit', unit: name, minimumFractionDigits: digits, maximumFractionDigits: digits },
    getLocale(),
  ).replace(' ', '\u00a0');

/** 1024-based, as File Explorer shows it, and never with four digits: "1.0 GB" and not "1,021 MB". */
export function size(bytes: number): string {
  if (bytes >= 999.5 * GB) return unit(bytes / TB, 'terabyte', 2);
  if (isBig(bytes)) return unit(bytes / GB, 'gigabyte', bytes < 99.95 * GB ? 1 : 0);
  if (bytes > 999 * 1024) return unit(bytes / MB, 'megabyte', 0);
  return unit(Math.ceil(bytes / 1024), 'kilobyte', 0);
}

/** For the headline, where a decimal only matters when the number is small. */
export const roundSize = (bytes: number) => (bytes >= 9.95 * GB && bytes < 999.5 * GB ? unit(bytes / GB, 'gigabyte', 0) : size(bytes));

/** A name can hold characters that nobody sees, that turn the text around, or that start a new line. */
export const visible = (text: string) =>
  text.replace(/[\p{Cc}\p{Cf}\p{Zl}\p{Zp}\p{Default_Ignorable_Code_Point}\u2800]/gu, '\uFFFD');

/** The number twice: `count` picks singular or plural, `{n}` is what people read. */
export const plural = (value: number) => ({ count: value, n: number(value) });

/** "today", "yesterday", "34 days ago", "3 months ago". Days up to two months, so that the line at 30 days is clear. */
export function ago(time: number, now: number): string {
  const midnight = (value: number) => new Date(value).setHours(0, 0, 0, 0);
  // Rounded, because a day is 23 or 25 hours long when the clocks change.
  const days = Math.max(0, Math.round((midnight(now) - midnight(time)) / DAY));
  const [value, name]: [number, Intl.RelativeTimeFormatUnit] =
    days < 60 ? [days, 'day'] : days < 730 ? [Math.max(2, days / 30.44), 'month'] : [Math.max(2, days / 365.25), 'year'];
  return intl('RelativeTimeFormat', { numeric: 'auto' }, getLocale()).format(-Math.floor(value), name);
}

/** "40 minutes", "19 hours", "2 days". Never more exact than a person needs. */
export function duration(time: number): string {
  const [length, unit]: [number, string] =
    time < 1.5 * HOUR ? [MINUTE, 'minute'] : time < 2 * DAY ? [HOUR, 'hour'] : [DAY, 'day'];
  return formatNumber(Math.max(1, Math.round(time / length)), { style: 'unit', unit, unitDisplay: 'long' }, getLocale());
}

export const fullDate = (time: number) => formatDate(time, { dateStyle: 'long', timeStyle: 'medium' }, getLocale());

export const monthName = (year: number, month: number) =>
  formatDate(new Date(year, month - 1), { month: 'long', year: 'numeric' }, getLocale());

export const list = (names: string[]) => intl('ListFormat', { type: 'conjunction' }, getLocale()).format(names);

export const either = (names: string[]) => intl('ListFormat', { type: 'disjunction' }, getLocale()).format(names);

/** Shown in GB or more, and worth a stronger look in the list. */
export const isBig = (bytes: number) => bytes >= 999.5 * MB;
