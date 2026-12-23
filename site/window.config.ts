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
    load(id) {
      if (id !== '\0' + previews) return null;
      const names = existsSync(previewDir) ? readdirSync(previewDir).filter((name) => name.endsWith('.webp')) : [];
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
