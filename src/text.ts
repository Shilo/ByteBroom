import { bytesOf, type Outcome, type Plan } from './choose';
import { ago, fullDate, list, monthName, plural, roundSize, size, visible } from './format';
import { changedAt, isLeftover, isPrivate, looksFirst, projectName, type Group, type Listed, type MinDays, type Project } from './groups';
import { t } from './i18n';
import type { Found } from './search';
import type { Adviser, App, Drive, Item, Kind } from './model';

export type Phase = 'scanning' | 'done' | 'failed';

export interface View {
  phase: Phase;
  days: MinDays;
  /** The kinds that the scan found, before the age filter. */
  found: ReadonlySet<Kind>;
  /** How many could go, but are hidden by the age filter. */
  newer: number;
  /** What the age filter leaves. The headline speaks about this, also during a search. */
  groups: Group[];
  search: Found | null;
}

const MB = 1024 ** 2;
const GB = 1024 ** 3;

// Product names are the same in every language.
const APPS: Record<App, string> = { t3: 'T3 Code', claude: 'Claude Code', codex: 'Codex', openCode: 'OpenCode' };
export const appName = (app: App) => APPS[app];

const ADVISERS: Record<Adviser, string> = {
  claude: APPS.claude,
  codex: APPS.codex,
  claudeKey: 'Claude API',
  openAiKey: 'OpenAI API',
  deepSeekKey: 'DeepSeek',
};
export const adviserName = (adviser: Adviser) => ADVISERS[adviser];

/** Promises only leftovers. */
export function headline(view: View): string {
  const groups = view.groups.filter(({ kind }) => isLeftover(kind));
  const free = groups.reduce((sum, group) => sum + group.free, 0);
  if (view.phase === 'failed') return t('header.failed');
  // Only the number changes during and after a scan, so the line never wraps differently.
  if (free >= MB) return t('header.total', { size: roundSize(free) });
  if (view.phase === 'scanning') return t('header.looking');
  if (view.found.size === 0) return t('header.nothing');
  if (groups.some((group) => group.lookCount > 0)) return t('header.onlyLook');
  if (groups.some((group) => group.freeCount > 0)) return t('header.almostNone');
  if (view.groups.some(({ kind, freeCount, lookCount }) => isPrivate(kind) && freeCount + lookCount > 0)) return t('header.onlyPrivate');
  if (view.groups.some(({ kind, freeCount }) => kind === 'caches' && freeCount > 0)) return t('header.onlyCaches');
  // Never "nothing" while the age filter hides something that could go.
  if (view.newer > 0 || view.groups.every((group) => group.items.length === 0))
    return t('header.noneThatOld', { days: view.days });
  return t('header.onlyKept');
}

const driveName = ({ name }: Drive) => name.replace(/\\$/, '');

/** Both, because a tenth of a big drive is still a lot of room. */
export const isAlmostFull = ({ free, total }: Drive) => free < total / 10 && free < 50 * GB;

export const driveLine = (drive: Drive) =>
  t(isAlmostFull(drive) ? 'header.driveFull' : 'header.drive', { drive: driveName(drive), size: roundSize(drive.free) });

/** What a tick on the row chooses. Chats cannot go, so this is all of them. */
export function amount(kind: Kind, { bytes, freeCount, items }: Group | Project): string {
  if (kind === 'chats') return size(bytesOf(items));
  return freeCount === 0 ? '' : size(bytes);
}

/** Chats cannot go anyway, so none of them "has to stay". */
export const allKept = (kind: Kind, { keptCount, items }: Group | Project) =>
  kind !== 'chats' && items.length > 0 && keptCount === items.length;

export function emptyLine(kind: Kind, { phase, found, search }: View): string {
  // What a search leaves out can have any age.
  const hidden = found.has(kind) && search === null;
  if (phase === 'scanning') return hidden ? t('list.nothingThatOldYet') : t('list.nothingYet');
  return hidden ? t('list.nothingThatOld') : t('list.nothingFound');
}

/** Even hundreds of branches take almost no space, so their number helps too. */
export const projectLine = (kind: Kind, { freeCount, where }: Project): string[] => [
  ...(kind === 'branches' && freeCount > 0 ? [t('counts.branches', plural(freeCount))] : []),
  ...(where ? [where] : []),
];

/** Some apps name folders for themselves, not for people. */
export function itemName({ kind, app, name }: Item): string {
  if (kind === 'temp' && app === 't3') return name === 'logs' ? t('item.logs') : t('item.captures');
  const [, archived, year, month] = (kind === 'chats' && name.match(/^(archived_sessions )?(\d{4})-(\d\d)$/)) || [];
  if (!year) return name;
  const text = monthName(Number(year), Number(month));
  return archived ? t('item.archived', { month: text }) : text;
}

/** `paths` tell apart rows with the same name, or show where a search found a word. */
export function itemLine(item: Item, now: number, paths: string[] = []): string[] {
  const parts: string[] = [];
  if (item.copy) parts.push(t('item.inCopy', { copy: item.copy }));
  if (item.kind === 'copies' && item.app) parts.push(t('item.madeBy', { app: APPS[item.app] }));
  if (item.kind === 'chats' && item.count > 0) parts.push(t('counts.chats', plural(item.count)));
  if (item.kind === 'temp' && item.count > 0) parts.push(t('counts.files', plural(item.count)));
  // Most of them are one file.
  if (item.kind === 'downloads' && item.count > 1) parts.push(t('counts.files', plural(item.count)));
  const changed = changedAt(item);
  const words = item.kind === 'packages' ? 'item.projectChanged' : item.kind === 'recycled' ? 'item.deleted' : 'item.changed';
  if (changed !== null) parts.push(t(words, { when: ago(changed, now) }));
  return [...parts, ...paths];
}

/** Where a person knows it from. In the Recycle Bin, Windows gives everything another name. */
export const placeOf = ({ kind, name, path, projectPath }: Item) =>
  kind === 'recycled' ? `${projectPath.replace(/\\$/, '')}\\${name}` : path;

/** The same file can be in the Recycle Bin twice, even from one day, and only the time tells which one is which. */
export function exactLine(item: Item): string[] {
  if (item.kind === 'branches') return [];
  const isDated = item.kind === 'recycled' && item.lastChanged !== null;
  return [placeOf(item), ...(isDated ? [t('item.deleted', { when: fullDate(item.lastChanged!) })] : [])];
}

export const NAMES_SHOWN = 3;

/** The names in quotes, and "more" when the scan has `count` files, of which the scan names only some. */
export function someNames(names: string[], count = names.length): string {
  const first = names.slice(0, NAMES_SHOWN).map((name) => t('item.quoted', { name }));
  return list(count > first.length ? [...first, t('item.more')] : first);
}

/** The names of what needs a look, the packages in a copy with their folder. None if that is the item itself. */
export function lookNames({ newFiles, extras, lookInside = [] }: Listed): string[] {
  // The new files come first in `extras`, and only those belong here.
  if (newFiles > 0) return extras.slice(0, newFiles);
  return lookInside.flatMap((own) => lookNames(own).map((name) => `${own.name}/${name}`));
}

/** Why somebody has to look at it before it can go. */
export function lookLine(item: Listed): string | null {
  if (!looksFirst(item)) return null;
  if (item.kind === 'recycled') return t('item.holdsProject');
  if (item.kind === 'downloads') return t('item.onlyCopy');
  if (item.kind === 'temp') return t('item.unknownMaker');
  if (item.newFiles === 0) return t('item.finishedInside');
  return item.kind === 'packages' ? t('item.finished') : t('item.newFiles', plural(item.newFiles));
}

export function extrasLine(item: Item): string | null {
  if (item.kind !== 'copies' || item.count === 0) return null;
  return t('item.extras', { ...plural(item.count), names: someNames(item.extras, item.count) });
}

export function reason({ keep, app }: Pick<Item, 'keep' | 'app'>): string | null {
  if (keep === null) return null;
  if (keep === 'onlyInApp') return app ? t('keep.onlyInApp', { app: APPS[app] }) : t('keep.onlyInSomeApp');
  return t(`keep.${keep}`);
}

export function question(item: Item): string {
  const vars = { path: visible(item.path), project: visible(item.project) };
  const ask = looksFirst(item)
    ? t('question.look', { ...vars, ...plural(item.newFiles) })
    : t('question.keep', { ...vars, reason: reason(item) ?? '' });
  return `${ask}\n\n${t('question.rules')}`;
}

/** The size of a copy is the whole folder. Its packages are listed in their own group too, so this says how much they are. */
export function packagesLine(packages: Item[]): string[] {
  const bytes = bytesOf(packages);
  return bytes > 0 ? [t('item.packagesInside', { size: size(bytes) })] : [];
}

/** What tells a name apart when it is not under its project. */
export const whereLine = (item: Item): string[] => [
  projectName(item),
  ...(item.copy ? [t('item.inCopy', { copy: item.copy })] : []),
];

/** Short, for the button beside "Review". */
export function chosenAmount({ items }: Plan): string {
  const bytes = bytesOf(items);
  return bytes >= MB ? size(bytes) : t('choose.count', plural(items.length));
}

export function chosenLine(plan: Plan): string {
  const bytes = bytesOf(plan.items);
  return bytes >= MB ? t('choose.size', { size: size(bytes) }) : chosenAmount(plan);
}

export const hiddenLine = ({ hidden }: Plan) => t('choose.hidden', plural(hidden));

/** How much is not chosen any more after another age. */
export function droppedLine(items: Item[]): string {
  const bytes = bytesOf(items);
  return bytes >= MB ? t('choose.dropped', { size: size(bytes) }) : t('choose.droppedCount', plural(items.length));
}

/** Whether everything can be restored. */
export const onlyBin = ({ items, copies, temp, downloads }: Plan) => items.length === copies.length + temp.length + downloads.length;

export function reviewTitle(plan: Plan): string {
  const bytes = bytesOf(plan.items);
  const count = plural(plan.items.length);
  if (onlyBin(plan)) return bytes >= MB ? t('review.titleBin', { size: size(bytes) }) : t('review.titleBinCount', count);
  return bytes >= MB ? t('review.title', { size: size(bytes) }) : t('review.titleCount', count);
}

export function confirmText(plan: Plan): string {
  const bytes = bytesOf(plan.items);
  if (onlyBin(plan)) return t('review.confirmBin');
  return bytes >= MB ? t('review.confirm', { size: size(bytes) }) : t('review.confirmCount', plural(plan.items.length));
}

/** Files such as `.env` do not make a copy "look first", but they are nowhere else either. */
export const notInGit = ({ kind, newFiles, count }: Item) => kind === 'copies' && newFiles === 0 && count > 0;

/** Said once for all copies. */
export function notInGitLine({ copies }: Plan): string | null {
  const own = copies.filter(notInGit);
  return own.length === 0 ? null : t('review.notInGit', { ...plural(own.length), name: own[0].extras[0] });
}

/** Only `freed` is free now. What went to the Recycle Bin still takes its space. */
export function doneTitle({ freed, binned, gone }: Outcome): string {
  if (freed >= MB) return t('done.freed', { size: roundSize(freed) });
  if (binned >= MB) return t('done.binned', { size: roundSize(binned) });
  if (gone > 0) return t('done.count', plural(gone));
  return freed + binned > 0 ? t('done.partly') : t('done.nothing');
}

/** Copies in the bin can hold work, so this sends nobody to empty it without a look at what is there. */
export function doneHint({ freed, binned }: Outcome): string | undefined {
  if (binned < MB) return undefined;
  const next = t('done.inBin');
  return freed >= MB ? `${t('done.moreInBin', { size: roundSize(binned) })} ${next}` : next;
}

/** Before and after, for the drives where a person can see a difference. */
export function freeSpaceChange(before: Drive[], after: Drive[]): string[] {
  return after.flatMap((drive) => {
    const old = before.find(({ name }) => name === drive.name);
    if (!old || drive.free <= old.free || roundSize(old.free) === roundSize(drive.free)) return [];
    return [t('done.drive', { drive: driveName(drive), before: roundSize(old.free), after: roundSize(drive.free) })];
  });
}
