export type Theme = 'light' | 'dark';

// index.html reads the same key before the first paint.
const KEY = 'bytebroom-site-theme';
const system = matchMedia('(prefers-color-scheme: dark)');
const listeners = new Set<() => void>();

/** `undefined` while the page follows the system. */
export const chosenTheme = () => document.documentElement.dataset.theme as Theme | undefined;

export const theme = (): Theme => chosenTheme() ?? (system.matches ? 'dark' : 'light');

export function setTheme(choice: Theme | undefined) {
  if (choice) document.documentElement.dataset.theme = choice;
  else delete document.documentElement.dataset.theme;
  try {
    if (choice) localStorage.setItem(KEY, choice);
    else localStorage.removeItem(KEY);
  } catch {
    // Without storage, the choice lasts until the page is closed.
  }
  for (const listener of listeners) listener();
}

/** Runs after every change of the colors. */
export const onTheme = (listener: () => void) => void listeners.add(listener);

system.addEventListener('change', () => listeners.forEach((listener) => listener()));
