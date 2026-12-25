import { bytesOf, type Inside } from './choose';
import { t } from './i18n';
import type { Item, Kind } from './model';

export const KINDS: Kind[] = ['packages', 'copies', 'temp', 'branches', 'caches', 'downloads', 'recycled', 'chats'];

/** Can be anything that a person has, so no AI hears of it. The core leaves it out too. */
export const isPrivate = (kind: Kind) => kind === 'downloads' || kind === 'recycled';

/**
 * What the headline and the ages count. Chats are only shown. Nobody can say of private things that they are leftovers,
 * and what a cleanup puts into the Recycle Bin would count twice. Tools still use what they downloaded, and fill that
 * space again.
 */
export const isLeftover = (kind: Kind) => kind !== 'chats' && kind !== 'caches' && !isPrivate(kind);

/** The heading that an item belongs to. */
export const projectName = ({ kind, project }: Item) =>
  kind === 'downloads'
    ? t(`headings.${project as 'installers' | 'archives' | 'other'}`)
    : kind === 'temp' && project === ''
      ? t('headings.unknown')
      : project;

/** Only what changed more than this many days ago; 0 shows everything. */
export type MinDays = 0 | 7 | 30;

interface Totals {
  items: Item[];
  /** What cleaning up would free. Items that have to stay or need a look first never count. */
  free: number;
  /**
   * What a tick on the row chooses: `free`, and for copies also the packages inside, which go along. Those count in
   * their own group too, so never add the groups up.
   */
  bytes: number;
  freeCount: number;
  /** Items to look at first, and what ticking all of them would choose. */
  lookCount: number;
  lookBytes: number;
  keptCount: number;
}

export interface Project extends Totals {
  key: string;
  name: string;
  /** Set only when another project in the same group has the same name. */
  where: string | null;
}

export interface Group extends Totals {
  kind: Kind;
  projects: Project[];
}

const DAY = 24 * 60 * 60 * 1000;

/** An item as the list shows it. `lookInside` are the packages in a copy that need a look first. */
export type Listed = Item & { lookInside?: Item[] };

/** New files can exist nowhere else, also in packages that go along with a copy. */
export const looksFirst = (item: Listed) => item.keep === null && (item.newFiles > 0 || !!item.lookInside?.length);

const isFree = (item: Item) => item.keep === null && !looksFirst(item);

/** What cleaning up the leftovers would free. */
export const freeBytes = (items: Item[]) => bytesOf(items.filter((item) => isLeftover(item.kind) && isFree(item)));

/** `drive` is a name such as "C:". */
export const isOnDrive = ({ path }: Item, drive: string) => path.toUpperCase().startsWith(`${drive.toUpperCase()}\\`);

/** Packages are as new as their project: they keep their old dates while somebody works in it every day. */
export const changedAt = ({ lastChanged, projectChanged }: Item) =>
  lastChanged === null ? null : Math.max(lastChanged, projectChanged ?? 0);

/**
 * An item without a date is left out of the older-than filters, because its age is not known. A copy is as new as
 * the packages inside it: ticking it takes them along, and nothing hidden may go. Downloads of tools show at every age,
 * because a tool in daily use keeps them new, and no age says that they are not needed.
 */
export function filterByAge(items: Item[], days: MinDays, now: number, inside: Inside) {
  const isOld = (item: Item) => {
    const changed = changedAt(item);
    return changed !== null && changed < now - days * DAY;
  };
  return days === 0 ? items : items.filter((item) => item.kind === 'caches' || (isOld(item) && (inside.get(item.id) ?? []).every(isOld)));
}

function groupBy<T, Key>(values: T[], keyOf: (value: T) => Key): Map<Key, T[]> {
  const groups = new Map<Key, T[]>();
  for (const value of values) {
    const key = keyOf(value);
    const group = groups.get(key);
    if (group) group.push(value);
    else groups.set(key, [value]);
  }
  return groups;
}

/** What goes with these items, or stays with them: a copy goes whole or not at all. Each item counts once. */
export function bytesWithPackages(items: Item[], inside: Inside): number {
  return bytesOf([...new Set(items.flatMap((item) => [item, ...(inside.get(item.id) ?? [])]))]);
}

function totals(items: Item[], inside: Inside): Totals {
  const look = items.filter(looksFirst);
  const free = items.filter(isFree);
  return {
    items,
    free: bytesOf(free),
    bytes: bytesWithPackages(free, inside),
    freeCount: free.length,
    lookCount: look.length,
    lookBytes: bytesWithPackages(look, inside),
    keptCount: items.length - free.length - look.length,
  };
}

const rank = (item: Item) => (item.keep !== null ? 2 : looksFirst(item) ? 1 : 0);

const compareItems = (inside: Inside) => {
  const all = (item: Item) => bytesWithPackages([item], inside);
  return (a: Item, b: Item) => rank(a) - rank(b) || all(b) - all(a) || a.name.localeCompare(b.name);
};

/** What needs a look counts too, or 20 GB of it could be the last row. */
const compareProjects = (a: Project, b: Project) =>
  b.bytes + b.lookBytes - (a.bytes + a.lookBytes) ||
  b.freeCount - a.freeCount ||
  b.lookCount - a.lookCount ||
  b.keptCount - a.keptCount ||
  a.name.localeCompare(b.name);

const keyOf = (item: Item) => item.projectPath || item.project;

function projectsOf(items: Item[], among: Item[], inside: Inside): Project[] {
  const byKey = groupBy(items, keyOf);
  const projects = [...byKey].map(([key, own]) => ({
    ...totals(own.sort(compareItems(inside)), inside),
    key,
    name: projectName(own[0]),
    where: null as string | null,
  }));
  const keys = new Map<string, Set<string>>();
  for (const item of among) {
    const name = projectName(item);
    keys.set(name, (keys.get(name) ?? new Set()).add(keyOf(item)));
  }
  for (const project of projects) if (keys.get(project.name)!.size > 1) project.where = project.key;
  return projects.sort(compareProjects);
}

/** Rows that nobody could tell apart by name. */
export const sameNames = (items: Item[]) =>
  new Set([...groupBy(items, (item) => `${item.name}\n${item.copy ?? ''}`).values()].filter((own) => own.length > 1).flat());

/** `among` also has what a search hides: a project keeps its place when only its namesake is hidden. */
export function groupItems(items: Item[], among = items, inside: Inside = new Map()): Group[] {
  const byKind = groupBy(items, (item) => item.kind);
  const amongByKind = groupBy(among, (item) => item.kind);
  return KINDS.map((kind) => {
    const own = byKind.get(kind) ?? [];
    return { ...totals(own, inside), kind, projects: projectsOf(own, amongByKind.get(kind) ?? [], inside) };
  });
}
