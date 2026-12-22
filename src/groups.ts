import type { Item, Kind } from './model';

export const KINDS: Kind[] = ['packages', 'copies', 'temp', 'branches', 'chats'];

/** Only what changed more than this many days ago; 0 shows everything. */
export type MinDays = 0 | 7 | 30;

interface Totals {
  items: Item[];
  /** What cleaning up would free. Items that have to stay never count. */
  free: number;
  freeCount: number;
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

/** An item without a date is left out of the older-than filters, because its age is not known. */
export const filterByAge = (items: Item[], days: MinDays, now: number) =>
  days === 0 ? items : items.filter((item) => item.lastChanged !== null && item.lastChanged < now - days * DAY);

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

function totals(items: Item[]): Totals {
  const free = items.filter((item) => item.keep === null);
  return {
    items,
    free: free.reduce((sum, item) => sum + item.bytes, 0),
    freeCount: free.length,
    keptCount: items.length - free.length,
  };
}

const compareItems = (a: Item, b: Item) =>
  Number(a.keep !== null) - Number(b.keep !== null) || b.bytes - a.bytes || a.name.localeCompare(b.name);

const compareProjects = (a: Project, b: Project) =>
  b.free - a.free || b.freeCount - a.freeCount || b.keptCount - a.keptCount || a.name.localeCompare(b.name);

function projectsOf(items: Item[]): Project[] {
  const byKey = groupBy(items, (item) => item.projectPath || item.project);
  const projects = [...byKey].map(([key, own]) => ({
    ...totals(own.sort(compareItems)),
    key,
    name: own[0].project,
    where: null as string | null,
  }));
  const names = groupBy(projects, (project) => project.name);
  for (const project of projects) if (names.get(project.name)!.length > 1) project.where = project.key;
  return projects.sort(compareProjects);
}

/** Rows that nobody could tell apart by name. */
export const sameNames = (items: Item[]) =>
  new Set([...groupBy(items, (item) => `${item.name}\n${item.copy ?? ''}`).values()].filter((own) => own.length > 1).flat());

export function groupItems(items: Item[]): Group[] {
  const byKind = groupBy(items, (item) => item.kind);
  return KINDS.map((kind) => {
    const own = byKind.get(kind) ?? [];
    return { ...totals(own), kind, projects: projectsOf(own) };
  });
}
