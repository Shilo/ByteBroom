import { bytesOf, type Outcome, type Plan } from './choose';
import { ago, list, monthName, plural, roundSize, size, visible } from './format';
import { changedAt, looksFirst, type Group, type MinDays, type Project } from './groups';
import { t } from './i18n';
import type { Found } from './search';
import type { App, Drive, Item, Kind } from './model';

export type Phase = 'scanning' | 'done' | 'failed';

export interface View {
  phase: Phase;
  days: MinDays;
  /** Whether the scan found anything at all, before the filter. */
  found: boolean;
  /** What the age filter leaves. The headline speaks about this, also during a search. */
  groups: Group[];
  search: Found | null;
}

const MB = 1024 ** 2;

// Product names are the same in every language.
const APPS: Record<App, string> = { t3: 'T3 Code', claude: 'Claude Code', codex: 'Codex', openCode: 'OpenCode' };
export const appName = (app: App) => APPS[app];

export const isHidden = (view: View) => view.found && view.groups.every((group) => group.items.length === 0);

/** Chats are gone for good, so they are never part of the promise in the headline. */
export function headline(view: View): string {
  const groups = view.groups.filter((group) => group.kind !== 'chats');
  const free = groups.reduce((sum, group) => sum + group.free, 0);
  if (view.phase === 'failed') return t('header.failed');
  // Only the number changes during and after a scan, so the line never wraps differently.
  if (free >= MB) return t('header.total', { size: roundSize(free) });
  if (view.phase === 'scanning') return t('header.looking');
  if (!view.found) return t('header.nothing');
  if (isHidden(view)) return t('header.noneThatOld');
  if (groups.every((group) => group.freeCount === 0))
    return groups.some((group) => group.lookCount > 0) ? t('header.onlyLook') : t('header.onlyKept');
  return t('header.almostNone');
}

export function chatsLine(view: View): string[] {
  const chats = view.groups.find((group) => group.kind === 'chats');
  return chats && chats.free >= MB ? [t('header.chats', { size: roundSize(chats.free) })] : [];
}

const driveName = ({ name }: Drive) => name.replace(/\\$/, '');

export const driveLines = (drives: Drive[]) =>
  drives.map((drive) => t('header.drive', { drive: driveName(drive), size: roundSize(drive.free) }));

/** Branches take almost no space, so their number says more than their size. */
export function amount(kind: Kind, { free, freeCount, lookCount, items }: Group | Project): string {
  if (items.length === 0) return '';
  if (freeCount === 0) return lookCount > 0 ? t('list.lookHeading') : t('list.nothingToFree');
  return kind === 'branches' ? t('counts.branches', plural(freeCount)) : size(free);
}

const notFree = ({ keptCount, freeCount, lookCount }: Group | Project) => [
  ...(lookCount === 0 ? [] : [t('list.look', plural(lookCount))]),
  ...(keptCount === 0 ? [] : [freeCount + lookCount === 0 ? t('list.keptAll') : t('list.keptSome', plural(keptCount))]),
];

/** The one line under a group's explanation. It is never empty, so rows keep their height during a scan. */
export function groupLine(group: Group, view: View): string[] {
  if (group.items.length === 0)
    return [
      view.phase === 'scanning'
        ? t('list.nothingYet')
        : view.search
          ? t('search.none')
          : view.days > 0 && view.found
          ? t('list.nothingThatOld')
          : t('list.nothingFound'),
    ];
  if (group.freeCount === 0) return notFree(group);
  const [first] = group.projects;
  const where =
    group.projects.length === 1
      ? t('list.onlyProject', { project: first.name })
      : t('list.biggest', { project: first.name, size: amount(group.kind, first) });
  return [where, ...notFree(group)];
}

export function projectLine(kind: Kind, project: Project): string[] {
  const total =
    kind === 'chats' ? project.items.reduce((sum, item) => sum + item.count, 0) : project.items.length;
  // A branch count is already on the right.
  const counted = kind === 'branches' || total === 0 ? [] : [t(`counts.${kind}`, plural(total))];
  return [...counted, ...notFree(project), ...(project.where ? [project.where] : [])];
}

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

export function extrasLine(item: Item): string | null {
  if (item.kind !== 'copies' || item.count === 0) return null;
  const names = item.extras.slice(0, NAMES_SHOWN);
  const vars = { ...plural(item.count), names: list(names.map((name) => t('item.quoted', { name }))) };
  // A name can be a whole folder, so what is left cannot be counted from the names.
  return item.count > names.length ? t('item.someExtras', vars) : t('item.extras', vars);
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

/** Says it before a person ticks the copy. */
export const packagesLine = (copy: Item, packages: Item[]): string[] =>
  copy.keep === null && packages.length > 0 ? [t('item.packagesToo', { size: size(bytesOf(packages)) })] : [];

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

export function reviewTitle({ items }: Plan): string {
  const bytes = bytesOf(items);
  return bytes >= MB ? t('review.title', { size: size(bytes) }) : t('review.titleCount', plural(items.length));
}

/** Only `freed` is free now. What went to the Recycle Bin still takes its space. */
export function doneTitle({ freed, binned, gone }: Outcome): string {
  if (freed >= MB) return t('done.freed', { size: roundSize(freed) });
  if (binned >= MB) return t('done.binned', { size: roundSize(binned) });
  return gone > 0 ? t('done.count', plural(gone)) : t('done.nothing');
}

export function doneHint({ freed, binned }: Outcome): string | undefined {
  if (binned < MB) return undefined;
  return freed >= MB ? t('done.moreInBin', { size: roundSize(binned) }) : t('done.emptyBin');
}

/** Before and after, for the drives where a person can see a difference. */
export function freeSpaceChange(before: Drive[], after: Drive[]): string[] {
  return after.flatMap((drive) => {
    const old = before.find(({ name }) => name === drive.name);
    if (!old || drive.free <= old.free || roundSize(old.free) === roundSize(drive.free)) return [];
    return [t('done.drive', { drive: driveName(drive), before: roundSize(old.free), after: roundSize(drive.free) })];
  });
}
