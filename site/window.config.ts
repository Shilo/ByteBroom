import { dirname, resolve } from 'node:path';
import type { Plugin } from 'vite';

const app = resolve(import.meta.dirname, '../src');
const site = import.meta.dirname;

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
    resolveId(source, importer) {
      if (!importer || resolve(dirname(importer)) !== app) return null;
      if (source === './backend' || source === './i18n') {
        return resolve(site, 'src/window', source + '.ts');
      }
      return null;
    },
  };
}
