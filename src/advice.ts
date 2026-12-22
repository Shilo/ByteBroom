import { askAdviser, findAdvisers, stopAsking } from './backend';
import type { Plan } from './choose';
import { button, el, type Child } from './dom';
import { plural } from './format';
import { announce, sentences } from './frame';
import { getLocale, t } from './i18n';
import { icon } from './icons';
import { longList } from './long-list';
import type { App, Item, Review } from './model';
import { line, nameRow } from './review';
import { appName } from './text';

/** Whether the AI app may read files. Never remembered for the next start, so that it is always a choice. */
let full = false;

/** Looked up once, so that the offer is there when the review opens. */
const advisers = findAdvisers().catch((error): App[] => {
  console.error(error);
  return [];
});

/**
 * An optional second opinion from an AI app on this PC. It only points at items. What is chosen changes only when a
 * person presses `keep`. `left` ends when the review does. `stay` items were taken off the list this way before.
 */
export function advicePart({ items, copies, temp }: Plan, stay: number, keep: (items: Item[]) => void, left: AbortSignal): HTMLElement {
  const element = el('section', { class: 'part advice' });
  /** Packages and branches have nothing to read. */
  const toRead = [...copies, ...temp];
  let asking = 0;

  const draw = (title: string, ...children: Child[]) => {
    const heading = el('h2', { tabindex: '-1' }, title);
    const hadFocus = element.contains(document.activeElement);
    element.replaceChildren(heading, ...children.filter((child) => child !== null));
    return { heading, hadFocus };
  };
  /** What the app said. The button that had the focus is gone. */
  const answer = (title: string, ...children: Child[]) => {
    const { heading, hadFocus } = draw(title, ...children);
    if (hadFocus) heading.focus({ preventScroll: true });
    announce(title);
  };
  const depth = () => {
    const choice = (value: boolean, name: string, about: string) => {
      const radio = el('input', { type: 'radio', name: 'depth' });
      radio.checked = full === value;
      radio.addEventListener('change', () => (full = value));
      return el('label', {}, radio, el('span', {}, el('strong', {}, name), el('span', {}, about)));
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
    const apps = await advisers;
    const all = apps.map((app, index) =>
      button({ class: index === 0 ? 'button main' : 'button' }, () => void ask(app), t('advice.ask', { app: appName(app) })),
    );
    return [
      toRead.length > 0 ? depth() : line(t('advice.quickAbout')),
      line(t('advice.goes')),
      el('div', { class: 'choices' }, ...all),
    ];
  };
  const offer = async () => draw(t('advice.title'), line(t('advice.about')), ...(await controls()));

  async function ask(own: App) {
    const turn = ++asking;
    const app = { app: appName(own) };
    const reads = full && toRead.length > 0;
    const stop = button({ class: 'button' }, async () => {
      asking++;
      void stopAsking();
      await offer();
      element.querySelector('button')?.focus({ preventScroll: true });
    }, t('cleaning.stop'));
    draw(t('advice.asking', app), el('progress', { 'aria-label': t('advice.asking', app) }), stop);
    stop.focus({ preventScroll: true });
    announce(t('advice.asking', app));
    try {
      const review = await askAdviser(own, items.map(({ id }) => id), reads, getLocale());
      if (turn === asking && !left.aborted) show(app, review, reads);
    } catch (error) {
      if (turn !== asking || left.aborted) return;
      console.error(error);
      const again = await controls();
      answer(t('advice.failed', app), line(t('advice.failedHint', app)), ...again);
    }
  }

  function show(app: { app: string }, { advice, read, unread }: Review, reads: boolean) {
    const said = new Map(advice.map((one) => [one.id, one]));
    const named = items.filter(({ id }) => said.get(id)?.keep);
    const fine = items.filter(({ id }) => said.get(id)?.keep === false);
    const silent = reads ? toRead.filter(({ id }) => !said.has(id)).length : 0;
    const list = (all: Item[]) => longList(all, (item) => nameRow(item, line(said.get(item.id)!.why)));
    const count = plural(named.length);
    answer(
      named.length > 0 ? t('advice.found', { ...app, ...count }) : t('advice.nothing', app),
      line(
        reads
          ? sentences(
              t('advice.read', plural(read)),
              unread > 0 ? t('advice.unread', plural(unread)) : null,
              silent > 0 ? t('advice.silent', plural(silent)) : null,
              t('advice.canBeWrong'),
            )
          : t('advice.caveat'),
      ),
      ...(named.length > 0
        ? [...list(named), el('div', { class: 'choices' }, button({ class: 'button main' }, () => keep(named), t('advice.keep', count)))]
        : []),
      fine.length > 0
        ? el('details', {}, el('summary', {}, t('advice.fine', plural(fine.length)), icon('arrow')), ...list(fine))
        : null,
    );
  }

  left.addEventListener('abort', () => void stopAsking());
  if (stay > 0) {
    draw(t('advice.kept', plural(stay)), line(t('advice.keptHint')));
  } else {
    element.hidden = true;
    void advisers.then(async (apps) => {
      if (apps.length === 0) return;
      await offer();
      element.hidden = false;
    });
  }
  return element;
}
