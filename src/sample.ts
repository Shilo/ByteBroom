// Invented data for `npm run dev` in a normal browser. Never part of a build.
// Try ?sample=few, one, many, kept, new, empty, fail, old, cleanfail, or noai. The default is about as much as a busy PC has:
// 1,700 packages. "many" adds 1,000 items that have to stay. "one" has one project in each group, "new" only new things.
// Add &update=0.3.0 for a newer version.
import { packagesInside } from './choose';
import { changedAt, isLeftover, isPrivate } from './groups';
import type { Adviser, App, CleanEvent, Cleaned, Drive, Hint, Item, Keep, Kind, Review, ScanEvent, ScratchReport, Space, Spot } from './model';

const MB = 1024 ** 2;
const DAY = 24 * 60 * 60 * 1000;

export async function inspectScratch(path: string): Promise<ScratchReport> {
  if (!/^[a-z]:[\\/].+/i.test(path)) throw new Error('Expected a local folder');
  const now = Date.now();
  return {
    folder: { name: path, bytes: 820 * MB, lastChanged: now, git: 'inside', partial: false },
    children: [
      { name: 'theme-review', bytes: 500 * MB, lastChanged: now, git: 'none', partial: false },
      { name: 'weekend-build', bytes: 320 * MB, lastChanged: now - 5 * DAY, git: 'data', partial: false },
    ],
  };
}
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
    path: `${projectPath}\\${name.replaceAll('/', '\\')}`,
    bytes: Math.round(bytes),
    count: 0,
    newFiles: 0,
    extras: [],
    lastChanged: Date.now() - random() ** 2 * 120 * DAY,
    projectChanged: kind === 'packages' ? Date.now() - random() ** 2 * 120 * DAY : null,
    app: null,
    keep: null,
    ...more,
  };
}

function copy(index: number, keep: Keep | null): Item {
  const extras = random() < 0.5 ? ['.env', 'notes.md', 'data/sample.json'] : [];
  const newFiles = index % 5 === 3 ? 1 + index * 12 : 0;
  const news = Array.from({ length: Math.min(newFiles, 200 - extras.length) }, (_, n) => `src/drafts/page-${n + 1}.ts`);
  const name = index === 20 ? 'keep-the-search-results-from-jumping-when-the-panel-gets-narrow-and-wide-again-20' : `${pick(TASKS)}-${index}`;
  const owner = project();
  return item('copies', name, owner, random() ** 2 * 900 * MB, {
    app: pick<App>(['t3', 'claude', 'codex']),
    path: `C:\\Users\\sam\\.t3\\worktrees\\${owner}\\${name}`,
    keep,
    newFiles,
    extras: [...news, ...extras],
    count: newFiles + (extras.length && 3 + Math.floor(random() * 40)),
    lastChanged: keep === 'busy' ? Date.now() : Date.now() - random() ** 2 * 90 * DAY,
  });
}

/** Finished files in a build folder, or a person's own file between downloaded ones. */
const finished = (name: string, extras: string[], owner?: Item): Partial<Item> => ({
  name,
  newFiles: extras.length,
  extras,
  ...(owner && { copy: owner.name, path: `${owner.path}\\${name.replaceAll('/', '\\')}` }),
});

/** What needs a look first, in every form. */
function lookFirst(owner: string): Item[] {
  const old = { lastChanged: Date.now() - 52 * DAY, projectChanged: null };
  const holder = { ...copy(1, null), name: 'package-the-app', project: owner, newFiles: 0, extras: [], count: 0, ...old };
  holder.path = `C:\\Users\\sam\\.codex\\worktrees\\${owner}\\package-the-app`;
  const news = Array.from({ length: 57 }, (_, n) => `src/drafts/page-${n + 1}.ts`);
  return [
    item('packages', '', owner, 420 * MB, { ...old, ...finished('src-tauri/target', ['release/bundle/nsis/tidepool-setup.exe']) }),
    item('packages', '', owner, 96 * MB, { ...old, ...finished('.venv', ['clean_photos.py', 'rename_all.py']) }),
    item('copies', 'login-page-63', owner, 34 * MB, { ...old, app: 'claude', newFiles: 57, count: 57, extras: news }),
    holder,
    item('packages', '', owner, 310 * MB, { ...old, ...finished('build', ['app/outputs/flutter-apk/app-release.apk'], holder) }),
  ];
}

/** What is in the Recycle Bin, as the core describes it. `folder` is where it was before. */
const recycled = (name: string, folder: string, bytes: number, days: number, more: Partial<Item> = {}): Item =>
  item('recycled', name, folder.split('\\').at(-1)!, bytes, {
    projectPath: folder,
    path: `C:\\$Recycle.Bin\\S-1-5-21\\$R${nextId}`,
    count: 1,
    lastChanged: Date.now() - days * DAY,
    projectChanged: null,
    ...more,
  });

const download = (name: string, project: 'installers' | 'archives' | 'other', bytes: number, days: number, more: Partial<Item> = {}): Item =>
  item('downloads', name, project, bytes, {
    projectPath: '',
    path: `C:\\Users\\sam\\Downloads\\${name}`,
    count: 1,
    newFiles: Number(project !== 'installers'),
    lastChanged: Date.now() - days * DAY,
    projectChanged: null,
    ...more,
  });

const downloads = () => [
  download('docker-desktop-setup.exe', 'installers', 590 * MB, 64),
  download('node-v24.msi', 'installers', 31 * MB, 38),
  download('fonts.zip', 'archives', 84 * MB, 47),
  download('dataset-2026.tar.gz', 'archives', 1300 * MB, 90),
  download('tidepool-invoice.pdf', 'other', 2 * MB, 120),
  download('plum-weather-photos', 'other', 2700 * MB, 210, { count: 412, newFiles: 412 }),
  download('kettle-api', 'other', 48 * MB, 75, { count: 320, newFiles: 320, keep: 'innerProject' }),
];

const bin = () => [
  recycled('harbor-trip.mp4', 'C:\\Users\\sam\\Videos', 4300 * MB, 41),
  recycled('screen-recordings', 'C:\\Users\\sam\\Videos', 1900 * MB, 72, { count: 38 }),
  recycled('plum-weather-old', 'C:\\Projects', 640 * MB, 55, { newFiles: 1, extras: ['plum-weather-old'], count: 912 }),
  recycled('photo-export.zip', 'C:\\Users\\sam\\Downloads', 780 * MB, 33),
  recycled('setup.exe', 'C:\\Users\\sam\\Downloads', 96 * MB, 12),
  recycled('login-page-4 (ByteBroom)', 'C:\\Users\\sam\\.t3\\worktrees\\tidepool', 310 * MB, 2, { newFiles: 1, extras: ['login-page-4 (ByteBroom)'], count: 455 }),
  recycled('notes.txt', 'C:\\Users\\sam\\Desktop', 4000, 90),
];

/** What programs left in the Temp folder. Nobody knows who made the last one. */
const leftovers = () => [
  ...['3bdbeocg.r4m', 'k0nhkwvg.q2d', 'u1xutt1r.pan'].map((name, index) => left(name, 'Visual Studio', 177 * MB, 3 + index)),
  left('flutter_tools.a1b2c3', 'Flutter', 310 * MB, 5),
  left('export-7f3a', '', 640 * MB, 9, { newFiles: 214 }),
];

const left = (name: string, project: string, bytes: number, days: number, more: Partial<Item> = {}) =>
  item('temp', name, project, bytes, {
    projectPath: '',
    path: `${TEMP}\\${name}`,
    count: 214,
    lastChanged: Date.now() - days * DAY,
    ...more,
  });

const TEMP = 'C:\\Users\\sam\\AppData\\Local\\Temp';

const caches = () => [
  cache('_cacache', 'npm', 'AppData\\Local\\npm-cache\\_cacache', 4100 * MB, 0),
  cache('8.14', 'Gradle', '.gradle\\caches\\8.14', 2900 * MB, 4),
  cache('gradle-8.11.1-all', 'Gradle', '.gradle\\wrapper\\dists\\gradle-8.11.1-all', 460 * MB, 71),
  cache('system.text.json 9.0.0', 'NuGet', '.nuget\\packages\\system.text.json\\9.0.0', 6 * MB, 18),
  cache('skiasharp.nativeassets 3.1.1', 'NuGet', '.nuget\\packages\\skiasharp.nativeassets\\3.1.1', 380 * MB, 44),
];

const cache = (name: string, tool: string, path: string, bytes: number, days: number) =>
  item('caches', name, tool, bytes, { projectPath: '', path: `C:\\Users\\sam\\${path}`, lastChanged: Date.now() - days * DAY });

const inApp = (app: App, name: string, bytes: number) =>
  item('chats', 'All chats', name, bytes, { app, projectPath: '', path: 'C:\\AppData\\chats', keep: 'onlyInApp' });

const inCopy = (owner: Item, name: string, bytes: number, keep: Keep | null = null) =>
  item('packages', name, owner.project, bytes, {
    copy: owner.name,
    path: `${owner.path}\\${name.replaceAll('/', '\\')}`,
    lastChanged: owner.lastChanged,
    projectChanged: null,
    keep,
  });

export function busyPc(): Item[] {
  const items: Item[] = lookFirst('paper-lantern');
  const copies = Array.from({ length: 75 }, (_, i) => copy(i, i % 9 < 5 ? null : KEEPS[(i * 3) % KEEPS.length]));
  items.push(...copies);
  for (let i = 0; i < 1700; i++) {
    const folder = pick(['node_modules', 'target', 'build', '.venv', 'packages/web/node_modules', 'src-tauri/target']);
    const bytes = random() ** 4 * 130 * MB;
    items.push(random() < 0.4 ? inCopy(pick(copies), `app-${i}/${folder}`, bytes) : item('packages', folder, project(), bytes));
  }
  for (let i = 0; i < 240; i++) items.push(item('branches', `agent/${pick(TASKS)}-${i}`, project(), 400));
  items.push(
    item('branches', 'agent/a-very-long-branch-name-that-an-agent-made-up-while-it-was-fixing-the-search-page', 'tidepool', 400),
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
  items.push(...leftovers(), ...caches(), ...downloads(), ...bin(), inApp('t3', 'T3 Code', 2100 * MB), inApp('openCode', 'OpenCode', 340 * MB));
  // Most of the space is new, so the three ages differ as much as they do on a real PC.
  for (const own of items) {
    const days = (Date.now() - changedAt(own)!) / DAY;
    if (isLeftover(own.kind)) own.bytes = Math.round(own.bytes * (days > 30 ? 0.3 : days > 7 ? 0.75 : 1.6));
  }
  return items.sort(() => random() - 0.5);
}

const recent = { lastChanged: Date.now() - 34 * DAY, projectChanged: null };
const few = () => [
  item('packages', 'node_modules', 'tidepool', 612 * MB, recent),
  item('packages', 'target', 'kettle-api', 1900 * MB, recent),
  ...[copy(1, null), copy(3, null), copy(2, 'edits'), copy(4, null)].flatMap((owner, index) => [
    { ...owner, ...recent },
    // The last copy has to stay because of its packages.
    { ...inCopy(owner, 'node_modules', 240 * MB, index === 3 ? 'linked' : null), ...recent },
  ]),
  ...lookFirst('tidepool'),
  ...leftovers(),
  ...caches(),
  ...downloads(),
  ...bin(),
];

/** Each group has one project, and Git has 98 finished branches in it. */
const one = () => [
  ...few().map((own) => ({ ...own, project: 'tidepool', projectPath: 'C:\\Projects\\tidepool' })),
  ...Array.from({ length: 97 }, (_, i) => item('branches', `agent/${TASKS[i % 7]}-${i}`, 'tidepool', 400, recent)),
  item('branches', 'agent/a-very-long-branch-name-that-an-agent-made-up-while-it-was-fixing-the-search-page', 'tidepool', 400, recent),
];

const many = () => [
  ...busyPc(),
  ...Array.from({ length: 1000 }, (_, i) =>
    item('packages', `packages/part-${i}/node_modules`, 'tidepool', random() ** 4 * 90 * MB, { ...recent, keep: KEEPS[i % KEEPS.length] }),
  ),
];

/** Everything that could go is newer than the safest age. */
const fresh = () => few().filter(({ kind }) => !isPrivate(kind)).map((own) => ({ ...own, lastChanged: Date.now() - 3 * DAY, projectChanged: null }));

const samples: Record<string, () => Item[]> = {
  few,
  one,
  many,
  new: fresh,
  fail: few,
  old: few,
  cleanfail: few,
  empty: () => [],
  kept: () => KEEPS.map((keep, index) => copy(index, keep)),
};

const sampleName = () => new URLSearchParams(location.search).get('sample') ?? '';
const GB = 1024 * MB;
const drive = (name: string, free: number, total: number): Drive => ({ name, free: free * GB, total: total * GB });
const drives = [drive('C:', 122.4, 953), drive('D:', 804, 1863), drive('E:', 8.2, 465), drive('F:', 1860, 3726)];
const drivesNow = () => structuredClone(drives.slice(0, { one: 1, many: 4 }[sampleName()] ?? 2));
export const freeSpace = async (): Promise<Drive[]> => drivesNow();

/** The biggest projects, apps, and disks of this PC. */
function spaceOf(items: Item[]): Space {
  const home = 'C:\\Users\\sam';
  const spot = (name: string, path: string, gigabytes: number, parts: [name: string, share: number][] = [], hint: Hint | null = null): Spot => ({
    name,
    path,
    bytes: gigabytes * GB,
    parts: parts.map(([own, share]) => ({ name: own, bytes: gigabytes * share * GB })),
    hint,
  });
  const [first, second] = [...new Set(items.filter(({ kind }) => kind === 'packages').map(({ project }) => project))];
  const project = (name: string | undefined, gigabytes: number) =>
    name ? [spot(name, `C:\\Projects\\${name}`, gigabytes, [['target', 0.7], ['web\\node_modules', 0.2]])] : [];
  return {
    days: 7,
    newBytes: 38.4 * GB,
    new: [
      ...project(first, 11.2),
      spot('Temp', TEMP, 9.6, [['claude', 0.4], ['export-7f3a', 0.07]]),
      ...project(second, 5.1),
      spot('Claude Code', `${home}\\.claude`, 3.8, [['projects', 0.9]]),
      spot('npm-cache', `${home}\\AppData\\Local\\npm-cache`, 2.2, [['_cacache', 0.8], ['_npx', 0.2]]),
    ],
    bytes: 412 * GB,
    biggest: [
      spot('Pictures', `${home}\\Pictures`, 96, [['2025', 0.4], ['2024', 0.3]]),
      ...project(first, 31),
      spot('Docker', `${home}\\AppData\\Local\\Docker\\wsl`, 23, [], 'docker'),
      spot('Ubuntu', `${home}\\AppData\\Local\\wsl\\{5a1c0c2e}`, 21.5, [], 'linux'),
      spot('Android', `${home}\\AppData\\Local\\Android\\Sdk\\system-images`, 16.6, [], 'android'),
      spot('Temp', TEMP, 12.4, [['claude', 0.4]]),
    ],
  };
}

let scanned: Item[] = [];
let stopped = false;

export async function scan(onEvent: (event: ScanEvent) => void): Promise<void> {
  const wait = () => new Promise((done) => setTimeout(done, 80));
  const name = sampleName();
  const items = (samples[name] ?? busyPc)();
  scanned = items;
  const batch = Math.ceil(items.length / 60) || 1;
  for (let step = 1; step <= 60; step++) {
    await wait();
    if (step <= 30) onEvent({ type: 'progress', folders: step * 5321 });
    else onEvent({ type: 'checking', done: (step - 30) * 14, total: 420 });
    if (step === 30 && name !== 'empty') onEvent({ type: 'space', space: spaceOf(items) });
    const found = items.slice((step - 1) * batch, step * batch);
    if (found.length) onEvent({ type: 'items', items: found });
    if (name === 'fail' && step === 30) throw 'the disk was removed';
  }
  const unreadable = name === 'empty' ? [] : ['C:\\Projects\\old-backup', 'D:\\Archive\\locked'];
  onEvent({ type: 'done', summary: { unreadable } });
}

/** The third of each kind stays, so that every reason can be seen. */
const TROUBLE: Partial<Record<Kind, Partial<Record<number, Keep>>>> = {
  packages: { 2: 'inUse' },
  temp: { 2: 'binFull' },
  copies: { 2: 'changed', 4: 'failed' },
  recycled: { 2: 'inUse' },
};
const ORDER: Kind[] = ['recycled', 'packages', 'caches', 'temp', 'copies', 'downloads', 'branches'];

export async function clean(ids: number[], onEvent: (event: CleanEvent) => void): Promise<void> {
  stopped = false;
  const before = drivesNow();
  if (sampleName() === 'old') {
    for (let step = 1; step <= 30 && !stopped; step++) {
      await new Promise((done) => setTimeout(done, 100));
      onEvent({ type: 'looking', folders: step * 5321 });
    }
    onEvent({ type: 'looked' });
  }
  const chosen = ORDER.flatMap((kind) => scanned.filter((item) => item.kind === kind && ids.includes(item.id)));
  const inside = packagesInside(scanned);
  const results = new Map<number, Cleaned>();
  const seen: Partial<Record<Kind, number>> = {};
  for (const [index, { id, kind, name, bytes }] of chosen.entries()) {
    if (index % Math.ceil(chosen.length / 80) === 0) await new Promise((done) => setTimeout(done, 80));
    if (stopped) break;
    if (sampleName() === 'cleanfail' && index === 2) throw 'the disk was removed';
    const turn = (seen[kind] = (seen[kind] ?? -1) + 1);
    const held = inside.get(id)?.map((own) => results.get(own.id)?.keep).find(Boolean);
    const keep = held ?? TROUBLE[kind]?.[turn] ?? null;
    const isBinned = kind === 'copies' || kind === 'temp' || kind === 'downloads';
    const freed = keep === null && !isBinned ? bytes : 0;
    const binned = keep === null && isBinned ? bytes : 0;
    const result = { id, freed, binned, keep, left: keep === 'failed' ? `C:\\Projects\\${name} (ByteBroom)` : null };
    results.set(id, result);
    drives[0].free += freed;
    onEvent({ type: 'cleaned', result });
  }
  const moved = scanned.filter(({ id }) => results.get(id)?.binned);
  scanned = scanned.filter(({ id }) => results.get(id)?.keep !== null);
  // A new number for each, as the core does it.
  const now = [
    ...scanned.filter(({ kind }) => kind === 'recycled').map((own) => ({ ...own, id: nextId++ })),
    ...moved.map(({ kind, name, path, bytes, count }) =>
      recycled(kind === 'downloads' ? name : `${name} (ByteBroom)`, path.slice(0, path.lastIndexOf('\\')), bytes, 0, { count, newFiles: Number(kind === 'copies'), extras: [name] })),
  ];
  scanned = [...scanned.filter(({ kind }) => kind !== 'recycled'), ...now];
  onEvent({ type: 'done', before, drives: drivesNow(), recycled: now });
}

export async function stopCleaning(): Promise<void> {
  stopped = true;
}

const keys = new Set<Adviser>();
export const findAdvisers = async (): Promise<Adviser[]> => [
  ...(sampleName() === 'noai' ? [] : (['claude', 'codex'] as const)),
  ...keys,
];

export async function setKey(adviser: Adviser, key: string | null): Promise<void> {
  if (key === null) keys.delete(adviser);
  else if (/^[!-~]+$/.test(key.trim())) keys.add(adviser);
  else throw 'this is no API key';
}

/** They find something, unless one was asked before. Codex and OpenAI do not answer. */
let asked = false;
export async function askAdviser(adviser: Adviser, ids: number[], full: boolean): Promise<Review> {
  await new Promise((done) => setTimeout(done, 1500));
  if (adviser === 'codex' || adviser === 'openAiKey') throw 'the answer could not be read';
  const judged = scanned.filter(({ id, kind }) => ids.includes(id) && (kind === 'copies' || kind === 'temp'));
  const advice = judged.map(({ id, name }, index) =>
    !asked && index < 2
      ? { id, keep: true, why: `"${name}" sounds like something that you may still need.` }
      : { id, keep: false, why: 'Only test output and logs, which the next test makes again.' },
  );
  asked = true;
  const seen = full ? { advice, read: 24, unread: 3 } : { advice: advice.filter(({ keep }) => keep), read: 0, unread: 0 };
  return { ...seen, unasked: 0 };
}

export async function openFolder(path: string): Promise<void> {
  if (path.endsWith('target')) throw 'not a folder';
  console.info('Open folder', path);
}

export async function openBin(): Promise<void> {
  console.info('Open the Recycle Bin');
}

export async function openTerms(): Promise<void> {
  console.info('Open the terms');
}

export async function findUpdate(): Promise<string | null> {
  await new Promise((done) => setTimeout(done, 1500));
  return new URLSearchParams(location.search).get('update');
}

export async function openDownload(): Promise<void> {
  console.info('Open the download page');
}
