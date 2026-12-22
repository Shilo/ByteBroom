import { AGES, ageFilter } from './ages';
import { openTerms, scan } from './backend';
import { afterCleaning, holdCopies, packagesInside, planOf, stillChosen, type Inside } from './choose';
import { forgetAnswer } from './advice';
import { startCleanup } from './cleanup';
import { action, button, el, setText } from './dom';
import { findBox } from './find';
import { number, plural } from './format';
import { announce, announceHeader, focusTitle, sentences, show } from './frame';
import { groupRow } from './group-row';
import { filterByAge, freeBytes, groupItems, KINDS, looksFirst, type Listed, type MinDays } from './groups';
import { t } from './i18n';
import { icon } from './icons';
import { languageBox } from './language';
import type { Item, ScanEvent, Summary } from './model';
import { setSearching } from './opened';
import { arrowKeys } from './press';
import { programs } from './programs';
import { search } from './search';
import { chatsLine, chosenLine, driveLines, droppedLine, headline, hiddenLine, newerLine, type Phase, type View } from './text';
import { chooseAgain, clearTicks, currentTicks, leaveOut, limitTicks, onTick, showItems, syncTicks } from './ticks';
import { updateLine } from './update';

/** The core cleans nothing 30 minutes after a scan. One minute less, so that a slow review does not end in that. */
const FRESH = 29 * 60 * 1000;

let phase: Phase = 'scanning';
let days: MinDays = AGES[0];
let items: Item[] = [];
/** What the age filter leaves. Only this can be cleaned. */
let allowed: Listed[] = [];
/** What the search leaves of `allowed`. Only this can be ticked. */
let shown: Listed[] = [];
let inside: Inside = new Map();
let view: View;
let folders = 0;
/** Set once Git has started to check the projects. */
let checking: { done: number; total: number } | null = null;
let summary: Summary | null = null;
let scanEnded = 0;
let failure = '';
/** Why something is not ticked any more. Said until the next tick. */
let dropped = '';
/** What the scan did when the page of the programs was opened. It goes on, and its result waits. */
let away: Phase | null = null;
let redraw: ReturnType<typeof setTimeout> | undefined;
let quiet: ReturnType<typeof setTimeout> | undefined;

const isOld = () => phase === 'done' && Date.now() - scanEnded > FRESH;

const scanButton = action({ class: 'button' }, start);
const reviewButton = action({ class: 'button main' }, () => review(), t('choose.review'));
const againButton = action({ class: 'button main' }, scanAgain, t('header.scanAgain'));
const chosen = el('p', { class: 'chosen' });
const note = el('p', { class: 'note' });
const barText = el('div', {}, chosen, note);
const bar = el('div', { class: 'inner' }, barText);

const rows = KINDS.map(groupRow);
const list = el('ul', { class: 'groups' }, ...rows.map(({ element }) => element));
arrowKeys(list);

const ages = ageFilter((next) => {
  days = next;
  const before = currentTicks();
  dropped = '';
  draw();
  const lost = items.filter(({ id }) => before.has(id) && !currentTicks().has(id));
  if (lost.length > 0) dropped = droppedLine(lost);
  showList();
  announceSoon(() => sentences(headline(view), dropped));
});

const find = findBox(() => {
  drawList();
  if (view.search) announceSoon(searchLine);
});
const progress = el('progress', { 'aria-label': t('header.scanning') });
const slot = el('div', { class: 'slot' }, find.element, progress);

const message = el('div', { class: 'message' });
const unreadable = el('details', { class: 'unreadable' }, el('summary', {}, el('span'), icon('arrow')), el('ul'));
const left = programs({
  leaveList: () => {
    away = phase;
  },
  backToList: () => {
    const before = away;
    away = null;
    showList();
    syncTicks();
    scrollTo(0, 0);
    // What happened meanwhile was not announced.
    if (phase !== before) announceHeader();
  },
});
const language = languageBox();
const terms = button({ class: 'link' }, openTerms, icon('file'), t('terms'), icon('out'));
const update = updateLine();
// Last, so that nothing moves when it comes.
const foot = el('footer', {}, language, terms, update.element);
const page = el('div', {}, left.element, ages.element, slot, message, list, unreadable, foot);

function searchLine(): string {
  // Also says when only the age filter hides the matches.
  if (shown.length === 0) return message.textContent!;
  return t(view.search?.similar ? 'search.countSimilar' : 'search.count', plural(shown.length));
}

/** Once, after the last key. */
function announceSoon(text: () => string) {
  clearTimeout(quiet);
  quiet = setTimeout(() => announce(text()), 500);
}

function draw() {
  clearTimeout(redraw);
  redraw = undefined;
  const now = Date.now();
  inside = packagesInside(items);
  const held = holdCopies(items, inside);
  const byAge = AGES.map((own) => filterByAge(held, own, now, inside));
  ages.update(byAge.map(freeBytes));
  allowed = byAge[AGES.indexOf(days)];
  limitTicks(allowed, inside, phase === 'done');
  const ended = phase !== 'scanning';

  scanButton.setAttribute('aria-disabled', String(!ended));
  setText(scanButton, phase === 'scanning' ? t('header.scanning') : phase === 'failed' ? t('header.tryAgain') : t('header.scanAgain'));

  // The same place as during a scan, so the list does not move when the scan ends.
  ages.element.hidden = slot.hidden = ended && items.length === 0;
  find.element.hidden = !ended;
  // Another language starts a new scan, and only one can run.
  language.hidden = !ended;
  progress.hidden = ended;
  const older = new Set(allowed.map(({ id }) => id));
  const newer = held.filter((item) => !older.has(item.id) && item.kind !== 'chats' && item.keep === null && !looksFirst(item));
  view = {
    phase,
    days,
    found: new Set(items.map(({ kind }) => kind)),
    newer: { bytes: freeBytes(newer), count: newer.length },
    groups: groupItems(allowed, allowed, inside),
    search: null,
  };
  drawList();
}

/** The part that a search changes. */
function drawList() {
  const found = search(items, find.input.value);
  setSearching(found !== null);
  shown = found ? allowed.filter(({ id }) => found.ids.has(id)) : allowed;
  showItems(shown, found?.similar ?? false);
  view = { ...view, search: found };
  const groups = found ? groupItems(shown, allowed, inside) : view.groups;
  list.hidden = phase !== 'scanning' && shown.length === 0;
  message.replaceChildren(...messages(view));
  message.hidden = message.childElementCount === 0;
  rows.forEach((row, index) => row.update(groups[index], view.groups[index], view));
  showList();
  // After `showList`, because the list may have been out of the window until now.
  syncTicks();
}

function showList() {
  if (away) return;
  show({
    title: headline(view),
    facts: statusLine(),
    action: scanButton,
    page,
    bar: drawBar() ? bar : undefined,
  });
}

/** The bar says what is chosen, or what to do. */
function drawBar(): boolean {
  const plan = planOf(allowed, shown, currentTicks(), inside);
  const some = plan.items.length > 0;
  const old = isOld();
  const hidden = plan.hidden > 0 && !old;
  setText(
    chosen,
    phase === 'scanning' ? t('choose.scanning') : old ? t('old.title') : some ? chosenLine(plan) : t('choose.none'),
  );
  chosen.classList.toggle('some', old || some);
  note.replaceChildren(
    ...(old
      ? [t('old.hint')]
      : hidden
        ? [hiddenLine(plan), ' ', button({ class: 'link' }, find.clear, t('choose.showHidden'))]
        : dropped
          ? [dropped]
          : plan.along > 0
            ? [t('choose.along')]
            : []),
  );
  note.hidden = note.childNodes.length === 0;
  reviewButton.setAttribute('aria-disabled', String(!some));
  const main = phase === 'scanning' ? undefined : old ? againButton : reviewButton;
  if (main && main.parentElement !== bar) bar.replaceChildren(barText, main);
  if (!main) bar.replaceChildren(barText);
  return phase === 'scanning' || (phase === 'done' && allowed.some(({ kind, keep }) => kind !== 'chats' && keep === null));
}

onTick((copies) => {
  dropped = copies > 0 ? t('choose.droppedCopies', plural(copies)) : '';
  showList();
  announce(sentences(chosen.textContent, dropped));
});

addEventListener('focus', () => {
  if (page.isConnected && isOld()) showList();
});

/** `before` is how many items were on the list until a person kept some of them after a second opinion. */
function review(before = 0, scrolled = scrollY) {
  if (isOld()) {
    showList();
    againButton.focus();
    announce(sentences(t('old.title'), t('old.hint')));
    return;
  }
  const ticks = currentTicks();
  const plan = planOf(allowed, shown, ticks, inside);
  const count = plan.items.length;
  startCleanup(plan, {
    drives: summary!.drives,
    isOld,
    goBack: () => {
      showList();
      scrollTo(0, scrolled);
      (isOld() ? againButton : reviewButton).focus({ preventScroll: true });
    },
    stay: Math.max(0, before - count),
    keep: (own) => {
      leaveOut(own);
      dropped = '';
      if (currentTicks().size > 0) return review(before || count, scrolled);
      showList();
      scrollTo(0, scrolled);
      focusTitle();
      announce(chosen.textContent!);
    },
    cleaned: (results, drives) => {
      items = afterCleaning(items, results, inside);
      if (drives) summary!.drives = drives;
    },
    backToList: (results) => {
      chooseAgain(stillChosen(ticks, results));
      find.reset();
      dropped = '';
      draw();
      scrollTo(0, 0);
      focusTitle();
    },
    scanAgain,
  });
}

function scanAgain() {
  focusTitle();
  void start();
}

function statusLine(): string[] {
  if (phase === 'failed') return [t('failed.details', { error: failure })];
  if (summary) return [...driveLines(summary.drives), ...chatsLine(items)];
  if (checking) return [t('header.checking', { ...plural(checking.total), done: number(checking.done) })];
  return [folders === 0 ? t('header.starting') : t('header.folders', plural(folders))];
}

const line = (text: string, label?: string) =>
  el('p', {}, text, ...(label ? [' ', button({ class: 'link' }, () => ages.pick(0), label)] : []));

function messages(view: View): Node[] {
  const { search } = view;
  if (phase === 'scanning') return [];
  const all: Node[] = [];
  // First, because a list that is not complete must not be cleaned.
  if (phase === 'failed' && view.found.size > 0) all.push(line(t('failed.partial')));
  if (search) {
    const newer = search.ids.size - shown.length;
    if (search.ids.size === 0) all.push(line(t('search.nothing')));
    if (search.similar && shown.length > 0) all.push(line(t('search.similar')));
    if (newer > 0) all.push(line(t(shown.length > 0 ? 'search.newerToo' : 'search.newer', { ...plural(newer), days }), t('filter.showAll')));
    return all;
  }
  if (phase === 'done' && view.found.size === 0) all.push(line(t('empty')));
  const newer = newerLine(view);
  if (newer) all.push(line(newer, t('filter.show')));
  return all;
}

function drawUnreadable(paths: string[]) {
  unreadable.hidden = paths.length === 0;
  unreadable.open = false;
  setText(unreadable.querySelector('summary > span')!, t('unreadable', plural(paths.length)));
  unreadable.querySelector('ul')!.replaceChildren(...paths.map((path) => el('li', {}, path)));
}

function receive(event: ScanEvent) {
  if (event.type === 'progress') folders = event.folders;
  else if (event.type === 'checking') {
    checking = event;
    progress.max = event.total;
    progress.value = event.done;
  } else if (event.type === 'items') items.push(...event.items);
  else {
    summary = event.summary;
    scanEnded = Date.now();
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
  if (!away) announceHeader(update.text.textContent!);
}

async function start() {
  phase = 'scanning';
  clearTicks();
  find.reset();
  items = [];
  forgetAnswer();
  folders = 0;
  checking = null;
  progress.removeAttribute('value');
  summary = null;
  dropped = '';
  announce(t('header.looking'));
  drawUnreadable([]);
  draw();
  void left.look();
  try {
    await scan(receive);
  } catch (error) {
    console.error(error);
    failure = String(error);
    end('failed');
  }
}

start();
void update.look();
