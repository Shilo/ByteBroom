import { duration, list, number, plural, size } from './format';
import { t } from './i18n';
import type { OpenApp, Row, Shown } from './programs-model';
import { appName } from './text';

export const mayStop = ({ rows }: Shown) => rows.filter(({ stays }) => stays === null);

export const memoryOf = (rows: { memory: number }[]) => rows.reduce((sum, { memory }) => sum + memory, 0);

export const countOf = (rows: { count: number }[]) => rows.reduce((sum, { count }) => sum + count, 0);

export function rowName({ what, count, project }: Row): string {
  if (what === 'browser') {
    const many = plural(count);
    return project === null ? t('programs.browser', many) : t('programs.browserFor', { ...many, project });
  }
  return project === null ? t('programs.server') : t('programs.serverFor', { project });
}

/** What tells one apart from another. Never a command line, because that can hold a password. */
export function rowLine({ what, runs, ports, app, started, chatUsed }: Row, now: number): string[] {
  return [
    ...(what === 'browser' ? [t('programs.hidden')] : []),
    ...(runs ? [runs] : []),
    ...(ports.length > 0 ? [list(ports.map((port) => `localhost:${port}`))] : []),
    t('programs.startedBy', { app: appName(app) }),
    t('programs.running', { time: duration(now - started) }),
    ...(chatUsed === null ? [] : [t('programs.chatUsed', { time: duration(now - chatUsed) })]),
  ];
}

/** "8 claude and 19 node", as Task Manager names them. */
export const appLine = ({ most }: OpenApp) =>
  t('programs.most', {
    list: list(most.map(([name, count]) => t('programs.sameName', { n: number(count), name: name.replace(/\.exe$/, '') }))),
  });

export const memory = (bytes: number) => t('programs.memory', { size: size(bytes) });
