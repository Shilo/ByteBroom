// Invented data for `npm run dev` in a normal browser. Never part of a build.
// Try ?sample=few, empty, kept, or fail. The default is about as much as a busy PC has.
import type { App, Item, Keep, Kind, ScanEvent } from './model';

const MB = 1024 ** 2;
const DAY = 24 * 60 * 60 * 1000;
const PROJECTS = [
  'paper-lantern', 'tidepool', 'kettle-api', 'mossgarden', 'orbit-notes', 'plum-weather', 'tin-robot',
  'harbor-map', 'velvet-chess', 'cloud-pantry', 'quiet-metronome', 'lemon-invoice', 'fox-and-ferry', 'inkwell',
];
const TASKS = ['login-page', 'fix-search', 'dark-mode', 'faster-start', 'new-icons', 'export-pdf', 'map-zoom'];
const KEEPS: Keep[] = [
  'edits', 'hiddenEdits', 'looseCommits', 'linked', 'unfinished', 'innerProject', 'locked', 'busy', 'unknown', 'unchecked',
];

let nextId = 0;
let seed = 7;
const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
const pick = <T>(from: T[]) => from[Math.floor(random() * from.length)];
// The first projects get most of the items, as on a real PC.
const project = () => PROJECTS[Math.floor(random() ** 2.2 * PROJECTS.length)];

function item(kind: Kind, name: string, owner: string, bytes: number, more: Partial<Item> = {}): Item {
  const projectPath = `C:\\Projects\\${owner}`;
  return {
    id: nextId++,
    kind,
    name,
    copy: null,
    project: owner,
    projectPath,
    path: `${projectPath}\\${name}`,
    bytes: Math.round(bytes),
    count: 0,
    newFiles: 0,
    extras: [],
    lastChanged: Date.now() - random() ** 2 * 120 * DAY,
    app: null,
    keep: null,
    ...more,
  };
}

function copy(index: number, keep: Keep | null): Item {
  const extras = random() < 0.5 ? ['.env', 'notes.md', 'data/sample.json'] : [];
  return item('copies', `${pick(TASKS)}-${index}`, project(), random() ** 2 * 900 * MB, {
    app: pick<App>(['t3', 'claude', 'codex']),
    keep,
    extras,
    count: extras.length && 3 + Math.floor(random() * 40),
    lastChanged: keep === 'busy' ? Date.now() : Date.now() - random() ** 2 * 90 * DAY,
  });
}

const inApp = (app: App, name: string, bytes: number) =>
  item('chats', 'All chats', name, bytes, { app, projectPath: '', path: 'C:\\AppData\\chats', keep: 'onlyInApp' });

function busyPc(): Item[] {
  const items: Item[] = [];
  for (let i = 0; i < 1700; i++) {
    const folder = pick(['node_modules', 'dist', 'target', '.next', 'packages/web/node_modules', 'tools/build']);
    items.push(item('packages', folder, project(), random() ** 4 * 130 * MB, {
      copy: random() < 0.4 ? `${pick(TASKS)}-${i}` : null,
    }));
  }
  for (let i = 0; i < 75; i++) items.push(copy(i, i % 9 < 5 ? null : KEEPS[(i * 3) % KEEPS.length]));
  for (let i = 0; i < 240; i++) items.push(item('branches', `agent/${pick(TASKS)}-${i}`, project(), 0));
  items.push(
    item('branches', 'agent/a-very-long-branch-name-that-an-agent-made-up-while-it-was-fixing-the-search-page', 'tidepool', 0),
    // Two projects with the same name.
    item('packages', 'node_modules', 'inkwell', 410 * MB, { projectPath: 'D:\\Archive\\inkwell' }),
  );
  for (let i = 0; i < 60; i++)
    items.push(
      item('temp', `scratch-${i}`, pick(['Claude Code', 'T3 Code']), random() ** 2 * 380 * MB, {
        projectPath: '',
        count: 1 + Math.floor(random() * 900),
        keep: i % 20 === 0 ? 'innerProject' : null,
      }),
    );
  for (let i = 0; i < 300; i++)
    items.push(
      item('chats', i % 3 ? `${pick(PROJECTS)}-${i}` : `2026-${String(1 + (i % 12)).padStart(2, '0')}`, i % 3 ? 'Claude Code' : 'Codex',
        random() ** 2 * 190 * MB, { projectPath: '', count: 1 + Math.floor(random() * 60), app: i % 3 ? 'claude' : 'codex' }),
    );
  items.push(inApp('t3', 'T3 Code', 2100 * MB), inApp('openCode', 'OpenCode', 340 * MB));
  return items.sort(() => random() - 0.5);
}

const recent = { lastChanged: Date.now() - 2 * DAY };
const few = () => [
  item('packages', 'node_modules', 'tidepool', 612 * MB, recent),
  item('packages', 'target', 'kettle-api', 1900 * MB, recent),
  { ...copy(1, null), ...recent },
  { ...copy(2, 'edits'), ...recent },
];

const samples: Record<string, () => Item[]> = {
  few,
  fail: few,
  empty: () => [],
  kept: () => KEEPS.map((keep, index) => copy(index, keep)),
};

export async function scan(onEvent: (event: ScanEvent) => void): Promise<void> {
  const wait = () => new Promise((done) => setTimeout(done, 80));
  const name = new URLSearchParams(location.search).get('sample') ?? '';
  const items = (samples[name] ?? busyPc)();
  const batch = Math.ceil(items.length / 60) || 1;
  for (let step = 1; step <= 60; step++) {
    await wait();
    if (step <= 30) onEvent({ type: 'progress', folders: step * 5321 });
    else onEvent({ type: 'checking', done: (step - 30) * 14, total: 420 });
    const found = items.slice((step - 1) * batch, step * batch);
    if (found.length) onEvent({ type: 'items', items: found });
    if (name === 'fail' && step === 30) throw 'the disk was removed';
  }
  const unreadable = name === 'empty' ? [] : ['C:\\Projects\\old-backup', 'D:\\Archive\\locked'];
  const drives = [{ name: 'C:', free: 122.4 * 1024 * MB }, { name: 'D:', free: 804 * 1024 * MB }];
  onEvent({ type: 'done', summary: { drives, unreadable } });
}

export async function openFolder(path: string): Promise<void> {
  if (path.endsWith('target')) throw 'not a folder';
  console.info('Open folder', path);
}
