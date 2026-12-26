import { duration, either, list, number, plural, size } from './format';
import { t } from './i18n';
import type { OpenApp, Row, Shown } from './programs-model';
import type { App } from './model';
import { appName } from './text';

export const mayStop = ({ rows }: Shown) => rows.filter(({ stays }) => stays === null);

/** What "Stop all" stops. */
export const withoutLook = (rows: Row[]) => rows.filter(({ lookFirst }) => !lookFirst);

export const memoryOf = (rows: { memory: number }[]) => rows.reduce((sum, { memory }) => sum + memory, 0);

export const countOf = (rows: { count: number }[]) => rows.reduce((sum, { count }) => sum + count, 0);

export function rowName({ what, count, project }: Row): string {
  if (what === 'browser') {
    const many = plural(count);
    return project === null ? t('programs.browser', many) : t('programs.browserFor', { ...many, project });
  }
  return project === null ? t('programs.server') : t('programs.serverFor', { project });
}

/** Where a server can be seen. */
export const rowPlace = ({ ports }: Row) => (ports.length > 0 ? list(ports.map((port) => `localhost:${port}`)) : '');

/** What tells one apart from another. Never a command line, because that can hold a password. */
export function rowLine({ count, runs, app, started, chatUsed }: Row, now: number): string[] {
  return [
    ...(runs ? [runs] : []),
    t('programs.startedBy', { app: appName(app) }),
    // The chat that was used last says more, but not every program has one. Of several, the oldest counts.
    chatUsed === null
      ? t('programs.running', { ...plural(count), time: duration(now - started) })
      : t('programs.chatUsed', { ...plural(count), time: duration(now - chatUsed) }),
  ];
}

/** What the Start menu calls it, because a person has to find it and quit it. */
const OPEN_APPS: Partial<Record<App, string[]>> = { claude: ['Claude'], codex: ['ChatGPT', 'Codex'] };
export const openAppName = (app: App) => either(OPEN_APPS[app] ?? [appName(app)]);

/** "8 claude and 19 node", as Task Manager names them. */
export const appLine = ({ most }: OpenApp) =>
  t('programs.most', {
    list: list(most.map(([name, count]) => t('programs.sameName', { n: number(count), name: name.replace(/\.exe$/, '') }))),
  });

export const memory = (bytes: number) => t('programs.memory', { size: size(bytes) });
