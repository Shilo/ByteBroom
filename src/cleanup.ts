import { advicePart } from './advice';
import { clean, stopCleaning } from './backend';
import { outcomeOf, type Outcome, type Plan } from './choose';
import { action, el, factsOf, keepCurrent, setText, type Child } from './dom';
import { number, plural } from './format';
import { announce, announceTitle, focusTitle, sentences, show } from './frame';
import { t } from './i18n';
import { longList } from './long-list';
import type { Cleaned, Item } from './model';
import { line, nameRow, reviewHead, reviewParts } from './review';
import { confirmText, doneHint, doneTitle, freeSpaceChange, onlyBin, reason, reviewTitle } from './text';

interface Callbacks {
  goBack: () => void;
  /** Items that an AI app pointed at, and that a person wants to keep. */
  keep: (items: Item[]) => void;
  /** How many items were kept that way just before. */
  stay: number;
  openSettings: () => void;
  /** `recycled` is what is in the Recycle Bin now. `null` when nobody knows, also because the cleanup failed. */
  cleaned: (results: Cleaned[], recycled: Item[] | null) => void;
  backToList: () => void;
  scanAgain: () => void;
  /** What to know about a list that is not new any more. */
  oldLine: () => string | null;
}

/** Review, clean, done. Nothing is deleted before `confirm`. */
export function startCleanup(plan: Plan, callbacks: Callbacks) {
  const { goBack, stay, keep, openSettings, oldLine } = callbacks;
  const confirm = action({ class: onlyBin(plan) ? 'button main' : 'button danger' }, () => void run(plan, callbacks), confirmText(plan));
  const notYet = line('', 'soft');
  const tell = () => setText(notYet, oldLine() ?? t('review.notYet'));
  tell();
  const act = el('div', { class: 'act' }, confirm, notYet);
  const list = el('div', { class: 'parts' }, ...reviewParts(plan));
  const left = show({ name: 'review', title: reviewTitle(plan), head: [...reviewHead(plan), act], list, back: goBack });
  const advice = advicePart(plan, stay, { keep, openSettings, left });
  list.prepend(advice.element);
  act.append(advice.way);
  if (stay > 0) advice.next.focus();
  // Not on a button, so that a second Enter does nothing.
  else focusTitle();
  announceTitle(stay > 0 ? t('advice.kept', plural(stay)) : notYet.textContent);
  keepCurrent(tell, left);
}

async function run({ items }: Plan, { cleaned, backToList, scanAgain }: Callbacks) {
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
      if (event.type === 'looking') {
        if (bar.hasAttribute('value')) announce(t('cleaning.looking'));
        bar.removeAttribute('value');
        setText(done, sentences(t('cleaning.looking'), t('header.folders', plural(event.folders))));
        return;
      }
      if (event.type !== 'done') {
        if (event.type === 'cleaned') results.push(event.result);
        count();
        return;
      }
      cleaned(results, event.recycled);
      const outcome = outcomeOf(items, results);
      finish(
        doneTitle(outcome),
        [...texts(doneHint(outcome)), factsOf(freeSpaceChange(event.before, event.drives))],
        donePage(outcome),
        t('done.back'),
        backToList,
        outcome.stayedCount,
      );
    });
  } catch (error) {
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
