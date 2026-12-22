import { lookAtPrograms, stopPrograms } from './backend';
import { action, button, el, factsOf, setFacts, setText } from './dom';
import { isBig, plural, size } from './format';
import { announce, announceHeader, focusTitle, show } from './frame';
import { t } from './i18n';
import { icon } from './icons';
import { longList } from './long-list';
import { arrowKeys, MAIN, wholeRow } from './press';
import type { OpenApp, Row, Shown, Stopped } from './programs-model';
import { appLine, countOf, mayStop, memory, memoryOf, openAppName, rowLine, rowName } from './programs-text';
import { line, part } from './review';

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
  const row = el(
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
  wholeRow(row, toggle);
  const strip = el('section', { class: 'strip' }, row);
  const element = el('div', { class: 'programs-way' }, link, strip);

  function draw(state: 'looking' | 'failed' | Shown) {
    const left = typeof state === 'string' ? [] : mayStop(state);
    const hadFocus = element.contains(document.activeElement);
    strip.hidden = left.length === 0;
    link.hidden = !strip.hidden;
    if (hadFocus) focus();
    setText(link, t(state === 'looking' ? 'programs.looking' : state === 'failed' ? 'programs.failed' : 'programs.none'));
    setFacts(facts, [t('programs.found', plural(countOf(left))), t('programs.notDisk')]);
    setText(total, memory(memoryOf(left)));
    strip.classList.toggle('big', isBig(memoryOf(left)));
    total.classList.toggle('big', isBig(memoryOf(left)));
  }

  let looks = 0;

  async function look(): Promise<Shown | null> {
    const own = ++looks;
    // An older look can answer later.
    const drawLast = (state: 'failed' | Shown) => own === looks && draw(state);
    // Later looks leave the last answer there, so that nothing moves for a second.
    if (link.textContent === '') draw('looking');
    try {
      const shown = await lookAtPrograms();
      drawLast(shown);
      return shown;
    } catch (error) {
      console.error(error);
      drawLast('failed');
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
    const bar = el('div', { class: 'inner stacked' }, back);
    const update = () => {
      const count = countOf([...ticks]);
      setText(go, count === 0 ? t('programs.stop') : t('programs.stopCount', plural(count)));
      go.setAttribute('aria-disabled', String(count === 0));
      setText(chosen, count === 0 ? t('programs.noneChosen') : t('programs.chosen', { ...plural(count), size: size(memoryOf([...ticks])) }));
    };
    const screen = { title: t('programs.title'), hint: t('programs.hint'), bar };
    show({ ...screen, page: el('progress', { 'aria-label': t('programs.looking') }) });
    scrollTo(0, 0);
    // Tab goes from here to the first program.
    focusTitle();
    announce(t('programs.hint'));
    document.addEventListener('keydown', (event) => event.key === 'Escape' && leave(goBack)(), { signal });

    const shown = await look();
    if (signal.aborted) return;
    const tick = (row: Row, on: boolean) => {
      if (on) ticks.add(row);
      else ticks.delete(row);
      update();
      announce(chosen.textContent!);
    };
    const free = countOf(shown ? mayStop(shown) : []);
    if (!shown) {
      show({ ...screen, title: t('programs.failed'), hint: t('programs.failedHint'), page: el('div') });
      announceHeader();
    } else if (free === 0) {
      show({ ...screen, hint: t('programs.nothing'), page: pageOf(shown, tick) });
      announce(t('programs.nothing'));
    } else {
      update();
      bar.append(go, el('div', {}, chosen));
      show({ ...screen, page: pageOf(shown, tick) });
      announce(t('programs.found', plural(free)));
    }
  }

  async function stop(rows: Row[]) {
    show({ title: t('programs.stopping'), page: el('progress', { 'aria-label': t('programs.stopping') }) });
    scrollTo(0, 0);
    focusTitle();
    let results: Stopped[] = [];
    let failure = '';
    try {
      results = await stopPrograms(rows.map(({ id }) => id));
    } catch (error) {
      console.error(error);
      failure = t('failed.details', { error: String(error) });
    }
    // For the line on top of the list.
    void look();
    const gone = countOf(results);
    const left = (failure ? [] : rows).flatMap((row) => {
      // No answer means that there is no such program any more.
      const { count, stays } = results.find(({ id }) => id === row.id) ?? { count: 0, stays: 'changed' as const };
      return stays ? [{ row: { ...row, count: row.count - count }, stays }] : [];
    });
    const only = action({ class: 'button main' }, goBack, t('done.back'));
    show({
      title: failure ? t('programs.stopFailed') : gone > 0 ? t('programs.stopped', plural(gone)) : t('programs.noneStopped'),
      hint: failure ? t('programs.stopFailedHint') : gone > 0 ? t('programs.held', { ...plural(gone), size: size(memoryOf(results)) }) : undefined,
      page: el(
        'div',
        { class: 'done-page' },
        failure ? line(failure) : null,
        left.length === 0 ? null : el('h2', {}, notStopped(left)),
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
    announceHeader(...(left.length > 0 ? [notStopped(left)] : []));
  }

  return { element, look };
}

const notStopped = (left: { row: Row }[]) => t('programs.notStopped', plural(countOf(left.map(({ row }) => row))));

function pageOf(shown: Shown, tick: (row: Row, on: boolean) => void) {
  const now = Date.now();
  const free = mayStop(shown);
  const kept = shown.rows.filter(({ stays }) => stays !== null);
  const page = el(
    'div',
    { class: 'parts programs' },
    free.length === 0
      ? null
      : part(
          'may-stop',
          t('programs.mayStop'),
          memory(memoryOf(free)),
          line(t('programs.lost')),
          el('p', { class: 'about' }, t('programs.explained')),
          ...longList(free, (row) => programRow(row, now, tick)),
        ),
    kept.length === 0 ? null : part('stays', t('programs.haveToStay'), null, ...longList(kept, (row) => programRow(row, now))),
    shown.apps.length === 0
      ? null
      : part('open-apps', t('programs.apps'), null, line(t('programs.appsHint')), el('ul', {}, ...shown.apps.map(appRow))),
  );
  arrowKeys(page);
  return page;
}

/** Said in full, because "of memory" stands only in the heading. */
const amount = (bytes: number, attributes: Record<string, string> = {}) =>
  el(
    'span',
    { class: isBig(bytes) ? 'size big' : 'size', ...attributes },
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
    amount(row.memory, { id: `${id}-size` }),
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
      el('div', { class: 'text' }, el('span', { class: 'name' }, openAppName(own.app)), factsOf([appLine(own)])),
      amount(own.memory),
    ),
  );
