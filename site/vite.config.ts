import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createWhisper } from 'whisper-i18n';
import { defineConfig, type Plugin } from 'vite';
import { facts } from './src/facts';
import { heaps } from './src/scene/pile';
import { windowDemoConfig } from './window.config';

const at = (path: string) => resolve(import.meta.dirname, path);
const read = (path: string) => JSON.parse(readFileSync(at(path), 'utf8'));

/** Writes the English texts into the page, so that it is complete before any script runs. */
function texts(): Plugin {
  return {
    name: 'site-texts',
    transformIndexHtml: {
      order: 'pre',
      handler(html) {
        const whisper = createWhisper();
        whisper.addDictionary('en', read('locales/en.json'));
        const words = facts('en');
        const t = (key: string) => whisper.t(key as never, words).replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;');
        return html
          .replace(/<([\w-]+)([^>]*?) data-t="([\w.]+)"([^>]*)>/g, (_, tag, before, key, after) => `<${tag}${before} data-t="${key}"${after}>${t(key)}`)
          .replace(/ data-t-([\w-]+)="([\w.]+)"/g, (all, name, key) => `${all} ${name}="${t(key)}"`);
      },
    },
  };
}

/** Pours the heap from the measured sizes. The browser gets only where everything lies. */
function heap(): Plugin {
  const id = 'virtual:heaps';
  return {
    name: 'site-heap',
    resolveId: (source) => (source === id ? `\0${id}` : null),
    load(source) {
      if (source !== `\0${id}`) return null;
      this.addWatchFile(at('src/leftovers.json'));
      return `export default ${JSON.stringify(heaps(read('src/leftovers.json')))}`;
    },
  };
}

export default defineConfig({
  root: import.meta.dirname,
  // The site can live in any folder.
  base: './',
  plugins: [texts(), heap(), windowDemoConfig()],
  server: { host: 'localhost', port: 4172, strictPort: true, fs: { allow: ['..'] } },
  build: { target: ['chrome123', 'firefox121', 'safari17.5'], outDir: 'dist', emptyOutDir: true },
});
