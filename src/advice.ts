import { advisers, SERVICES } from './advisers';
import { askAdviser, stopAsking } from './backend';
import type { Plan } from './choose';
import { action, button, el, setText, type Child } from './dom';
import { plural } from './format';
import { announce, sentences } from './frame';
import { isPrivate } from './groups';
import { getLocale, t } from './i18n';
import { icon } from './icons';
import { folderButton } from './item-row';
import { longList } from './long-list';
import type { Adviser, Item, Review } from './model';
import { line, nameRow } from './review';
import { adviserName, itemName } from './text';

/** Whether the AI may read files. Never remembered for the next start, so that it is always a choice. */
let full = false;

interface Answer {
  app: { app: string };
  review: Review;
  /** Whether it was a full review. */
  reads: boolean;
  /** Numbers of items. */
  asked: Set<number>;
  /** The name of its list, which stays as long as the person made it. */
  list: string;
  /** Which of its suggestions was kept last. */
  place: number;
}

/** Shown again as long as it is about all that is chosen. */
let last: Answer | null = null;
let answers = 0;
/** A new scan gives its items the same numbers. */
export const forgetAnswer = () => (last = null);

// After a reload, nobody listens to the question any more that the page before asked.
void stopAsking();

interface Way {
  /** Changes what is chosen. Only a person's press calls it. */
  keep: (items: Item[]) => void;
  openSettings: () => void;
  /** Ends when the review does. */
  left: AbortSignal;
}

/**
 * An optional second opinion from an AI. It only points at items. `stay` items were taken off the list this way before,
 * and `next` is where the person goes on then. `way` stands beside the button to delete: it opens the offer, and later
 * leads back to the answer.
 */
export function advicePart({ items: chosen, copies, temp }: Plan, stay: number, { keep, openSettings, left }: Way) {
  // Nobody made what a tool downloaded, so an AI has nothing to say about it. The core leaves it out too.
  const items = chosen.filter(({ kind }) => !isPrivate(kind) && kind !== 'caches');
  const heading = el('h3', { tabindex: '-1' });
  const element = el('section', { class: 'advice' }, heading);
  const goThere = (scroll = true) => {
    if (scroll) heading.scrollIntoView({ block: 'center' });
    heading.focus({ preventScroll: true });
  };
  const open = action({ class: 'button', title: t('advice.title') }, () => void offer(), t('advice.open'));
  /** An answer can come while the person reads further down. */
  const status = button({ class: 'link' }, () => goThere());
  const way = el('div', { class: 'opinion' }, open, status);
  let hasNews = false;
  let inView = true;
  const showStatus = () => (status.hidden = !hasNews || inView);
  const watcher = new IntersectionObserver((entries) => {
    inView = entries.at(-1)!.isIntersecting;
    showStatus();
  });
  watcher.observe(heading);
  /** Packages and branches have nothing to read. */
  const toRead = [...copies, ...temp];
  let asking = 0;
  /** What comes late must not pull a person back who reads further down. */
  let isLate = false;

  const draw = (news: boolean, title: string, ...children: Child[]) => {
    const hadFocus = element.contains(document.activeElement) || document.activeElement === open;
    element.hidden = false;
    open.hidden = true;
    setText(heading, title);
    setText(status, title);
    hasNews = news;
    showStatus();
    while (heading.nextSibling) heading.nextSibling.remove();
    element.append(...children.filter((child) => child !== null));
    // What had it is gone.
    if (hadFocus) goThere(!isLate || inView);
    isLate = false;
  };
  const depth = () => {
    const choice = (value: boolean, name: string, about: string) => {
      const id = `depth-${value}`;
      const radio = el('input', { type: 'radio', name: 'depth', 'aria-labelledby': id, 'aria-describedby': `${id}-about` });
      radio.checked = full === value;
      radio.addEventListener('change', () => (full = value));
      return el('label', {}, radio, el('span', {}, el('span', { id }, name), el('span', { class: 'soft', id: `${id}-about` }, about)));
    };
    return el(
      'fieldset',
      { class: 'depth', 'aria-label': t('advice.title') },
      choice(false, t('advice.quick'), t('advice.quickAbout')),
      choice(true, t('advice.full'), t('advice.fullAbout')),
    );
  };
  /** What gets sent, and to whom. */
  const controls = async () => {
    const ready = await advisers();
    const all = ready.map((adviser) =>
      action({ class: 'button' }, () => void ask(adviser), t('advice.ask', { app: adviserName(adviser) })),
    );
    const key = action({ class: 'button' }, openSettings, t('advice.keys'));
    if (all.length === 0) return [line(t('settings.keysAbout'), 'soft'), el('div', { class: 'choices' }, key)];
    return [
      toRead.length > 0 ? depth() : line(t('advice.quickAbout'), 'soft'),
      items.length < chosen.length ? line(t('advice.notPrivate'), 'soft') : null,
      line(t('advice.goes'), 'soft'),
      el('div', { class: 'choices' }, ...all, key),
    ];
  };
  const offer = async () => {
    const turn = asking;
    const all = await controls();
    // Somebody asked in the meantime.
    if (turn !== asking || left.aborted) return;
    draw(false, t('advice.title'), line(t('advice.about')), ...all);
  };

  async function ask(own: Adviser) {
    // This press left the page, because the list is too old.
    if (left.aborted) return;
    const turn = ++asking;
    const app = { app: adviserName(own) };
    const reads = full && toRead.length > 0;
    const stop = action({ class: 'button' }, () => {
      asking++;
      void stopAsking();
      if (!showLast()) void offer();
    }, t('cleaning.stop'));
    draw(
      true,
      t('advice.asking', app),
      reads ? line(t('advice.slow')) : null,
      el('progress', { 'aria-label': t('advice.asking', app) }),
      el('div', { class: 'choices' }, stop),
    );
    stop.focus({ preventScroll: true });
    announce(t('advice.asking', app));
    try {
      const review = await askAdviser(own, items.map(({ id }) => id), reads, getLocale());
      if (turn !== asking || left.aborted) return;
      // Those are not what this answer is about.
      stay = 0;
      last = { app, review, reads, asked: new Set(items.map(({ id }) => id)), list: `advice-${++answers}`, place: 0 };
      isLate = true;
      show(last);
      announce(heading.textContent!);
    } catch (error) {
      if (turn !== asking || left.aborted) return;
      console.error(error);
      const again = await controls();
      if (turn !== asking || left.aborted) return;
      isLate = true;
      const hint = t(SERVICES.includes(own) ? 'advice.keyFailedHint' : 'advice.failedHint', app);
      draw(true, t('advice.failed', app), line(hint), ...again);
      announce(heading.textContent!);
    }
  }

  function show(answer: Answer) {
    const { app, reads } = answer;
    const { advice, read, unread, unasked } = answer.review;
    const said = new Map(advice.map((one) => [one.id, one]));
    const named = items.filter(({ id }) => said.get(id)?.keep);
    const fine = items.filter(({ id }) => said.get(id)?.keep === false);
    const unsaid = reads ? toRead.filter(({ id }) => !said.has(id)).length : 0;
    // Some of those that nobody was asked about can be off the list by now.
    const silent = Math.min(Math.max(unasked, unsaid), items.length);
    const why = (item: Item) => line(said.get(item.id)!.why);
    const suggestion = (item: Item) => {
      const problem = el('p', { class: 'problem', role: 'alert' });
      const keepIt = action({ class: 'button', 'aria-label': t('advice.keepNamed', { name: itemName(item) }) }, () => {
        answer.place = named.indexOf(item);
        keep([item]);
      }, t('advice.keep', plural(1)));
      return nameRow(item, why(item), el('div', { class: 'choices' }, keepIt, folderButton(item, problem)), problem);
    };
    const count = plural(named.length);
    const kept = named.length === 0 && stay > 0;
    draw(
      true,
      named.length > 0
        ? t('advice.found', { ...app, ...count })
        : kept
          ? t('advice.kept', plural(stay))
          : t(silent > 0 ? 'advice.partly' : 'advice.nothing', app),
      line(
        kept
          ? t('advice.keptHint')
          : sentences(
              reads ? t('advice.read', plural(read)) : null,
              reads && unread > 0 ? t('advice.unread', plural(unread)) : null,
              silent > 0 ? t('advice.silent', plural(silent)) : null,
              t(reads ? 'advice.canBeWrong' : 'advice.caveat'),
            ),
      ),
      ...longList(named, suggestion, answer.list),
      fine.length > 0
        ? el(
            'details',
            {},
            el('summary', {}, icon('arrow'), t('advice.fine', plural(fine.length))),
            ...longList(fine, (item) => nameRow(item, why(item))),
          )
        : null,
      el(
        'div',
        { class: 'choices' },
        named.length > 1 ? action({ class: 'button main' }, () => keep(named), t('advice.keep', count)) : null,
        action({ class: 'button' }, () => void offer(), t('advice.again')),
      ),
    );
  }

  left.addEventListener('abort', () => {
    watcher.disconnect();
    void stopAsking();
  });
  function showLast(): boolean {
    if (!last || !items.every(({ id }) => last!.asked.has(id))) return false;
    show(last);
    return true;
  }
  // Closed at first: what is about to be deleted matters more.
  if (items.length === 0 || !showLast()) element.hidden = status.hidden = true;
  if (items.length === 0) open.hidden = true;
  const suggestions = element.querySelectorAll<HTMLElement>('.named > .choices > .button');
  return { element, way, next: suggestions[Math.min(last?.place ?? 0, suggestions.length - 1)] ?? heading };
}
