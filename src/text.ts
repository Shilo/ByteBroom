import { bytesOf, type Outcome, type Plan } from './choose';
import { ago, list, monthName, plural, roundSize, size, visible } from './format';
import { changedAt, looksFirst, type Group, type Listed, type MinDays, type Project } from './groups';
import { t } from './i18n';
import type { Found } from './search';
import type { Adviser, App, Drive, Item, Kind } from './model';

export type Phase = 'scanning' | 'done' | 'failed';

export interface View {
  phase: Phase;
  days: MinDays;
  /** The kinds that the scan found, before the age filter. */
  found: ReadonlySet<Kind>;
  /** What could go, but is hidden by the age filter. */
  newer: { bytes: number; count: number };
  /** What the age filter leaves. The headline speaks about this, also during a search. */
  groups: Group[];
  search: Found | null;
}

const MB = 1024 ** 2;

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

/** Chats are only shown, so they are never part of the promise in the headline. */
export function headline(view: View): string {
  const groups = view.groups.filter((group) => group.kind !== 'chats');
  const free = groups.reduce((sum, group) => sum + group.free, 0);
  if (view.phase === 'failed') return t('header.failed');
  // Only the number changes during and after a scan, so the line never wraps differently.
  if (free >= MB) return t('header.total', { size: roundSize(free) });
  if (view.phase === 'scanning') return t('header.looking');
  if (view.found.size === 0) return t('header.nothing');
  if (groups.some((group) => group.lookCount > 0)) return t('header.onlyLook');
  if (groups.some((group) => group.freeCount > 0)) return t('header.almostNone');
  // Never "nothing" while the age filter hides something that could go.
  if (view.newer.count > 0 || view.groups.every((group) => group.items.length === 0))
    return t('header.noneThatOld', { days: view.days });
  return t('header.onlyKept');
}

/** Said when the list has almost nothing to offer only because of its age. */
export function newerLine({ phase, newer, groups }: View): string | null {
  const free = groups.reduce((sum, group) => (group.kind === 'chats' ? sum : sum + group.free), 0);
  if (phase !== 'done' || newer.count === 0 || free >= MB) return null;
  return newer.bytes >= MB
    ? t('filter.newer', { size: roundSize(newer.bytes) })
    : t('filter.newerCount', plural(newer.count));
}

/** `items` is all that the scan found: no age and no reason to stay makes chats take up less. */
export function chatsLine(items: Item[]): string[] {
  const bytes = bytesOf(items.filter(({ kind }) => kind === 'chats'));
  return bytes >= MB ? [t('header.chats', { size: roundSize(bytes) })] : [];
}

const driveName = ({ name }: Drive) => name.replace(/\\$/, '');

export const driveLines = (drives: Drive[]) =>
  drives.map((drive) => t('header.drive', { drive: driveName(drive), size: roundSize(drive.free) }));

/** What a tick on the row chooses. Chats cannot go, so this is all of them. */
export function amount(kind: Kind, { bytes, freeCount, items }: Group | Project): string {
  if (kind === 'chats') return size(bytesOf(items));
  return freeCount === 0 ? '' : size(bytes);
}

/** Even hundreds of branches take almost no space, so their number helps too. */
const branchCount = (kind: Kind, { freeCount }: Group | Project) =>
  kind === 'branches' && freeCount > 0 ? [t('counts.branches', plural(freeCount))] : [];

/** Chats cannot go anyway, so none of them "has to stay". */
const allKept = (kind: Kind, { keptCount, items }: Group | Project) => kind !== 'chats' && keptCount === items.length;

/** Why a closed row says less than what is in it. */
const notFree = (kind: Kind, own: Group | Project) => [
  ...(own.lookCount === 0 ? [] : [t('list.look', { ...plural(own.lookCount), size: size(own.lookBytes) })]),
  ...(allKept(kind, own) ? [t('list.keptAll')] : []),
];

/** What a group is, and what needs attention. */
export const groupLine = (group: Group): string[] => [
  t(`groups.${group.kind}.about`),
  ...branchCount(group.kind, group),
  ...notFree(group.kind, group),
];

/** What a delete does to the items of a group. */
export const happensLine = (group: Group): string[] => (allKept(group.kind, group) ? [] : [t(`groups.${group.kind}.happens`)]);

export function emptyLine(kind: Kind, { phase, found }: View): string {
  const hidden = found.has(kind);
  if (phase === 'scanning') return hidden ? t('list.nothingThatOldYet') : t('list.nothingYet');
  return hidden ? t('list.nothingThatOld') : t('list.nothingFound');
}

export const projectLine = (kind: Kind, project: Project): string[] => [
  ...branchCount(kind, project),
  ...notFree(kind, project),
  ...(project.where ? [project.where] : []),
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
  const changed = changedAt(item);
  if (changed !== null)
    parts.push(t(item.kind === 'packages' ? 'item.projectChanged' : 'item.changed', { when: ago(changed, now) }));
  return [...parts, ...paths];
}

export const NAMES_SHOWN = 3;

/** The names in quotes, and "more" when the scan has `count` files, of which the scan names only some. */
export function someNames(names: string[], count = names.length): string {
  const first = names.slice(0, NAMES_SHOWN).map((name) => t('item.quoted', { name }));
  return list(count > first.length ? [...first, t('item.more')] : first);
}

/** The names of what needs a look, the packages in a copy with their folder. */
export function lookNames({ newFiles, extras, lookInside = [] }: Listed): string[] {
  // The new files come first in `extras`, and only those belong here.
  if (newFiles > 0) return extras.slice(0, newFiles);
  return lookInside.flatMap((own) => lookNames(own).map((name) => `${own.name}/${name}`));
}

/** Why somebody has to look at it before it can go. */
export function lookLine(item: Listed): string | null {
  if (!looksFirst(item)) return null;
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
  item.project,
  ...(item.copy ? [t('item.inCopy', { copy: item.copy })] : []),
];

export function chosenLine({ items }: Plan): string {
  const bytes = bytesOf(items);
  return bytes >= MB ? t('choose.size', { size: size(bytes) }) : t('choose.count', plural(items.length));
}

export const hiddenLine = ({ hidden }: Plan) => t('choose.hidden', plural(hidden));

/** How much is not chosen any more after another age. */
export function droppedLine(items: Item[]): string {
  const bytes = bytesOf(items);
  return bytes >= MB ? t('choose.dropped', { size: size(bytes) }) : t('choose.droppedCount', plural(items.length));
}

/** Whether everything can be restored. */
export const onlyBin = ({ packages, branches }: Plan) => packages.length === 0 && branches.length === 0;

export function reviewTitle(plan: Plan): string {
  const bytes = bytesOf(plan.items);
  const count = plural(plan.items.length);
  if (onlyBin(plan)) return bytes >= MB ? t('review.titleBin', { size: size(bytes) }) : t('review.titleBinCount', count);
  return bytes >= MB ? t('review.title', { size: size(bytes) }) : t('review.titleCount', count);
}

/** Files such as `.env` do not make a copy "look first", but they are nowhere else either. */
export function notInGitLine({ copies }: Plan): string | null {
  const own = copies.filter(({ newFiles, count }) => newFiles === 0 && count > 0);
  return own.length === 0 ? null : t('review.notInGit', { ...plural(own.length), name: own[0].extras[0] });
}

/** Only `freed` is free now. What went to the Recycle Bin still takes its space. */
export function doneTitle({ freed, binned, gone }: Outcome): string {
  if (freed >= MB) return t('done.freed', { size: roundSize(freed) });
  if (binned >= MB) return t('done.binned', { size: roundSize(binned) });
  return gone > 0 ? t('done.count', plural(gone)) : t('done.nothing');
}

/** Emptying the bin is final, so it is suggested only when no copy is in it. */
export function doneHint({ freed, binned, binnedCopies }: Outcome): string | undefined {
  if (binned < MB) return undefined;
  const next = binnedCopies > 0 ? t('done.lookInBin') : t('done.emptyBin');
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
