// Mirrors core/src/programs/shown.rs. Change both together.
import type { App } from './model';

export type Stays =
  | 'connected'
  | 'new'
  | 'window'
  | 'chatInUse'
  | 'otherChat'
  | 'together'
  | 'working'
  | 'unchecked'
  | 'changed'
  | 'refused';

export interface Row {
  id: number;
  what: 'browser' | 'server';
  count: number;
  app: App;
  project: string | null;
  runs: string | null;
  ports: number[];
  /** Memory, not disk space. Never add it to the bytes of an item. */
  memory: number;
  started: number;
  chatUsed: number | null;
  /** It has a window. "Stop all" leaves it out, and a person has to check that nobody uses it. */
  lookFirst: boolean;
  stays: Stays | null;
}

export interface OpenApp {
  app: App;
  memory: number;
  most: [name: string, count: number][];
}

export interface Shown {
  rows: Row[];
  apps: OpenApp[];
}

export interface Stopped {
  id: number;
  count: number;
  memory: number;
  stays: Stays | null;
}
