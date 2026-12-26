import { AGES, ageFilter } from './ages';
import { scan } from './backend';
import { afterCleaning, holdCopies, packagesInside, planOf, stillChosen, type Inside } from './choose';
import { forgetAnswer } from './advice';
import { startCleanup } from './cleanup';
import { action, button, el, keepCurrent, setText, type Child } from './dom';
import { drives, followDrives, showLeftovers } from './drives';
import { findBox } from './find';
import { duration, number, plural } from './format';
import { announce, announceSoon, announceTitle, focusTitle, foot, isNarrow, isPaged, page, sentences, show, showPage, side, tools } from './frame';
import { groupEntry } from './group-entry';
import { groupPage, searchPage } from './group-page';
import { filterByAge, freeBytes, groupItems, isLeftover, KINDS, looksFirst, type Group, type Listed, type MinDays } from './groups';
import { t } from './i18n';
import { icon, sign } from './icons';
import type { Item, Kind, ScanEvent, Space } from './model';
import { setSearching } from './opened';
import { arrowKeys } from './press';
import { programs } from './programs';
import { scratch } from './scratch';
import { search } from './search';
import { settings } from './settings';
import { space } from './space';
import { chosenAmount, chosenLine, droppedLine, headline, hiddenLine, type Phase, type View } from './text';
import { chooseAgain, clearTicks, currentTicks, leaveOut, limitTicks, onTick, showItems, syncTicks } from './ticks';

/** An older list says how old it is. A cleanup then looks for changes first, which the core decides by itself. */
const FRESH = 30 * 60 * 1000;

let phase: Phase = 'scanning';
let days: MinDays = AGES[0];
let items: Item[] = [];
/** What the age filter leaves. Only this can be cleaned. */
let allowed: Listed[] = [];
/** What the search leaves of `allowed`. Only this can be ticked. */
let shown: Listed[] = [];
/** `shown` in its groups. */
let groups: Group[] = [];
let inside: Inside = new Map();
let view: View;
/** The group that was open last. Every other page leads back to it. */
let last: Kind = 'packages';
let folders = 0;
/** Where the space went, once the scan has seen every folder. */
let went: Space | null = null;
/** Set once Git has started to check the projects. */
let checking: { done: number; total: number } | null = null;
let scanEnded = 0;
let failure = '';
/** A cleanup failed, so nobody knows what is left. */
let isUnsure = false;
/** Why something is not ticked any more. Said until the next tick. */
let dropped = '';
/** The state of the scan that the open page shows. */
let drawn: Phase | null = null;
let redraw: ReturnType<typeof setTimeout> | undefined;

const isOld = () => phase === 'done' && Date.now() - scanEnded > FRESH;
const isKind = (name: string): name is Kind => KINDS.includes(name as Kind);

// The sidebar: how much can go, how old it has to be, what kind it is, and what to know about it.

const title = el('h1', { tabindex: '-1' });
const problem = el('p', { class: 'problem' });

const ages = ageFilter((next) => {
  days = next;
  const before = currentTicks();
  dropped = '';
  draw();
  const lost = items.filter(({ id }) => before.has(id) && !currentTicks().has(id));
  if (lost.length > 0) dropped = droppedLine(lost);
  drawFoot();
  // The review showed what was ticked before, and it deletes only what it showed.
  if (page === 'review' || page === 'done') showList();
  announceSoon(sentences(headline(view), dropped));
});

const entries = KINDS.map((kind) =>
  groupEntry(
    kind,
    () => openGroup(kind),
    // A person sees what they just chose. A narrow window has no room for both.
    () => page !== 'search' && !isNarrow() && showGroup(kind),
  ),
);
const left = programs(() => {
  left.openPage();
  drawFoot();
  openPage();
}, goBack);
const showScratch = scratch(() => {
  places.openPage();
  drawFoot();
  document.querySelector<HTMLElement>('#open-scratch')?.focus();
});
const places = space(() => {
  places.openPage();
  drawFoot();
  openPage();
}, (folder) => {
  // What is new would stay hidden, and the button said so.
  ages.pick(0);
  find.find(folder);
  focusTitle();
}, goBack, () => {
  showScratch();
  drawFoot();
  focusTitle();
  announceTitle(t('scratch.about'));
});
const nav = el('nav', {}, ...entries.map(({ element }) => element), el('hr'), places.entry, left.entry);
arrowKeys(nav);

const unreadable = el('div', { class: 'unreadable' });
side.append(title, problem, ages.element, nav, unreadable);

// The foot: the one way on.

const progress = el('progress', { 'aria-label': t('header.scanning') });
const note = el('p', { class: 'note' });
const amount = el('span');
const reviewButton = action({ class: 'go', 'data-page': 'review' }, () => page !== 'review' && review(), el('span', {}, t('choose.review')), amount);
const againButton = action({ class: 'go' }, scanAgain);
foot.append(progress, note, drives, reviewButton, againButton);

// The bar.

const find = findBox(() => {
  drawList();
  // Another page can be open while words stand in the box. Only a new word leads to what it finds.
  if (view.search || page === 'search') showList();
  showPage(view.search !== null);
  announceSoon(view.search ? searchLine() : headline(view));
});
const scanWords = el('span');
const scanButton = action({ class: 'tool' }, start, icon('scan'), scanWords);
/** Said at the end of a scan too, because only one of two announcements can be heard. */
let newVersion = '';
const own = settings((words) => {
  newVersion = words;
  gear.classList.add('newer');
  gear.title = sentences(t('settings.title'), words);
  gear.setAttribute('aria-label', gear.title);
  if (phase !== 'scanning') announce(words);
});
const gear = button({ class: 'tool', title: t('settings.title'), 'aria-label': t('settings.title'), 'data-page': 'settings' }, () => (page === 'settings' ? goBack() : openSettings()), icon('gear'));
tools.append(find.element, scanButton, gear);

// What stands beside the sidebar.

/** Lets the age filter show everything. */
const showNewer = () =>
  button({ class: 'link' }, () => {
    ages.pick(0);
    focusTitle();
  }, t('filter.showAll'));

function showGroup(kind: Kind) {
  last = kind;
  show({ ...groupPage(groups[KINDS.indexOf(kind)], view, showNewer), back: goBack });
  syncTicks();
  drawFoot();
}

function showSearch() {
  const { ids, similar } = view.search!;
  const newer = ids.size - shown.length;
  const notes: Child[] = [
    similar && shown.length > 0 ? el('p', { class: 'about' }, t('search.similar')) : null,
    newer > 0
      ? el('p', { class: 'about' }, t(shown.length > 0 ? 'search.newerToo' : 'search.newer', { ...plural(newer), days }), ' ', showNewer())
      : null,
  ];
  show({ ...searchPage(searchLine(), groups, view, notes), back: find.clear });
  syncTicks();
  drawFoot();
}

const showList = () => (view.search ? showSearch() : showGroup(last));

function searchLine(): string {
  if (view.search!.ids.size === 0) return t('search.nothing');
  return t(view.search!.similar ? 'search.countSimilar' : 'search.count', plural(shown.length));
}

function openGroup(kind: Kind) {
  showGroup(kind);
  openPage();
  announceTitle();
}

function openSettings() {
  show({ name: 'settings', title: t('settings.title'), list: own.list, back: goBack });
  drawFoot();
  openPage();
  focusTitle();
  announceTitle();
}

/** In a narrow window, the page takes the place of the sidebar, which had the focus. */
function openPage() {
  const isCovered = isNarrow() && !isPaged();
  showPage(true);
  if (isCovered) focusTitle();
}

/** To the list, which is the sidebar in a narrow window. */
function goBack() {
  const way = document.querySelector<HTMLElement>(`button[data-page="${page}"]`);
  showList();
  showPage(false);
  if (way) way.focus({ preventScroll: true });
  else if (isNarrow()) title.focus({ preventScroll: true });
  else focusTitle();
}

function draw() {
  clearTimeout(redraw);
  redraw = undefined;
  const now = Date.now();
  const ended = phase !== 'scanning';
  inside = packagesInside(items);
  const held = holdCopies(items, inside);
  const byAge = AGES.map((own) => filterByAge(held, own, now, inside));
  ages.update(byAge.map(freeBytes));
  allowed = byAge[AGES.indexOf(days)];
  showLeftovers(allowed);
  limitTicks(allowed, inside, phase === 'done' && !isUnsure);

  scanButton.setAttribute('aria-disabled', String(!ended));
  scanButton.classList.toggle('scanning', !ended);
  setText(scanWords, ended ? t('header.scanAgain') : t('header.scanning'));
  scanButton.title = scanWords.textContent!;
  // A narrow window has no room for the words.
  scanButton.setAttribute('aria-label', scanButton.title);
  find.input.disabled = !ended || items.length === 0;
  own.allowLanguage(ended);
  setText(problem, phase === 'failed' ? t('failed.details', { error: failure }) : '');

  const older = new Set(allowed.map(({ id }) => id));
  view = {
    phase,
    days,
    found: new Set(items.map(({ kind }) => kind)),
    newer: held.filter((item) => !older.has(item.id) && isLeftover(item.kind) && item.keep === null && !looksFirst(item)).length,
    groups: groupItems(allowed, allowed, inside),
    search: null,
  };
  setText(title, headline(view));
  // Before the end nobody knows how much of it can go.
  places.update(ended ? went : null, held, t(ended ? 'space.unknown' : 'header.looking'));
  drawList();
  if (page === 'search') showList();
  // While a scan runs, a page says only what its group is, and that never changes.
  else if (isKind(page) && (ended || drawn !== phase)) showGroup(page);
  drawn = phase;
}

/** The part that a search changes. */
function drawList() {
  const found = search(items, find.input.value);
  setSearching(found !== null);
  shown = found ? allowed.filter(({ id }) => found.ids.has(id)) : allowed;
  showItems(shown, found?.similar ?? false);
  view = { ...view, search: found };
  groups = found ? groupItems(shown, allowed, inside) : view.groups;
  entries.forEach(({ update }, index) => update(groups[index], view));
  syncTicks();
  drawFoot();
}

/** What the button at the bottom does now, or what to do first. Returns what is chosen, in words. */
function drawFoot(): string {
  const plan = planOf(allowed, shown, currentTicks(), inside);
  const some = plan.items.length > 0;
  const isScanning = phase === 'scanning';
  // These pages have nothing to do with the review.
  const isAside = page === 'programs' || page === 'space' || page === 'scratch' || page === 'settings';
  const canChoose = allowed.some(({ kind, keep }) => kind !== 'chats' && keep === null);
  const again = phase === 'failed' || isUnsure;
  progress.hidden = !isScanning;
  reviewButton.hidden = again;
  againButton.hidden = !again;
  setText(againButton, phase === 'failed' ? t('header.tryAgain') : t('header.scanAgain'));
  reviewButton.setAttribute('aria-disabled', String(!some));
  setText(amount, some ? chosenAmount(plan) : isScanning ? '' : isAside || !canChoose ? t('choose.none') : t('choose.tick'));
  note.replaceChildren(
    ...(isScanning
      ? [statusLine()]
      : phase === 'failed'
        ? [view.found.size > 0 ? t('failed.partial') : '']
        : isUnsure
          ? [t('done.failedHint')]
          : plan.hidden > 0
            ? [hiddenLine(plan), ' ', button({ class: 'link' }, find.clear, t('choose.showHidden'))]
            : [dropped || (some || (canChoose && !isAside) ? (oldLine() ?? t('choose.until')) : '')]),
  );
  return some ? chosenLine(plan) : t('choose.none');
}

const oldLine = () => (isOld() ? t('choose.old', { age: duration(Date.now() - scanEnded) }) : null);

function statusLine(): string {
  if (checking) return t('header.checking', { ...plural(checking.total), done: number(checking.done) });
  return folders === 0 ? t('header.starting') : t('header.folders', plural(folders));
}

onTick((copies) => {
  dropped = copies > 0 ? t('choose.droppedCopies', plural(copies)) : '';
  announce(sentences(drawFoot(), dropped));
});

keepCurrent(() => isOld() && drawFoot());

/** `before` is how many items were on the list until a person kept some of them after a second opinion. */
function review(before = 0, wasPaged = isPaged()) {
  const ticks = currentTicks();
  const plan = planOf(allowed, shown, ticks, inside);
  const count = plan.items.length;
  const leave = () => {
    showList();
    showPage(wasPaged);
  };
  startCleanup(plan, {
    goBack: () => {
      leave();
      reviewButton.focus({ preventScroll: true });
    },
    stay: Math.max(0, before - count),
    keep: (own) => {
      leaveOut(own);
      dropped = '';
      syncTicks();
      drawFoot();
      if (currentTicks().size > 0) return review(before || count, wasPaged);
      leave();
      focusTitle();
      announce(t('choose.none'));
    },
    openSettings,
    cleaned: (results, recycled) => {
      const before = items;
      items = afterCleaning(before, results, inside, recycled);
      // Without the bin, the list does not have what just went there.
      if (!recycled) isUnsure = true;
      went = null;
      chooseAgain(stillChosen(ticks, results, before, items));
      find.reset();
      dropped = '';
      draw();
    },
    backToList: goBack,
    scanAgain,
    oldLine,
  });
  showPage(true);
  drawFoot();
}

function scanAgain() {
  void start();
  showGroup(last);
  showPage(false);
  (isNarrow() ? title : againButton).focus({ preventScroll: true });
}

function drawUnreadable(paths: string[]) {
  unreadable.replaceChildren(
    ...(paths.length === 0
      ? []
      : [
          button({ 'aria-describedby': 'unreadable' }, () => {}, sign('warning', 'look', t('unreadable.count', plural(paths.length)))),
          el('div', { class: 'tip', role: 'tooltip', id: 'unreadable' }, t('unreadable.hint', plural(paths.length)), el('ul', {}, ...paths.map((path) => el('li', {}, path)))),
        ]),
  );
}

function receive(event: ScanEvent) {
  if (event.type === 'progress') folders = event.folders;
  else if (event.type === 'checking') {
    checking = event;
    progress.max = event.total;
    progress.value = event.done;
  } else if (event.type === 'space') went = event.space;
  else if (event.type === 'items') items.push(...event.items);
  else {
    scanEnded = Date.now();
    drawUnreadable(event.summary.unreadable);
    end('done');
    return;
  }
  // Batches can arrive faster than a person can read.
  redraw ??= setTimeout(draw, 150);
}

function end(next: Phase) {
  phase = next;
  draw();
  announce(sentences(headline(view), newVersion));
}

async function start() {
  phase = 'scanning';
  clearTicks();
  find.reset();
  items = [];
  forgetAnswer();
  folders = 0;
  went = null;
  checking = null;
  progress.removeAttribute('value');
  isUnsure = false;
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
showGroup(last);
void followDrives();
void own.lookForUpdate();
