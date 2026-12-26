// Mirrors core/src/model.rs. Change both together.

export type Kind = 'packages' | 'copies' | 'temp' | 'branches' | 'caches' | 'downloads' | 'recycled' | 'chats';
export type App = 't3' | 'claude' | 'codex' | 'openCode';
export type Keep =
  | 'edits'
  | 'hiddenEdits'
  | 'looseCommits'
  | 'linked'
  | 'unfinished'
  | 'innerProject'
  | 'locked'
  | 'busy'
  | 'unknown'
  | 'onlyInApp'
  | 'unchecked'
  | 'changed'
  | 'inUse'
  | 'binFull'
  | 'tooBig'
  | 'noBin'
  | 'refused'
  | 'failed';

export interface Item {
  id: number;
  kind: Kind;
  name: string;
  copy: string | null;
  project: string;
  projectPath: string;
  path: string;
  bytes: number;
  count: number;
  newFiles: number;
  extras: string[];
  lastChanged: number | null;
  projectChanged: number | null;
  app: App | null;
  keep: Keep | null;
}

export interface Drive {
  name: string;
  free: number;
  total: number;
}

/** What only its own app can make smaller. */
export type Hint = 'docker' | 'linux' | 'android';

/** One place that takes up much space. */
export interface Spot {
  name: string;
  path: string;
  bytes: number;
  /** The biggest folders in it. Not all of them. */
  parts: { name: string; bytes: number }[];
  hint: Hint | null;
}

export interface Space {
  days: number;
  /** Files that arrived in these days and are still here. */
  newBytes: number;
  new: Spot[];
  bytes: number;
  biggest: Spot[];
}

export interface ScratchFolder {
  name: string;
  bytes: number;
  lastChanged: number | null;
  git: 'none' | 'inside' | 'data' | 'link';
  partial: boolean;
}

export interface ScratchReport {
  folder: ScratchFolder;
  children: ScratchFolder[];
}

export interface Summary {
  unreadable: string[];
}

export type ScanEvent =
  | { type: 'progress'; folders: number }
  | { type: 'checking'; done: number; total: number }
  | { type: 'space'; space: Space }
  | { type: 'items'; items: Item[] }
  | { type: 'done'; summary: Summary };

export interface Cleaned {
  id: number;
  freed: number;
  binned: number;
  keep: Keep | null;
  left: string | null;
}

/** An AI app on this PC, or an online service with the person's own API key. Mirrors core/src/advice.rs. */
export type Adviser = 'claude' | 'codex' | 'claudeKey' | 'openAiKey' | 'deepSeekKey';

/** What an AI says about an item. Mirrors core/src/advice.rs. */
export interface Advice {
  id: number;
  /** Whether a person should look at it again. */
  keep: boolean;
  why: string;
}

export interface Review {
  advice: Advice[];
  /** Files that it got to read. */
  read: number;
  /** Files that would be lost too, but that it did not see. */
  unread: number;
  /** Items in a part of the list for which there was no answer. */
  unasked: number;
}

export type CleanEvent =
  /** Only at the start and only with an old list: it is compared with the PC before the first item goes. */
  | { type: 'looking'; folders: number }
  | { type: 'looked' }
  | { type: 'cleaned'; result: Cleaned }
  /** `recycled` is what is in the Recycle Bin now, or null if that could not be read. */
  | { type: 'done'; before: Drive[]; drives: Drive[]; recycled: Item[] | null };
