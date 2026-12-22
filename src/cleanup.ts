import { advicePart } from './advice';
import { clean, stopCleaning } from './backend';
import { outcomeOf, type Outcome, type Plan } from './choose';
import { action, el, setText } from './dom';
import { number, plural } from './format';
import { announce, announceHeader, focusTitle, show } from './frame';
import { t } from './i18n';
import { longList } from './long-list';
import type { Cleaned, Drive, Item } from './model';
import { nameRow, reviewBar, reviewPage } from './review';
import { doneHint, doneTitle, freeSpaceChange, reason, reviewTitle } from './text';

interface Callbacks {
  /** Free space before the cleanup. */
  drives: Drive[];
  goBack: () => void;
  /** Items that an AI app pointed at, and that a person wants to keep. */
  keep: (items: Item[]) => void;
  /** How many items were kept that way just before. */
  stay: number;
  /** Also called when the cleanup failed: `drives` is null then. */
  cleaned: (results: Cleaned[], drives: Drive[] | null) => void;
  /** `results` say what is not done yet. */
  backToList: (results: Cleaned[]) => void;
  scanAgain: () => void;
  /** The core would not clean anything after so long. */
  isOld: () => boolean;
}

/** Review, clean, done. Nothing is deleted before `confirm`. */
export function startCleanup(plan: Plan, callbacks: Callbacks) {
  const leave = new AbortController();
  const { signal } = leave;
  const goBack = () => {
    leave.abort();
    callbacks.goBack();
  };
  const { back, bar } = reviewBar(plan, goBack, () => {
    if (callbacks.isOld()) return goBack();
    leave.abort();
    void run(plan, callbacks);
  });
  const page = reviewPage(plan);
  const keep = (items: Item[]) => {
    leave.abort();
    callbacks.keep(items);
  };
  const advice = advicePart(plan, callbacks.stay, keep, signal);
  page.prepend(advice.element);
  bar.append(advice.status);
  show({ title: reviewTitle(plan), page, bar });
  if (callbacks.stay > 0) {
    advice.next.focus();
  } else {
    scrollTo(0, 0);
    back.focus({ preventScroll: true });
  }
  announceHeader(...(callbacks.stay > 0 ? [t('advice.kept', plural(callbacks.stay))] : []));
  // An old list says why it cannot be used any more.
  page.addEventListener('click', () => callbacks.isOld() && goBack(), { capture: true, signal });
  document.addEventListener('keydown', (event) => event.key === 'Escape' && goBack(), { signal });
  addEventListener('focus', () => callbacks.isOld() && goBack(), { signal });
}

async function run({ items }: Plan, { drives: before, cleaned, backToList, scanAgain }: Callbacks) {
  const results: Cleaned[] = [];
  const bar = el('progress', { max: String(items.length), value: '0', 'aria-label': t('cleaning.title') });
  const problem = el('p', { class: 'problem', role: 'alert' });
  const stop = action({ class: 'button' }, async () => {
    stop.setAttribute('aria-disabled', 'true');
    setText(stop, t('cleaning.stopping'));
    announce(t('cleaning.stopping'));
    setText(problem, '');
    try {
      await stopCleaning();
    } catch (error) {
      console.error(error);
      stop.removeAttribute('aria-disabled');
      setText(stop, t('cleaning.stop'));
      setText(problem, t('cleaning.stopFailed'));
    }
  }, t('cleaning.stop'));
  const page = el('div', { class: 'cleaning-page' }, bar, problem);
  const foot = el('div', { class: 'inner' }, stop);

  const draw = () => {
    bar.value = results.length;
    const done = t('cleaning.progress', { ...plural(items.length), done: number(results.length) });
    show({ title: t('cleaning.title'), facts: [done], page, bar: foot });
  };
  const finish = (screen: Omit<Parameters<typeof show>[0], 'bar'>, button: string, next: () => void, stayed = 0) => {
    const only = action({ class: 'button main' }, next, button);
    show({ ...screen, bar: el('div', { class: 'inner' }, only) });
    scrollTo(0, 0);
    only.focus({ preventScroll: true });
    announceHeader(...(stayed > 0 ? [t('done.stayed', plural(stayed))] : []));
  };

  draw();
  scrollTo(0, 0);
  focusTitle();
  try {
    await clean(items.map(({ id }) => id), (event) => {
      if (event.type === 'cleaned') {
        results.push(event.result);
        draw();
        return;
      }
      cleaned(results, event.drives);
      const outcome = outcomeOf(items, results);
      finish(
        {
          title: doneTitle(outcome),
          hint: doneHint(outcome),
          facts: freeSpaceChange(before, event.drives),
          page: donePage(outcome),
        },
        t('done.back'),
        () => backToList(results),
        outcome.stayedCount,
      );
    });
  } catch (error) {
    if (String(error) === 'old') {
      finish({ title: t('old.title'), hint: t('old.hint'), page: el('div') }, t('header.scanAgain'), scanAgain);
      return;
    }
    console.error(error);
    cleaned(results, null);
    const outcome = outcomeOf(items, results);
    finish(
      {
        title: t('done.failed'),
        hint: outcome.gone > 0 ? doneTitle(outcome) : undefined,
        facts: [doneHint(outcome) ?? '', t('failed.details', { error: String(error) })].filter(Boolean),
        page: donePage(outcome, true),
      },
      t('header.scanAgain'),
      scanAgain,
      outcome.stayedCount,
    );
  }
}

function donePage({ stayed, stayedCount, untouched }: Outcome, failed = false) {
  return el(
    'div',
    { class: 'done-page' },
    failed ? el('p', {}, t('done.failedHint')) : null,
    !failed && untouched > 0 ? el('p', {}, t('done.stopped', plural(untouched))) : null,
    !failed && untouched === 0 && stayedCount === 0 ? el('p', {}, t('done.all')) : null,
    stayedCount === 0 ? null : el('h2', {}, t('done.stayed', plural(stayedCount))),
    ...[...stayed].map(([keep, own]) =>
      el(
        'section',
        { class: 'part' },
        el('h3', {}, reason({ keep, app: null })),
        ...longList(own, ({ item, left }) =>
          nameRow(item, left ? el('p', {}, t('done.left', { path: left })) : null),
        ),
      ),
    ),
  );
}
