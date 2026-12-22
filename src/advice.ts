import { askAdviser, findAdvisers, setKey, stopAsking } from './backend';
import type { Plan } from './choose';
import { action, button, el, setText, type Child } from './dom';
import { plural } from './format';
import { announce, sentences } from './frame';
import { getLocale, t } from './i18n';
import { icon } from './icons';
import { folderButton } from './item-row';
import { longList } from './long-list';
import type { Adviser, Item, Review } from './model';
import { line, nameRow } from './review';
import { adviserName, itemName } from './text';

/** Those that need an API key. */
const SERVICES: Adviser[] = ['claudeKey', 'openAiKey', 'deepSeekKey'];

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

const look = () =>
  findAdvisers().catch((error): Adviser[] => {
    console.error(error);
    return [];
  });
/** Looked up early, so that the offer is there when the review opens. */
let advisers = look();

/**
 * An optional second opinion from an AI. It only points at items. What is chosen changes only when a
 * person presses `keep`. `left` ends when the review does. `stay` items were taken off the list this way before,
 * and `next` is where the person goes on then. `status` goes into the bar.
 */
export function advicePart({ items, copies, temp }: Plan, stay: number, keep: (items: Item[]) => void, left: AbortSignal) {
  const heading = el('h2', { tabindex: '-1' });
  const element = el('section', { class: 'part advice' }, heading);
  /** An answer can come while the person reads further down, where the button to delete is in reach. */
  const status = button({ class: 'link' }, () => {
    heading.scrollIntoView({ block: 'center' });
    heading.focus({ preventScroll: true });
  });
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

  const draw = (news: boolean, title: string, ...children: Child[]) => {
    const hadFocus = element.contains(document.activeElement);
    element.classList.remove('closed');
    setText(heading, title);
    setText(status, title);
    hasNews = news;
    showStatus();
    while (heading.nextSibling) heading.nextSibling.remove();
    element.append(...children.filter((child) => child !== null));
    // What had it is gone.
    if (hadFocus) heading.focus({ preventScroll: true });
  };
  const depth = () => {
    const choice = (value: boolean, name: string, about: string) => {
      const id = `depth-${value}`;
      const radio = el('input', { type: 'radio', name: 'depth', 'aria-labelledby': id, 'aria-describedby': `${id}-about` });
      radio.checked = full === value;
      radio.addEventListener('change', () => (full = value));
      return el('label', {}, radio, el('span', {}, el('strong', { id }, name), el('span', { id: `${id}-about` }, about)));
    };
    return el(
      'fieldset',
      { class: 'depth', 'aria-label': t('advice.title') },
      choice(false, t('advice.quick'), t('advice.quickAbout')),
      choice(true, t('advice.full'), t('advice.fullAbout')),
    );
  };
  /** What gets sent, and to whom. */
  const controls = async (keysOpen = false) => {
    const ready = await advisers;
    if (ready.length === 0) return [keys(ready, true)];
    const all = ready.map((adviser) =>
      action(
        { class: 'button' },
        () => void ask(adviser),
        t('advice.ask', { app: adviserName(adviser) }),
      ),
    );
    return [
      toRead.length > 0 ? depth() : line(t('advice.quickAbout')),
      line(t('advice.goes')),
      el('div', { class: 'choices' }, ...all),
      keys(ready, keysOpen),
    ];
  };
  const offer = async (keysOpen?: boolean) => {
    const turn = asking;
    const all = await controls(keysOpen);
    // Somebody asked in the meantime.
    if (turn !== asking) return;
    draw(false, t('advice.title'), line(t('advice.about')), ...all);
  };

  /** Few people need this, so it waits behind a line. */
  const keys = (ready: Adviser[], isOpen: boolean) => {
    const change = async (service: Adviser, key: string | null) => {
      const turn = asking;
      await setKey(service, key);
      advisers = look();
      // Somebody asked in the meantime.
      if (turn !== asking) return;
      const inputs = () => [...element.querySelectorAll<HTMLInputElement>('.key > input')];
      const typed = new Map(inputs().map(({ id, value }) => [id, value]));
      await offer(true);
      for (const input of inputs()) if (input.id !== `key-${service}`) input.value = typed.get(input.id) ?? '';
      // Never a button. A key that is still down would press it.
      element.querySelector<HTMLElement>(`#key-${service}`)?.focus();
      announce(t(key === null ? 'advice.keyRemoved' : 'advice.keySaved', { app: adviserName(service) }));
    };
    const rows = SERVICES.map((service) => {
      const app = { app: adviserName(service) };
      const id = `key-${service}`;
      const problem = el('p', { id: `${id}-problem`, class: 'problem' });
      const failed = (error: unknown, what: string) => {
        console.error(error);
        setText(problem, what);
        announce(what);
      };
      if (ready.includes(service)) {
        const remove = action(
          { class: 'button', 'aria-label': t('advice.removeKeyOf', app) },
          () => void change(service, null).catch((error) => failed(error, t('advice.keyNotRemoved'))),
          t('advice.removeKey'),
        );
        return el('div', { class: 'key' }, el('span', { id, tabindex: '-1' }, t('advice.keySaved', app)), remove, problem);
      }
      const input = el('input', { id, type: 'password', autocomplete: 'off', spellcheck: 'false' });
      const save = el('button', { class: 'button', 'aria-label': t('advice.saveKeyOf', app) }, t('advice.saveKey'));
      const form = el('form', { class: 'key' }, el('label', { for: id }, app.app), input, save, problem);
      // A held key would save again and again.
      form.addEventListener('keydown', (event) => event.repeat && event.key === 'Enter' && event.preventDefault());
      form.addEventListener('submit', (event) => {
        event.preventDefault();
        change(service, input.value).catch((error) => {
          failed(error, t('advice.keyNotSaved'));
          input.setAttribute('aria-invalid', 'true');
          input.setAttribute('aria-describedby', problem.id);
          input.focus();
        });
      });
      return form;
    });
    const all = el('details', { class: 'keys' }, el('summary', {}, t('advice.keys'), icon('arrow')), line(t('advice.keysAbout')), ...rows);
    all.open = isOpen;
    return all;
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
      begin();
    }, t('cleaning.stop'));
    draw(
      true,
      t('advice.asking', app),
      reads ? line(t('advice.slow')) : null,
      el('progress', { 'aria-label': t('advice.asking', app) }),
      stop,
    );
    stop.focus({ preventScroll: true });
    announce(t('advice.asking', app));
    try {
      const review = await askAdviser(own, items.map(({ id }) => id), reads, getLocale());
      if (turn !== asking || left.aborted) return;
      // Those are not what this answer is about.
      stay = 0;
      last = { app, review, reads, asked: new Set(items.map(({ id }) => id)), list: `advice-${++answers}`, place: 0 };
      show(last);
      announce(heading.textContent!);
    } catch (error) {
      if (turn !== asking || left.aborted) return;
      console.error(error);
      const again = await controls(SERVICES.includes(own));
      if (turn !== asking || left.aborted) return;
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
      el(
        'div',
        { class: 'choices' },
        named.length > 1 ? action({ class: 'button main' }, () => keep(named), t('advice.keep', count)) : null,
        action({ class: 'button' }, () => void offer(), t('advice.again')),
      ),
      fine.length > 0
        ? el(
            'details',
            {},
            el('summary', {}, t('advice.fine', plural(fine.length)), icon('arrow')),
            ...longList(fine, (item) => nameRow(item, why(item))),
          )
        : null,
    );
  }

  left.addEventListener('abort', () => {
    watcher.disconnect();
    void stopAsking();
  });
  const begin = () => {
    if (last && items.every(({ id }) => last!.asked.has(id))) return show(last);
    // Closed at first: what is about to be deleted matters more.
    draw(false, t('advice.title'), line(t('advice.about')), action({ class: 'button' }, () => void offer(), t('advice.open')));
    element.classList.add('closed');
  };
  begin();
  const suggestions = element.querySelectorAll<HTMLElement>('.named > .choices > .button');
  return { element, status, next: suggestions[Math.min(last?.place ?? 0, suggestions.length - 1)] ?? heading };
}
