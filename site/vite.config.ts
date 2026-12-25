import { readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createWhisper } from 'whisper-i18n';
import { defineConfig, type Plugin } from 'vite';
import { facts } from './src/facts';
import { heaps } from './src/scene/pile';
import { windowDemoConfig } from './window.config';

const at = (path: string) => resolve(import.meta.dirname, path);
const read = (path: string) => JSON.parse(readFileSync(at(path), 'utf8'));

/** Writes the English texts of the site (`data-t`) and of the app (`data-a`) into the page, so that it is complete before any script runs. */
function texts(): Plugin {
  return {
    name: 'site-texts',
    transformIndexHtml: {
      order: 'pre',
      handler(html) {
        const whisper = createWhisper();
        whisper.addDictionary('en', read('locales/en.json'));
        const words = facts('en');
        const app = createWhisper();
        app.addDictionary('en', read('../src/locales/en.json'));
        const safe = (text: string) => text.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;');
        const t = (key: string) => safe(whisper.t(key as never, words));
        return html
          .replace(/<([\w-]+)([^>]*?) data-t="([\w.]+)"([^>]*)>/g, (_, tag, before, key, after) => `<${tag}${before} data-t="${key}"${after}>${t(key)}`)
          .replace(/ data-a="([\w.]+)"([^>]*)>/g, (all, key) => `${all}${safe(app.t(key as never))}`)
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

/** How much each language weighs: its texts for the page and for the app's words, as they are downloaded. */
function weights(): Plugin {
  const id = 'virtual:weights';
  const bytes = (path: string) => Buffer.byteLength(JSON.stringify(read(path)));
  return {
    name: 'site-weights',
    resolveId: (source) => (source === id ? `\0${id}` : null),
    load(source) {
      if (source !== `\0${id}`) return null;
      const files = readdirSync(at('locales')).filter((name) => name.endsWith('.json'));
      return `export default ${JSON.stringify(Object.fromEntries(files.map((name) => [name.slice(0, -5), bytes(`locales/${name}`) + bytes(`../src/locales/${name}`)])))}`;
    },
  };
}

/** The app's own pictures, so that there is no second copy of them. The one for link previews keeps its name, because other pages point to it. */
const pictures = (): Plugin => ({
  name: 'site-pictures',
  configureServer(server) {
    // The build finds ../public/brand by itself. The browser asks for /public/brand.
    server.middlewares.use((request, _, next) => {
      if (request.url?.startsWith('/public/')) request.url = `/@fs/${at('..').replaceAll('\\', '/')}${request.url}`;
      next();
    });
  },
  generateBundle() {
    this.emitFile({ type: 'asset', fileName: 'og.png', source: readFileSync(at('../public/og.png')) });
  },
});

export default defineConfig({
  root: import.meta.dirname,
  // The site can live in any folder.
  base: './',
  plugins: [texts(), heap(), weights(), pictures(), windowDemoConfig()],
  server: { host: 'localhost', port: 4172, strictPort: true, fs: { allow: ['..'] } },
  build: { target: ['chrome123', 'firefox121', 'safari17.5'], outDir: 'dist', emptyOutDir: true },
});
