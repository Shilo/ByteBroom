import { lookAtPrograms, stopPrograms } from './backend';
import { action, button, el, factsOf, setFacts, setText, type Child } from './dom';
import { isBig, plural, size } from './format';
import { announce, announceHeader, focusTitle, show } from './frame';
import { t } from './i18n';
import { icon } from './icons';
import { longList } from './long-list';
import { arrowKeys, MAIN, wholeRow } from './press';
import type { OpenApp, Row, Shown, Stopped } from './programs-model';
import { appLine, countOf, mayStop, memory, memoryOf, rowLine, rowName } from './programs-text';
import { appName } from './text';

interface Callbacks {
  /** The programs take the place of the list. */
  leaveList: () => void;
  backToList: () => void;
}

/**
 * Programs that AI apps left running have their own page, because they hold memory and not disk space, and because
 * they change every second. The list only shows the way there: a line on top when something can be stopped, and
 * otherwise a small link.
 */
export function programs({ leaveList, backToList }: Callbacks) {
  const link = action({ class: 'link' }, open);
  const toggle = button({ class: 'toggle', 'aria-labelledby': 'programs-name programs-size', 'aria-describedby': 'programs-facts' }, open);
  const facts = el('p', { class: 'facts', id: 'programs-facts' });
  const total = el('span', { class: 'size', id: 'programs-size', 'aria-hidden': 'true' });
  const line = el(
    'div',
    { class: 'row' },
    el(
      'div',
      { class: 'text' },
      el('h2', {}, toggle, el('span', { class: 'name', id: 'programs-name', 'aria-hidden': 'true' }, t('programs.title'))),
      facts,
    ),
    total,
    icon('arrow'),
  );
  wholeRow(line, toggle);
  const strip = el('section', { class: 'strip' }, line);
  const element = el('div', { class: 'programs-way' }, link, strip);

  function draw(state: 'looking' | 'failed' | Shown) {
    const left = typeof state === 'string' ? [] : mayStop(state);
    const hadFocus = element.contains(document.activeElement);
    strip.hidden = left.length === 0;
    link.hidden = !strip.hidden;
    if (hadFocus) focus();
    setText(link, t(state === 'looking' ? 'programs.looking' : state === 'failed' ? 'programs.failed' : 'programs.none'));
    setFacts(facts, [t('programs.found', plural(countOf(left)))]);
    setText(total, memory(memoryOf(left)));
    strip.classList.toggle('big', isBig(memoryOf(left)));
    total.classList.toggle('big', isBig(memoryOf(left)));
  }

  async function look(): Promise<Shown | null> {
    // Later looks leave the last answer there, so that nothing moves for a second.
    if (link.textContent === '') draw('looking');
    try {
      const shown = await lookAtPrograms();
      draw(shown);
      return shown;
    } catch (error) {
      console.error(error);
      draw('failed');
      return null;
    }
  }

  const focus = () => (strip.hidden ? link : toggle).focus({ preventScroll: true });

  function goBack() {
    backToList();
    focus();
  }

  /** Looks again, because the list can be old. */
  async function open() {
    leaveList();
    const page = new AbortController();
    const { signal } = page;
    const leave = (next: () => void) => () => {
      page.abort();
      next();
    };
    const chosen = el('p', { class: 'chosen aside' });
    const back = action({ class: 'button' }, leave(goBack), t('review.goBack'));
    const ticks = new Set<Row>();
    const go = action({ class: 'button main' }, leave(() => void stop([...ticks])));
    // Both buttons are away from where "Review" was.
    const bar = el('div', { class: 'inner stacked' }, back, go, el('div', {}, chosen));
    const update = () => {
      const count = countOf([...ticks]);
      setText(go, count === 0 ? t('programs.stop') : t('programs.stopCount', plural(count)));
      go.setAttribute('aria-disabled', String(count === 0));
      setText(chosen, count === 0 ? '' : t('programs.chosen', { size: size(memoryOf([...ticks])) }));
    };
    const screen = { title: t('programs.title'), hint: t('programs.hint'), bar };
    update();
    show({ ...screen, page: el('progress', { 'aria-label': t('programs.looking') }) });
    scrollTo(0, 0);
    // Tab goes from here to the first program.
    focusTitle();
    announceHeader();
    document.addEventListener('keydown', (event) => event.key === 'Escape' && leave(goBack)(), { signal });

    const shown = await look();
    if (signal.aborted) return;
    const tick = (row: Row, on: boolean) => {
      if (on) ticks.add(row);
      else ticks.delete(row);
      update();
      announce(chosen.textContent || t('programs.noneChosen'));
    };
    show({ ...screen, page: shown ? pageOf(shown, tick) : el('p', {}, t('programs.failed')) });
    announce(!shown ? t('programs.failed') : mayStop(shown).length === 0 ? t('programs.nothing') : t('programs.found', plural(countOf(mayStop(shown)))));
  }

  async function stop(rows: Row[]) {
    show({ title: t('programs.stopping'), page: el('progress', { 'aria-label': t('programs.stopping') }) });
    scrollTo(0, 0);
    focusTitle();
    announce(t('programs.stopping'));
    let results: Stopped[] = [];
    let failure = '';
    try {
      results = await stopPrograms(rows.map(({ id }) => id));
    } catch (error) {
      console.error(error);
      failure = t('failed.details', { error: String(error) });
    }
    const gone = countOf(results);
    const left = rows.flatMap((row) => {
      const result = results.find(({ id }) => id === row.id);
      return result?.stays ? [{ row: { ...row, count: row.count - result.count }, stays: result.stays }] : [];
    });
    const only = action({ class: 'button main' }, () => {
      goBack();
      void look();
    }, t('done.back'));
    show({
      title: failure ? t('programs.stopFailed') : gone > 0 ? t('programs.stopped', plural(gone)) : t('programs.noneStopped'),
      hint: failure || (gone > 0 ? t('programs.held', { ...plural(gone), size: size(memoryOf(results)) }) : undefined),
      page: el(
        'div',
        { class: 'done-page' },
        left.length === 0 ? null : el('h2', {}, stillRunning(left)),
        ...left.map(({ row, stays }) =>
          el(
            'section',
            { class: 'part' },
            el('h3', {}, rowName(row)),
            el('p', {}, t(`programs.stays.${stays}`)),
            factsOf(rowLine(row, Date.now())),
          ),
        ),
      ),
      bar: el('div', { class: 'inner' }, only),
    });
    only.focus({ preventScroll: true });
    announceHeader(...(left.length > 0 ? [stillRunning(left)] : []));
  }

  return { element, look };
}

const stillRunning = (left: { row: Row }[]) => t('programs.stillRunning', plural(countOf(left.map(({ row }) => row))));

function pageOf(shown: Shown, tick: (row: Row, on: boolean) => void) {
  const now = Date.now();
  const free = mayStop(shown);
  const kept = shown.rows.filter(({ stays }) => stays !== null);
  const page = el(
    'div',
    { class: 'programs' },
    part(
      t('programs.mayStop'),
      free.length === 0 ? null : memory(memoryOf(free)),
      about(free.length === 0 ? t('programs.nothing') : t('programs.lost')),
      ...(free.length === 0 ? [] : longList(free, (row) => programRow(row, now, tick))),
    ),
    kept.length === 0 ? null : part(t('programs.haveToStay'), null, ...longList(kept, (row) => programRow(row, now))),
    shown.apps.length === 0 ? null : part(t('programs.apps'), null, about(t('programs.appsHint')), el('ul', {}, ...shown.apps.map(appRow))),
  );
  arrowKeys(page);
  return page;
}

const about = (text: string) => el('p', { class: 'about' }, text);

const part = (title: string, total: string | null, ...children: Child[]) =>
  el(
    'section',
    { class: 'group open' },
    el('div', { class: 'row' }, el('div', { class: 'text' }, el('h2', {}, title)), total && el('span', { class: 'size big' }, total)),
    el('div', { class: 'body' }, ...children),
  );

/** Said in full, because "of memory" stands only in the heading. */
const amount = (bytes: number, id: string) =>
  el(
    'span',
    { class: isBig(bytes) ? 'size big' : 'size', id },
    el('span', { 'aria-hidden': 'true' }, size(bytes)),
    el('span', { class: 'visually-hidden' }, memory(bytes)),
  );

function programRow(row: Row, now: number, tick?: (row: Row, on: boolean) => void) {
  const id = `program-${row.id}`;
  const facts = factsOf(rowLine(row, now));
  facts.id = `${id}-facts`;
  const input = tick && el('input', { type: 'checkbox', [MAIN]: '', 'aria-labelledby': `${id}-name ${id}-size`, 'aria-describedby': facts.id });
  const element = el(
    'div',
    { class: 'row' },
    input ? el('label', { class: 'tick' }, input) : null,
    el(
      'div',
      { class: 'text' },
      el('span', { class: 'name', id: `${id}-name` }, rowName(row)),
      row.stays && el('p', {}, t(`programs.stays.${row.stays}`)),
      facts,
    ),
    amount(row.memory, `${id}-size`),
  );
  if (input) {
    input.addEventListener('change', () => tick(row, input.checked));
    wholeRow(element, input);
  }
  return el('li', { class: input ? 'item' : 'item plain' }, element);
}

const appRow = (own: OpenApp) =>
  el(
    'li',
    { class: 'item plain' },
    el(
      'div',
      { class: 'row' },
      el('div', { class: 'text' }, el('span', { class: 'name' }, appName(own.app)), factsOf([appLine(own)])),
      amount(own.memory, `app-${own.app}-size`),
    ),
  );
