import { askAdviser, findAdvisers, stopAsking } from './backend';
import type { Plan } from './choose';
import { button, el, type Child } from './dom';
import { plural } from './format';
import { announce } from './frame';
import { getLocale, t } from './i18n';
import { longList } from './long-list';
import type { Advice, App, Item } from './model';
import { line, nameRow } from './review';
import { appName } from './text';

/** Looked up once, so that the offer is there when the review opens. */
const advisers = findAdvisers().catch((error): App[] => {
  console.error(error);
  return [];
});

/**
 * An optional second opinion from an AI app on this PC. It only points at items. What is chosen changes only when a
 * person presses `keep`. `left` ends when the review does. `stay` items were taken off the list this way before.
 */
export function advicePart({ items }: Plan, stay: number, keep: (items: Item[]) => void, left: AbortSignal): HTMLElement {
  const element = el('section', { class: 'part advice' });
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
  const buttons = async () => {
    const apps = await advisers;
    const all = apps.map((app, index) =>
      button({ class: index === 0 ? 'button main' : 'button' }, () => void ask(app), t('advice.ask', { app: appName(app) })),
    );
    return el('div', { class: 'choices' }, ...all);
  };
  const offer = async () => draw(t('advice.title'), line(t('advice.about')), line(t('advice.sends')), await buttons());

  async function ask(own: App) {
    const turn = ++asking;
    const app = { app: appName(own) };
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
      const found = await askAdviser(own, items.map(({ id }) => id), getLocale());
      if (turn === asking && !left.aborted) show(app, found);
    } catch (error) {
      if (turn !== asking || left.aborted) return;
      console.error(error);
      const again = await buttons();
      answer(t('advice.failed', app), line(t('advice.failedHint', app)), again);
    }
  }

  function show(app: { app: string }, found: Advice[]) {
    if (found.length === 0) return answer(t('advice.nothing', app), line(t('advice.caveat')));
    const why = new Map(found.map((advice) => [advice.id, advice.why]));
    const named = items.filter(({ id }) => why.has(id));
    const count = plural(named.length);
    answer(
      t('advice.found', { ...app, ...count }),
      line(t('advice.caveat')),
      ...longList(named, (item) => nameRow(item, line(why.get(item.id)!))),
      el('div', { class: 'choices' }, button({ class: 'button main' }, () => keep(named), t('advice.keep', count))),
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
