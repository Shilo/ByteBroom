import { advicePart } from './advice';
import { clean, stopCleaning } from './backend';
import { outcomeOf, type Outcome, type Plan } from './choose';
import { action, el, factsOf, setText, type Child } from './dom';
import { number, plural } from './format';
import { announce, announceTitle, focusTitle, show } from './frame';
import { t } from './i18n';
import { longList } from './long-list';
import type { Cleaned, Drive, Item } from './model';
import { line, nameRow, reviewHead, reviewParts } from './review';
import { confirmText, doneHint, doneTitle, freeSpaceChange, onlyBin, reason, reviewTitle } from './text';

interface Callbacks {
  /** Free space before the cleanup. */
  drives: Drive[];
  goBack: () => void;
  /** Items that an AI app pointed at, and that a person wants to keep. */
  keep: (items: Item[]) => void;
  /** How many items were kept that way just before. */
  stay: number;
  openSettings: () => void;
  /** What the cleanup says about the PC at its end. `null` when it failed. */
  cleaned: (results: Cleaned[], now: { drives: Drive[]; recycled: Item[] | null } | null) => void;
  backToList: () => void;
  scanAgain: () => void;
  /** The core would not clean anything after so long. */
  isOld: () => boolean;
}

/** Review, clean, done. Nothing is deleted before `confirm`. */
export function startCleanup(plan: Plan, callbacks: Callbacks) {
  const { goBack, isOld, stay, keep, openSettings } = callbacks;
  const confirm = action({ class: onlyBin(plan) ? 'button main' : 'button danger' }, () => {
    if (isOld()) goBack();
    else void run(plan, callbacks);
  }, confirmText(plan));
  const act = el('div', { class: 'act' }, confirm, line(t('review.notYet'), 'soft'));
  const list = el('div', { class: 'parts' }, ...reviewParts(plan));
  const left = show({ name: 'review', title: reviewTitle(plan), head: [...reviewHead(plan), act], list, back: goBack });
  const advice = advicePart(plan, stay, { keep, openSettings, left });
  list.prepend(advice.element);
  act.append(advice.way);
  if (stay > 0) advice.next.focus();
  // Not on a button, so that a second Enter does nothing.
  else focusTitle();
  announceTitle(stay > 0 ? t('advice.kept', plural(stay)) : t('review.notYet'));
  // An old list says why it cannot be used any more.
  document.addEventListener('click', () => isOld() && goBack(), { capture: true, signal: left });
  addEventListener('focus', () => isOld() && goBack(), { signal: left });
}

async function run({ items }: Plan, { drives: before, cleaned, backToList, scanAgain }: Callbacks) {
  const results: Cleaned[] = [];
  const bar = el('progress', { max: String(items.length), value: '0', 'aria-label': t('cleaning.title') });
  const done = el('p', { class: 'soft' });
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

  const count = () => {
    bar.value = results.length;
    setText(done, t('cleaning.progress', { ...plural(items.length), done: number(results.length) }));
  };
  const finish = (title: string, facts: Child[], list: HTMLElement, button: string, next: () => void, stayed = 0) => {
    const only = action({ class: 'button main' }, next, button);
    show({ name: 'done', title, head: [...facts, el('div', { class: 'act' }, only)], list });
    only.focus({ preventScroll: true });
    announceTitle(...facts.map((fact) => (fact instanceof Node ? fact.textContent : fact)), stayed > 0 ? t('done.stayed', plural(stayed)) : null);
  };
  const texts = (...all: (string | undefined)[]) => all.filter((text) => !!text).map((text) => line(text!));

  count();
  show({ name: 'cleaning', title: t('cleaning.title'), head: [done, bar, problem, el('div', { class: 'act' }, stop)], list: el('div') });
  focusTitle();
  announceTitle(done.textContent);
  try {
    await clean(items.map(({ id }) => id), (event) => {
      if (event.type === 'cleaned') {
        results.push(event.result);
        count();
        return;
      }
      cleaned(results, event);
      const outcome = outcomeOf(items, results);
      finish(
        doneTitle(outcome),
        [...texts(doneHint(outcome)), factsOf(freeSpaceChange(before, event.drives))],
        donePage(outcome),
        t('done.back'),
        backToList,
        outcome.stayedCount,
      );
    });
  } catch (error) {
    if (String(error) === 'old') {
      finish(t('old.title'), texts(t('old.hint')), el('div'), t('header.scanAgain'), scanAgain);
      return;
    }
    console.error(error);
    cleaned(results, null);
    const outcome = outcomeOf(items, results);
    finish(
      t('done.failed'),
      texts(outcome.gone + outcome.freed + outcome.binned > 0 ? doneTitle(outcome) : undefined, doneHint(outcome), t('failed.details', { error: String(error) }), t('done.failedHint')),
      donePage(outcome, true),
      t('header.scanAgain'),
      scanAgain,
      outcome.stayedCount,
    );
  }
}

function donePage({ stayed, stayedCount, untouched }: Outcome, failed = false) {
  return el(
    'div',
    { class: 'parts' },
    !failed && untouched > 0 ? line(t('done.stopped', plural(untouched))) : null,
    !failed && untouched === 0 && stayedCount === 0 ? line(t('done.all')) : null,
    stayedCount === 0 ? null : el('h3', {}, t('done.stayed', plural(stayedCount))),
    ...[...stayed].map(([keep, own]) =>
      el(
        'section',
        { class: 'stayed' },
        el('h4', {}, reason({ keep, app: null })),
        ...longList(own, ({ item, left }) => nameRow(item, left ? line(t('done.left', { path: left })) : null)),
      ),
    ),
  );
}
