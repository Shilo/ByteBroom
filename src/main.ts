import { scan } from './backend';
import { afterCleaning, holdCopies, packagesInside, planOf, type Inside } from './choose';
import { startCleanup } from './cleanup';
import { action, button, el, setText } from './dom';
import { number, plural } from './format';
import { announce, announceHeader, focusTitle, show } from './frame';
import { groupRow } from './group-row';
import { filterByAge, groupItems, KINDS, type MinDays } from './groups';
import { t } from './i18n';
import type { Item, ScanEvent, Summary } from './model';
import { search } from './search';
import { chatsLine, chosenLine, driveLines, headline, hiddenLine, isHidden, type Phase, type View } from './text';
import { clearTicks, currentTicks, limitTicks, onTick, showItems, syncTicks } from './ticks';

let phase: Phase = 'scanning';
/** Starts with the safest choice. */
let days: MinDays = 30;
let items: Item[] = [];
/** What the age filter leaves. Only this can be cleaned. */
let allowed: Item[] = [];
/** What the search leaves of `allowed`. Only this can be ticked. */
let shown: Item[] = [];
let inside: Inside = new Map();
let view: View;
let folders = 0;
/** Set once Git has started to check the projects. */
let checking: { done: number; total: number } | null = null;
let summary: Summary | null = null;
let failure = '';
let redraw: ReturnType<typeof setTimeout> | undefined;

const scanButton = action({ class: 'button' }, start);
const reviewButton = action({ class: 'button' }, review, t('choose.review'));
const chosen = el('p', { class: 'chosen' });
const along = el('p', { class: 'along' }, t('choose.along'));
const hidden = el('p', { class: 'along' });
const bar = el('div', { class: 'inner' }, el('div', {}, chosen, along, hidden), reviewButton);

const rows = KINDS.map(groupRow);
const list = el('ul', { class: 'groups' }, ...rows.map(({ element }) => element));

const ages: MinDays[] = [30, 7, 0];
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

const searchBox = el('input', { type: 'search', 'aria-label': t('search.label'), placeholder: t('search.label') });
searchBox.addEventListener('input', () => {
  drawList();
  for (const row of rows) row.refresh();
  announce(message.textContent);
});

const message = el('div', { class: 'message' });
const unreadable = el('details', { class: 'unreadable' }, el('summary'), el('ul'));
const page = el('div', {}, filter, searchBox, message, list, unreadable);

function showAge(value: MinDays) {
  days = value;
  radios[ages.indexOf(value)].checked = true;
  draw();
  for (const row of rows) row.refresh();
}

function draw() {
  clearTimeout(redraw);
  redraw = undefined;
  inside = packagesInside(items);
  allowed = filterByAge(holdCopies(items, inside), days, Date.now(), inside);
  limitTicks(allowed, inside, phase === 'done');
  const ended = phase !== 'scanning';

  scanButton.setAttribute('aria-disabled', String(!ended));
  setText(scanButton, phase === 'scanning' ? t('header.scanning') : phase === 'failed' ? t('header.tryAgain') : t('header.scanAgain'));

  filter.hidden = ended && items.length === 0;
  searchBox.hidden = filter.hidden;
  drawList();
}

/** The part that a search changes. */
function drawList() {
  const found = search(items, searchBox.value);
  shown = found ? allowed.filter(({ id }) => found.ids.has(id)) : allowed;
  showItems(shown, found?.similar ?? false);
  view = { phase, days, found: items.length > 0, groups: groupItems(allowed), search: found };
  const groups = found ? groupItems(shown, allowed) : view.groups;
  list.hidden = phase !== 'scanning' && shown.length === 0;
  message.replaceChildren(...messages(view));
  message.hidden = message.childElementCount === 0;
  rows.forEach((row, index) => row.update(groups[index], view));
  showList();
  // After `showList`, because the list may have been out of the window until now.
  syncTicks();
}

function showList() {
  const plan = planOf(allowed, shown, currentTicks(), inside);
  setText(chosen, chosenLine(plan));
  along.hidden = plan.along === 0;
  hidden.hidden = plan.hidden === 0;
  setText(hidden, hiddenLine(plan));
  show({
    title: headline(view),
    hint: hintLine(),
    facts: statusLine(),
    action: scanButton,
    page,
    bar: plan.items.length > 0 ? bar : undefined,
    busy: phase === 'scanning' ? 'scanning' : undefined,
  });
}

function hintLine(): string | undefined {
  if (phase === 'scanning') return t('header.safe');
  const some = view.groups.some(({ kind, freeCount, lookCount }) => kind !== 'chats' && freeCount + lookCount > 0);
  return phase === 'done' && some ? t('header.hint') : undefined;
}

onTick(() => {
  showList();
  announce(currentTicks().size > 0 ? chosen.textContent : t('choose.none'));
});

function review() {
  const scrolled = scrollY;
  const backToList = () => {
    clearTicks();
    searchBox.value = '';
    draw();
    for (const row of rows) row.refresh();
    scrollTo(0, 0);
    focusTitle();
  };
  startCleanup(planOf(allowed, shown, currentTicks(), inside), {
    drives: summary!.drives,
    goBack: () => {
      showList();
      scrollTo(0, scrolled);
      reviewButton.focus({ preventScroll: true });
    },
    cleaned: (results, drives) => {
      items = afterCleaning(items, results, inside);
      if (drives) summary!.drives = drives;
    },
    backToList,
    scanAgain: () => {
      focusTitle();
      void start();
    },
  });
}

function statusLine(): string[] {
  if (phase === 'failed') return [t('failed.details', { error: failure })];
  if (summary) return [...chatsLine(view), ...driveLines(summary.drives)];
  if (checking) return [t('header.checking', { ...plural(checking.total), done: number(checking.done) })];
  return [folders === 0 ? t('header.starting') : t('header.folders', plural(folders))];
}

const anyTime = () =>
  button({ class: 'link' }, () => { showAge(0); radios[ages.indexOf(0)].focus(); }, t('filter.showAll'));

function messages(view: View): Node[] {
  const { search } = view;
  const partial = phase === 'failed' && view.found ? [el('p', {}, t('failed.partial'))] : [];
  if (search?.similar && shown.length > 0) return [el('p', {}, t('search.similar')), ...partial];
  if (phase === 'scanning') return [];
  if (view.found && isHidden(view))
    return [
      el('p', {}, t('filter.nothing', { days })),
      anyTime(),
    ];
  if (search && shown.length === 0)
    return search.ids.size === 0
      ? [el('p', {}, t('search.nothing')), ...partial]
      : [el('p', {}, t('search.newer', { days })), anyTime(), ...partial];
  return view.found || phase === 'failed' ? partial : [el('p', {}, t('empty'))];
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
  announceHeader();
}

async function start() {
  phase = 'scanning';
  clearTicks();
  searchBox.value = '';
  items = [];
  folders = 0;
  checking = null;
  summary = null;
  announce('');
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
