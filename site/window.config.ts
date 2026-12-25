import { existsSync, readdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import type { Plugin } from 'vite';

const app = resolve(import.meta.dirname, '../src');
const site = import.meta.dirname;
const previewDir = resolve(site, 'public/app');
const previews = 'virtual:window-previews';

export function windowDemoConfig(): Plugin {
  return {
    name: 'bytebroom-window-demo',
    enforce: 'pre',
    config: () => ({
      build: {
        rolldownOptions: {
          input: { site: resolve(site, 'index.html'), window: resolve(site, 'window.html') },
        },
      },
    }),
    transform(code, id) {
      if (resolve(id.split('?')[0]) !== resolve(app, 'sample.ts')) return null;
      const delay = 'const wait = () => new Promise((done) => setTimeout(done, 80));';
      if (!code.includes(delay)) this.error('The app sample scan delay changed. Update the preview adapter.');
      return {
        code: 'let previewHasScanned = false;\n' + code.replace(delay, `
  const animate = previewHasScanned;
  previewHasScanned = true;
  const wait = () => animate ? new Promise((done) => setTimeout(done, 80)) : Promise.resolve();`),
        map: null,
      };
    },
    load(id) {
      if (id !== '\0' + previews) return null;
      const names = existsSync(previewDir) ? readdirSync(previewDir).filter((name) => name.endsWith('.avif')) : [];
      return `export default ${JSON.stringify(names)};`;
    },
    resolveId(source, importer) {
      if (source === previews) return '\0' + previews;
      if (!importer || resolve(dirname(importer)) !== app) return null;
      if (source === './backend' || source === './i18n') {
        return resolve(site, 'src/window', source + '.ts');
      }
      return null;
    },
  };
}
