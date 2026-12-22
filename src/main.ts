import { scan } from './backend';
import { packagesInside } from './choose';
import { button, el, setFacts, setText } from './dom';
import { number, plural } from './format';
import { groupRow } from './group-row';
import { filterByAge, groupItems, KINDS, type MinDays } from './groups';
import { t } from './i18n';
import type { Item, ScanEvent, Summary } from './model';
import { chatsLine, drives, headline, isHidden, type Phase, type View } from './text';

let phase: Phase = 'scanning';
let days: MinDays = 0;
let items: Item[] = [];
let folders = 0;
/** Set once Git has started to check the projects. */
let checking: { done: number; total: number } | null = null;
let summary: Summary | null = null;
let failure = '';
let redraw: ReturnType<typeof setTimeout> | undefined;

const title = el('h1');
const status = el('p', { class: 'facts' });
const scanButton = button({ class: 'scan' }, start);
const announcer = el('p', { class: 'visually-hidden', role: 'status' });
const header = el(
  'header',
  {},
  el('div', { class: 'inner' }, title, el('p', { class: 'only-looks' }, t('header.onlyLooks')), status, scanButton),
  el('div', { class: 'bristles' }),
);

const rows = KINDS.map(groupRow);
const list = el('ul', { class: 'groups' }, ...rows.map(({ element }) => element));

const ages: MinDays[] = [0, 7, 30];
const radios = ages.map((value) => {
  const radio = el('input', { type: 'radio', name: 'age', value: String(value) });
  radio.checked = value === days;
  radio.addEventListener('change', () => showAge(value));
  return radio;
});
const filter = el(
  'fieldset',
  {},
  el('legend', {}, t('filter.label')),
  ...ages.map((value, index) =>
    el('label', {}, radios[index], el('span', {}, value === 0 ? t('filter.any') : t('filter.days', { days: value }))),
  ),
);

const message = el('div', { class: 'message' });
const unreadable = el('details', { class: 'unreadable' }, el('summary'), el('ul'));
document.querySelector('#app')!.append(header, el('main', { class: 'inner' }, filter, message, list, unreadable), announcer);

function showAge(value: MinDays) {
  days = value;
  radios[ages.indexOf(value)].checked = true;
  draw();
  for (const row of rows) row.refresh();
}

function draw() {
  clearTimeout(redraw);
  redraw = undefined;
  const view: View = {
    phase,
    days,
    found: items.length > 0,
    groups: groupItems(filterByAge(items, days, Date.now(), packagesInside(items))),
  };
  const ended = phase !== 'scanning';

  document.body.classList.toggle('scanning', !ended);
  setText(title, headline(view));
  setFacts(status, statusLine(view));
  scanButton.setAttribute('aria-disabled', String(!ended));
  setText(scanButton, phase === 'scanning' ? t('header.scanning') : phase === 'failed' ? t('header.tryAgain') : t('header.scanAgain'));

  filter.hidden = ended && !view.found;
  list.hidden = ended && (!view.found || isHidden(view));
  message.replaceChildren(...messages(view));
  message.hidden = message.childElementCount === 0;
  rows.forEach((row, index) => row.update(view.groups[index], view));
}

function statusLine(view: View): string[] {
  if (phase === 'failed') return [t('failed.details', { error: failure })];
  if (summary) return [...chatsLine(view), ...drives(summary)];
  if (checking) return [t('header.checking', { ...plural(checking.total), done: number(checking.done) })];
  return [folders === 0 ? t('header.starting') : t('header.folders', plural(folders))];
}

function messages(view: View): Node[] {
  if (phase === 'scanning') return [];
  if (view.found && isHidden(view))
    return [
      el('p', {}, t('filter.nothing', { days })),
      button({ class: 'link' }, () => { showAge(0); radios[0].focus(); }, t('filter.showAll')),
    ];
  if (phase === 'failed') return view.found ? [el('p', {}, t('failed.partial'))] : [];
  return view.found ? [] : [el('p', {}, t('empty'))];
}

function drawUnreadable(paths: string[]) {
  unreadable.hidden = paths.length === 0;
  unreadable.open = false;
  setText(unreadable.querySelector('summary')!, t('unreadable', plural(paths.length)));
  unreadable.querySelector('ul')!.replaceChildren(...paths.map((path) => el('li', {}, path)));
}

function receive(event: ScanEvent) {
  if (event.type === 'progress') folders = event.folders;
  else if (event.type === 'checking') checking = event;
  else if (event.type === 'items') items.push(...event.items);
  else {
    summary = event.summary;
    drawUnreadable(summary.unreadable);
    end('done');
    return;
  }
  // Batches can arrive faster than a person can read.
  redraw ??= setTimeout(draw, 150);
}

function end(next: Phase) {
  phase = next;
  draw();
  setText(announcer, [title.textContent, ...[...status.children].map((fact) => fact.textContent)].join('. '));
}

async function start() {
  phase = 'scanning';
  items = [];
  folders = 0;
  checking = null;
  summary = null;
  setText(announcer, '');
  drawUnreadable([]);
  draw();
  try {
    await scan(receive);
  } catch (error) {
    console.error(error);
    failure = String(error);
    end('failed');
  }
}

start();
