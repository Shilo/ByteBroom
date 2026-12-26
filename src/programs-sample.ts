// Invented programs for `npm run dev` in a normal browser. Never part of a build.
// Try ?programs=many, stay, none, or fail. The default is what a PC shows after some days of work.
import type { Row, Shown, Stays, Stopped } from './programs-model';

const MB = 1024 ** 2;
const HOUR = 60 * 60 * 1000;
const STAYS: Stays[] = ['connected', 'new', 'window', 'chatInUse', 'otherChat', 'together', 'working', 'unchecked'];

let nextId = 0;
let last: Row[] = [];
let stopped = new Set<string>();

const row = (what: Row['what'], project: string | null, memory: number, hours: number, more: Partial<Row> = {}): Row => ({
  id: nextId++,
  what,
  count: 1,
  app: 'claude',
  project,
  runs: what === 'server' ? 'vite' : null,
  ports: what === 'server' ? [5173 + nextId] : [],
  memory: memory * MB,
  started: Date.now() - hours * HOUR,
  chatUsed: Date.now() - hours * 0.6 * HOUR,
  lookFirst: false,
  stays: null,
  ...more,
});

const apps: Shown['apps'] = [
  { app: 't3', memory: 5700 * MB, most: [['claude.exe', 8], ['node.exe', 19]] },
  { app: 'codex', memory: 640 * MB, most: [['codex.exe', 2]] },
];

const usual = () => [
  row('browser', 'paper-lantern', 2150, 5, { count: 6, app: 't3' }),
  row('server', 'tidepool', 1330, 19),
  row('browser', 'tidepool', 410, 26, { lookFirst: true }),
  row('server', 'kettle-api', 38, 52, { runs: 'server.js', ports: [3000, 3001], app: 't3' }),
  row('server', 'mossgarden', 260, 30, { stays: 'connected' }),
];

const samples: Record<string, () => Row[]> = {
  many: () => [
    row('browser', 'tidepool', 9800, 26, { count: 47, app: 't3' }),
    ...Array.from({ length: 24 }, (_, i) => row('server', i % 5 ? `project-with-a-rather-long-name-${i}` : null, 900 / (i + 1), 12 + i)),
    ...STAYS.map((stays) => row('server', 'orbit-notes', 120, 9, { stays })),
  ],
  stay: () => STAYS.map((stays, i) => row(i % 3 === 1 ? 'browser' : 'server', 'orbit-notes', 120, 9, { stays })),
  none: () => [],
};

const name = () => new URLSearchParams(location.search).get('programs') ?? '';
const wait = (time: number) => new Promise((done) => setTimeout(done, time));
const key = ({ what, project, runs, memory }: Row) => [what, project, runs, memory].join();

export async function lookAtPrograms(): Promise<Shown> {
  await wait(1000);
  if (name() === 'fail') throw 'Windows did not say what is running';
  last = (samples[name()] ?? usual)().filter((own) => !stopped.has(key(own)));
  return { rows: structuredClone(last), apps: name() === 'none' ? [] : apps };
}

/** One of the test browsers and every third row stay, so that every form of the result can be seen. */
export async function stopPrograms(ids: number[]): Promise<Stopped[]> {
  await wait(2000);
  if (name() === 'fail') throw 'Windows did not say what is running';
  return last
    .filter(({ id }) => ids.includes(id))
    .map((own, index) => {
      const stays = own.count > 1 ? 'connected' : index % 3 === 2 ? 'changed' : null;
      const count = stays ? own.count - 1 : own.count;
      if (!stays) stopped.add(key(own));
      return { id: own.id, count, memory: (own.memory / own.count) * count, stays };
    });
}
