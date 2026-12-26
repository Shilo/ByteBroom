import { lookAtPrograms, stopPrograms } from './backend';
import { action, button, el, factsOf, setText } from './dom';
import { plural, size } from './format';
import { announce, announceTitle, page, sentences, show } from './frame';
import { t } from './i18n';
import { icon, sign } from './icons';
import { longList } from './long-list';
import { MAIN } from './press';
import type { OpenApp, Row, Shown, Stopped } from './programs-model';
import { appLine, countOf, mayStop, memory, memoryOf, openAppName, rowLine, rowName, rowPlace, withoutLook } from './programs-text';
import { line } from './review';

/**
 * Programs that AI apps left running have their own page, because they hold memory and not disk space, and because
 * they change every second.
 */
export function programs(open: () => void, goBack: () => void) {
  const way = button({ class: 'way', id: 'programs', 'data-page': 'programs', [MAIN]: '', 'aria-describedby': 'programs-count programs-state' }, open, t('programs.title'));
  const count = el('span', { class: 'size soft', id: 'programs-count' });
  const state = el('div', { class: 'notes', id: 'programs-state' });
  const entry = el('div', { class: 'entry' }, way, count, icon('arrow'), state);

  /** The programs of the last look that nobody stopped yet. */
  let left: Row[] = [];
  let looks = 0;

  /** `problem` is said instead of a number. */
  function drawEntry(problem = left.length === 0 ? t('programs.none') : '') {
    setText(count, problem ? '' : t('programs.count', plural(countOf(left))));
    state.replaceChildren(...(problem ? [el('span', { class: 'sign' }, problem)] : []));
  }

  /** What it finds also goes into the page while that is open, because each look gives new numbers. */
  async function look() {
    const own = ++looks;
    // Later looks leave the last answer there, so that nothing moves for a second.
    if (own === 1) drawEntry(t('programs.looking'));
    let shown: Shown | null = null;
    try {
      shown = await lookAtPrograms();
    } catch (error) {
      console.error(error);
    }
    // An older look can answer later.
    if (own !== looks) return;
    left = shown ? mayStop(shown) : [];
    drawEntry(shown ? undefined : t('programs.failed'));
    if (page !== 'programs') return;
    showPage(shown ? pageOf(shown) : el('div', {}, el('p', { class: 'nothing' }, sentences(t('programs.failed'), t('programs.failedHint')))));
    announce(shown ? totalLine() : t('programs.failed'));
  }

  const totalLine = () =>
    left.length === 0 ? t('programs.none') : t('programs.total', { ...plural(countOf(left)), size: size(memoryOf(left)) });

  const showPage = (list: HTMLElement) =>
    show({
      name: 'programs',
      title: t('programs.title'),
      head: [
        line(t('programs.hint'), 'about'),
        // Nothing to warn about when there is nothing to stop.
        left.length > 0 ? el('div', { class: 'signs' }, sign('warning', 'look', t('programs.lost'))) : null,
      ],
      list,
      back: goBack,
    });

  /** Looks again, because the last answer can be old. */
  function openPage() {
    showPage(el('div', {}, el('progress', { 'aria-label': t('programs.looking') })));
    announceTitle(t('programs.hint'));
    void look();
  }

  function pageOf(shown: Shown) {
    const now = Date.now();
    const total = el('h3', { tabindex: '-1' }, totalLine());
    const problem = el('p', { class: 'problem', role: 'alert' });
    const free = mayStop(shown).map((row) => stopRow(row, now, () => void stop([row])));
    const kept = shown.rows.filter(({ stays }) => stays !== null);
    const all = action({ class: 'button' }, () => {
      total.focus({ preventScroll: true });
      void stop(withoutLook(left));
    }, t('programs.stopAll'));
    const drawTotal = () => {
      setText(total, totalLine());
      // Its place stays, so that no row moves.
      all.style.visibility = withoutLook(left).length > 1 ? 'visible' : 'hidden';
    };
    drawTotal();

    async function stop(rows: Row[]) {
      const lines = free.filter(({ row }) => rows.includes(row));
      left = left.filter((row) => !rows.includes(row));
      drawTotal();
      for (const { wait } of lines) wait();
      announce(t('programs.stopping'));
      try {
        const results = await stopPrograms(rows.map(({ id }) => id));
        // No answer means that there is no such program any more.
        const ended = lines.map(({ row, end }) => end(results.find(({ id }) => id === row.id) ?? { id: row.id, count: 0, memory: 0, stays: 'changed' }));
        const gone = countOf(results);
        announce(
          sentences(
            ...ended,
            gone > 0 ? t('programs.stopped', plural(gone)) : null,
            gone > 0 ? t('programs.held', { ...plural(gone), size: size(memoryOf(results)) }) : null,
          ),
        );
      } catch (error) {
        console.error(error);
        for (const { fail } of lines) fail();
        setText(problem, sentences(t('programs.stopFailed'), t('failed.details', { error: String(error) })));
      }
      drawEntry();
    }

    return el(
      'div',
      { class: 'programs' },
      el('div', { class: 'program total' }, total, all),
      problem,
      ...longList(free, ({ element }) => element),
      ...longList(kept, (row) => keptRow(row, now)),
      shown.rows.length > 0 ? line(t('programs.explained'), 'soft small') : null,
      shown.apps.length === 0
        ? null
        : el('section', {}, el('h3', {}, t('programs.apps')), line(t('programs.appsHint'), 'soft small'), el('ul', {}, ...shown.apps.map(appRow))),
    );
  }

  return { entry, look, openPage };
}

/** Said in full, because "of memory" stands only at the top. */
const amount = (bytes: number) =>
  el('span', { class: 'size' }, el('span', { 'aria-hidden': 'true' }, size(bytes)), el('span', { class: 'visually-hidden' }, memory(bytes)));

const nameOf = (row: Row, mark: HTMLElement) =>
  el('p', {}, el('span', { class: 'name' }, rowName(row)), el('span', { class: 'mark soft small' }, rowPlace(row)), mark);

const staying = () => sign('stay', '', t('programs.stay'));

function keptRow(row: Row, now: number) {
  return el(
    'li',
    { class: 'program' },
    el(
      'div',
      { class: 'text' },
      nameOf(row, el('span', { class: 'mark' }, staying())),
      el('p', { class: 'why' }, t(`programs.stays.${row.stays!}`)),
      factsOf(rowLine(row, now)),
    ),
    amount(row.memory),
  );
}

/** A program that can be stopped. Nothing moves when it is, and the focus stays in its row. */
function stopRow(row: Row, now: number, stop: () => void) {
  const mark = el('span', { class: 'mark' }, row.lookFirst ? sign('warning', 'look', t('list.look')) : null);
  const why = el('p', { class: 'why' }, row.lookFirst ? t('programs.lookFirst') : '');
  const press = action({ class: 'button', 'aria-label': t('programs.stopNamed', { name: rowName(row) }) }, stop, t('programs.stop'));
  const state = el('span', { class: 'state', tabindex: '-1' });
  const act = el('div', { class: 'end' }, press);
  const held = amount(row.memory);
  const element = el(
    'li',
    { class: 'program' },
    el('div', { class: 'text' }, nameOf(row, mark), why, factsOf(rowLine(row, now))),
    held,
    act,
  );
  return {
    row,
    element,
    wait() {
      const hadFocus = act.contains(document.activeElement);
      setText(state, t('programs.stopping'));
      act.replaceChildren(state);
      if (hadFocus) state.focus({ preventScroll: true });
    },
    /** Returns what there is to say when not all of it ended. */
    end({ count, stays, memory }: Stopped): string | null {
      if (!stays) {
        state.replaceChildren(sign('check', '', t('programs.ended')));
        mark.replaceChildren();
        setText(why, '');
        return null;
      }
      const reason = sentences(count > 0 ? t('programs.stopped', plural(count)) : null, t(`programs.stays.${stays}`));
      state.replaceChildren();
      if (memory > 0) held.replaceWith(amount(Math.max(0, row.memory - memory)));
      mark.replaceChildren(staying());
      setText(why, reason);
      return `${rowName(row)}: ${reason}`;
    },
    fail() {
      act.replaceChildren(press);
    },
  };
}

const appRow = (own: OpenApp) =>
  el(
    'li',
    { class: 'program' },
    el('div', { class: 'text' }, el('p', {}, el('span', { class: 'name' }, openAppName(own.app))), factsOf([appLine(own)])),
    amount(own.memory),
  );
