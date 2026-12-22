import { ago, list, number, roundSize, plural, size } from './format';
import type { Group, MinDays, Project } from './groups';
import { t } from './i18n';
import type { App, Item, Kind, Summary } from './model';

export type Phase = 'scanning' | 'done' | 'failed';

export interface View {
  phase: Phase;
  days: MinDays;
  /** Whether the scan found anything at all, before the filter. */
  found: boolean;
  groups: Group[];
}

const MB = 1024 ** 2;

// Product names are the same in every language.
const APPS: Record<App, string> = { t3: 'T3 Code', claude: 'Claude Code', codex: 'Codex', openCode: 'OpenCode' };

export const isHidden = (view: View) => view.found && view.groups.every((group) => group.items.length === 0);

export function headline(view: View): string {
  const free = view.groups.reduce((sum, group) => sum + group.free, 0);
  if (view.phase === 'failed') return t('header.failed');
  // Only the number changes during and after a scan, so the line never wraps differently.
  if (free >= MB) return t('header.total', { size: roundSize(free) });
  if (view.phase === 'scanning') return t('header.looking');
  if (!view.found) return t('header.nothing');
  if (isHidden(view)) return t('header.noneThatOld');
  if (view.groups.every((group) => group.freeCount === 0)) return t('header.onlyKept');
  return t('header.almostNone');
}

export const drives = (summary: Summary) =>
  summary.drives.map(({ name, free }) => t('header.drive', { drive: name.replace(/\\$/, ''), size: roundSize(free) }));

/** Branches take almost no space, so their number says more than their size. */
export function amount(kind: Kind, { free, freeCount, items }: Group | Project): string {
  if (items.length === 0) return '';
  if (freeCount === 0) return t('list.nothingToFree');
  return kind === 'branches' ? t('counts.branches', plural(freeCount)) : size(free);
}

const kept = ({ keptCount, freeCount }: Group | Project) =>
  keptCount === 0 ? [] : [freeCount === 0 ? t('list.keptAll') : t('list.keptSome', plural(keptCount))];

/** The one line under a group's explanation. It is never empty, so rows keep their height during a scan. */
export function groupLine(group: Group, view: View): string[] {
  if (group.items.length === 0)
    return [
      view.phase === 'scanning'
        ? t('list.nothingYet')
        : view.days > 0 && view.found
          ? t('list.nothingThatOld')
          : t('list.nothingFound'),
    ];
  if (group.freeCount === 0) return kept(group);
  const [first] = group.projects;
  const where =
    group.projects.length === 1
      ? t('list.onlyProject', { project: first.name })
      : t('list.biggest', { project: first.name, size: amount(group.kind, first) });
  return [where, ...kept(group)];
}

export function projectLine(kind: Kind, project: Project): string[] {
  const total =
    kind === 'chats' ? project.items.reduce((sum, item) => sum + item.count, 0) : project.items.length;
  // A branch count is already on the right.
  const counted = kind === 'branches' || total === 0 ? [] : [t(`counts.${kind}`, plural(total))];
  return [...counted, ...kept(project), ...(project.where ? [project.where] : [])];
}

export function itemLine(item: Item, now: number): string[] {
  const parts: string[] = [];
  if (item.copy) parts.push(t('item.inCopy', { copy: item.copy }));
  if (item.kind === 'copies' && item.app) parts.push(t('item.madeBy', { app: APPS[item.app] }));
  if (item.kind === 'chats' && item.count > 0) parts.push(t('counts.chats', plural(item.count)));
  if (item.kind === 'temp' && item.count > 0) parts.push(t('counts.files', plural(item.count)));
  if (item.lastChanged !== null) parts.push(t('item.changed', { when: ago(item.lastChanged, now) }));
  return parts;
}

export function extrasLine(item: Item): string | null {
  if (item.kind !== 'copies' || item.count === 0) return null;
  const more = item.count - item.extras.length;
  const names = more > 0 ? [...item.extras, t('item.moreExtras', { n: number(more) })] : item.extras;
  return t('item.extras', { ...plural(item.count), names: list(names) });
}

export function reason({ keep, app }: Item): string | null {
  if (keep === null) return null;
  if (keep === 'onlyInApp') return app ? t('keep.onlyInApp', { app: APPS[app] }) : t('keep.onlyInSomeApp');
  return t(`keep.${keep}`);
}

export const question = (item: Item) =>
  t('question', { path: item.path, project: item.project, reason: reason(item) ?? '' });
