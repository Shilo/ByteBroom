// Measures what making this page left in the folder of the project, and writes it to src/leftovers.json.
// Run it by hand in the project copy where the site was made: node site/measure.mjs
// It only reads. A size is the sum of the lengths of all files, in bytes, which is how ByteBroom counts.
import { execFileSync } from 'node:child_process';
import { readdirSync, lstatSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '..');

/** Never follows a link. */
function size(path, skip = []) {
  const info = lstatSync(path);
  if (info.isSymbolicLink()) return 0;
  if (info.isFile()) return info.size;
  return readdirSync(path).reduce((sum, name) => (skip.includes(name) ? sum : sum + size(join(path, name))), 0);
}

/** Everything of one maker counts as one: "@rolldown/binding-win32-x64-msvc" belongs to "rolldown". */
const family = (name) => name.replace(/^@/, '').replace(/-(win32|linux|darwin)-.*$/, '');

const packages = new Map();
const modules = join(root, 'node_modules');
for (const name of readdirSync(modules)) {
  const key = name.startsWith('.') ? 'other' : family(name);
  packages.set(key, (packages.get(key) ?? 0) + size(join(modules, name)));
}

// The page is what the site's folder has in Git: its code, texts, fonts, and pictures.
const files = execFileSync('git', ['ls-files', '-z', 'site'], { cwd: root, encoding: 'utf8' }).split('\0').filter(Boolean);

const result = {
  measured: new Date().toISOString().slice(0, 10),
  how: 'Sum of file sizes in the project copy, by site/measure.mjs. ByteBroom itself was not run.',
  page: files.reduce((sum, file) => sum + size(join(root, file)), 0),
  copy: size(root, ['node_modules']),
  packages: Object.fromEntries([...packages].sort((a, b) => b[1] - a[1])),
};
writeFileSync(join(root, 'site/src/leftovers.json'), `${JSON.stringify(result, null, 2)}\n`);
console.log(result);
