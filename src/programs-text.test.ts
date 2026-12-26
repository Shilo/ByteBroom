import { expect, test } from 'vitest';
import { duration } from './format';
import type { Row } from './programs-model';
import { appLine, mayStop, memoryOf, openAppName, rowLine, rowName, rowPlace, withoutLook } from './programs-text';

const MINUTE = 60 * 1000;
const HOUR = 60 * MINUTE;
const NOW = 1_800_000_000_000;

const row = (more: Partial<Row> = {}): Row => ({
  id: 1,
  what: 'server',
  count: 1,
  app: 'claude',
  project: 'tidepool',
  runs: 'vite',
  ports: [5173],
  memory: 1024 ** 3,
  started: NOW - 19 * HOUR,
  chatUsed: NOW - 10 * HOUR,
  lookFirst: false,
  stays: null,
  ...more,
});

test('times say no more than a person needs', () => {
  expect([0, 40, 89, 90, 19 * 60, 47 * 60, 48 * 60, 1000 * 60].map((minutes) => duration(minutes * MINUTE))).toEqual([
    '1 minute', '40 minutes', '89 minutes', '2 hours', '19 hours', '47 hours', '2 days', '42 days',
  ]);
  // A clock that was set back.
  expect(duration(-HOUR)).toBe('1 minute');
});

test('names say what it is and which project it is for', () => {
  expect(rowName(row())).toBe('Server for "tidepool"');
  expect(rowName(row({ project: null }))).toBe('Server');
  expect(rowName(row({ what: 'browser', count: 47 }))).toBe('47 test browsers for "tidepool"');
  expect(rowName(row({ what: 'browser' }))).toBe('Test browser for "tidepool"');
  expect(rowName(row({ what: 'browser', count: 6, project: null }))).toBe('6 test browsers');
});

test('facts tell programs apart', () => {
  expect(rowPlace(row({ ports: [3000, 3001] }))).toBe('localhost:3000 and localhost:3001');
  expect(rowPlace(row({ ports: [] }))).toBe('');
  expect(rowLine(row(), NOW)).toEqual(['vite', 'Started by Claude Code', 'Its chat was last used 10 hours ago']);
  const browser = row({ what: 'browser', app: 't3', runs: null, ports: [] });
  expect(rowLine({ ...browser, chatUsed: null }, NOW)).toEqual(['Started by T3 Code', 'Running for 19 hours']);
  expect(rowLine({ ...browser, count: 6, chatUsed: null }, NOW)).toEqual(['Started by T3 Code', 'Running for up to 19 hours']);
  expect(rowLine({ ...browser, count: 6 }, NOW)).toEqual(['Started by T3 Code', 'Their chat was last used 10 hours ago']);
});

test('only what may stop counts', () => {
  const rows = [row(), row({ stays: 'connected' }), row({ what: 'browser', count: 3 })];
  expect(mayStop({ rows, apps: [] })).toEqual([rows[0], rows[2]]);
  expect(memoryOf(mayStop({ rows, apps: [] }))).toBe(2 * 1024 ** 3);
});

test('one press never stops what needs a look first', () => {
  const rows = [row(), row({ what: 'browser', lookFirst: true })];
  expect(mayStop({ rows, apps: [] })).toEqual(rows);
  expect(withoutLook(rows)).toEqual([rows[0]]);
});

test('open apps have the names that a person knows', () => {
  expect((['claude', 'codex', 't3', 'openCode'] as const).map(openAppName)).toEqual(['Claude', 'ChatGPT or Codex', 'T3 Code', 'OpenCode']);

  expect(appLine({ app: 't3', memory: 0, most: [['claude.exe', 8], ['node.exe', 1219]] })).toBe('Mostly these programs: 8 claude and 1,219 node');
});
