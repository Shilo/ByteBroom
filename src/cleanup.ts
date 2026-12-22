import { clean, stopCleaning } from './backend';
import { outcomeOf, type Outcome, type Plan } from './choose';
import { action, el, setText } from './dom';
import { number, plural } from './format';
import { announceHeader, focusTitle, show } from './frame';
import { t } from './i18n';
import { longList } from './long-list';
import type { Cleaned, Drive } from './model';
import { nameRow, reviewBar, reviewPage } from './review';
import { doneHint, doneTitle, freeSpaceChange, reason, reviewTitle, whereLine } from './text';

interface Callbacks {
  /** Free space before the cleanup. */
  drives: Drive[];
  goBack: () => void;
  /** Also called when the cleanup failed: `drives` is null then. */
  cleaned: (results: Cleaned[], drives: Drive[] | null) => void;
  backToList: () => void;
  scanAgain: () => void;
}

/** Review, clean, done. Nothing is deleted before `confirm`. */
export function startCleanup(plan: Plan, callbacks: Callbacks) {
  const leave = new AbortController();
  const goBack = () => {
    leave.abort();
    callbacks.goBack();
  };
  const { back, bar } = reviewBar(goBack, () => {
    leave.abort();
    void run(plan, callbacks);
  });
  show({ title: reviewTitle(plan), page: reviewPage(plan), bar });
  scrollTo(0, 0);
  back.focus({ preventScroll: true });
  announceHeader();
  document.addEventListener('keydown', (event) => event.key === 'Escape' && goBack(), { signal: leave.signal });
}

async function run({ items }: Plan, { drives: before, cleaned, backToList, scanAgain }: Callbacks) {
  const results: Cleaned[] = [];
  const bar = el('progress', { max: String(items.length), value: '0', 'aria-label': t('cleaning.title') });
  const line = el('p');
  const problem = el('p', { class: 'problem', role: 'alert' });
  const stop = action({ class: 'button quiet' }, async () => {
    stop.setAttribute('aria-disabled', 'true');
    setText(stop, t('cleaning.stopping'));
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
  const page = el('div', { class: 'cleaning-page' }, bar, line, stop, problem);

  const draw = () => {
    bar.value = results.length;
    setText(line, t('cleaning.progress', { ...plural(items.length), done: number(results.length) }));
  };
  const finish = (screen: Omit<Parameters<typeof show>[0], 'action'>, button: string, next: () => void) => {
    const only = action({ class: 'button' }, next, button);
    show({ ...screen, action: only });
    scrollTo(0, 0);
    only.focus({ preventScroll: true });
    announceHeader();
  };

  draw();
  show({ title: t('cleaning.title'), page, busy: 'cleaning' });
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
        backToList,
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
    );
  }
}

function donePage({ stayed, stayedCount, stillListed, untouched }: Outcome, failed = false) {
  return el(
    'div',
    { class: 'done-page' },
    failed ? el('p', {}, t('done.failedHint')) : null,
    !failed && untouched > 0 ? el('p', {}, t('done.stopped', plural(untouched))) : null,
    !failed && untouched === 0 && stayedCount === 0 ? el('p', {}, t('done.all')) : null,
    stillListed > 0 ? el('p', {}, t('done.stillListed', plural(stillListed))) : null,
    stayedCount === 0 ? null : el('h2', {}, t('done.stayed', plural(stayedCount))),
    ...[...stayed].map(([keep, own]) =>
      el(
        'section',
        { class: 'part' },
        el('h3', {}, reason({ keep, app: null })),
        ...longList(own, ({ item, left }) =>
          nameRow(item, [...whereLine(item), ...(left ? [t('done.left', { path: left })] : [])]),
        ),
      ),
    ),
  );
}
