import weights from 'virtual:weights';
import { localeName } from 'whisper-i18n';
import { action, el, setText } from '../../src/dom';
import { size } from './facts';
import { app, chosenLanguage, getLocale, languages, onLanguage, setLanguage, start, t, type AppKey, type Key } from './i18n';
import leftovers from './leftovers.json';
import { createMenu } from './menu';
import { createWhatIf } from './what-if';
import { createWindow } from './window';
import { openReview } from './review';
import { MB } from './scene/pile';
import { createScene } from './scene/scene';
import { createShare } from './share';
import { chosenTheme, setTheme, type Theme } from './theme';

const find = <E extends HTMLElement>(selector: string) => document.querySelector<E>(selector)!;

/** Fills every text that index.html names: `data-t` are the site's, `data-a` the app's. */
function write() {
  for (const one of document.querySelectorAll<HTMLElement>('[data-t]')) setText(one, t(one.dataset.t as Key));
  for (const one of document.querySelectorAll<HTMLElement>('[data-a]')) setText(one, app(one.dataset.a as AppKey));
  for (const name of ['content', 'aria-label'])
    for (const one of document.querySelectorAll(`[data-t-${name}]`)) one.setAttribute(name, t(one.getAttribute(`data-t-${name}`) as Key));
  for (const one of document.querySelectorAll<HTMLElement>('[data-size]')) setText(one, sizes()[one.dataset.size as keyof ReturnType<typeof sizes>]);
}

const packageBytes = Object.values(leftovers.packages).reduce((sum, bytes) => sum + bytes, 0);
const sizes = () => ({
  page: size(leftovers.page, getLocale()),
  copy: size(leftovers.copy, getLocale()),
  packages: size(packageBytes, getLocale()),
});

function menus() {
  const language = createMenu(
    () => ({
      label: t('bar.language'),
      icon: 'language',
      text: localeName(getLocale()),
      short: getLocale().slice(0, 2).toUpperCase(),
      value: chosenLanguage() ?? '',
      choices: [{ value: '', name: t('bar.automatic') }, ...[...languages].sort((a, b) => Number(b === 'en') - Number(a === 'en')).map((id) => ({ value: id, name: localeName(id), lang: id, note: size(weights[id], getLocale()) }))],
      hint: t('bar.onlyOne'),
    }),
    (value) => void setLanguage(value || undefined),
  );
  const colors = createMenu(
    () => ({
      label: t('bar.theme'),
      icon: chosenTheme() ?? 'auto',
      value: chosenTheme() ?? '',
      choices: [
        { value: '', name: t('bar.automatic'), icon: 'auto' },
        { value: 'light', name: t('bar.light'), icon: 'light' },
        { value: 'dark', name: t('bar.dark'), icon: 'dark' },
      ],
    }),
    (value) => {
      setTheme((value || undefined) as Theme | undefined);
      colors.update();
    },
  );
  find('.tools').append(language.element, colors.element);
  onLanguage(() => {
    language.update();
    colors.update();
  });
}

/** The heap, its review, and what is said after the sweep. */
function mess() {
  const words = find('.words');
  const scene = createScene(find('.stage'), {
    page: leftovers.page / MB,
    pageAt: () => words.getBoundingClientRect().left,
  });
  const before = find('.mess .before');
  const after = find('.mess .after');
  const [freed, drawing, binned] = after.children;
  const until = el('p', { class: 'until soft' }, el('span', {}), el('span', { 'aria-hidden': 'true' }));
  const press = action({ class: 'button review' }, () => void (scene.isClean ? back() : clean()));
  find('.floor .foot').append(until, press);

  function write() {
    const { isClean } = scene;
    setText(until.children[0], `${t('mess.try')} ${app('choose.until')}`);
    // What the bin still holds stands at the button, and is read out together with the result.
    const inBin = `${app('done.moreInBin', { size: sizes().copy })} ${app('done.emptyBin')}`;
    setText(until.children[1], inBin);
    until.children[0].classList.toggle('away', isClean);
    until.children[1].classList.toggle('away', !isClean);
    setText(press, isClean ? t('mess.putBack') : app('choose.review'));
    setText(freed, isClean ? app('done.freed', { size: sizes().packages }) : '');
    setText(drawing, isClean ? t('mess.drawing') : '');
    setText(binned, isClean ? inBin : '');
    // Only the page is left in the picture.
    find('.stage').setAttribute('aria-label', t(isClean ? 'mess.page' : 'mess.picture'));
    before.classList.toggle('away', isClean);
    before.inert = isClean;
  }

  async function clean() {
    if (!(await openReview(leftovers))) return;
    find('.stage').scrollIntoView({ block: 'nearest', behavior: 'instant' });
    press.setAttribute('aria-disabled', 'true');
    await scene.sweep();
    press.removeAttribute('aria-disabled');
    write();
  }

  async function back() {
    press.setAttribute('aria-disabled', 'true');
    await scene.putBack();
    press.removeAttribute('aria-disabled');
    write();
  }

  onLanguage(write);
  write();
}

/** The main action is always in reach: the bars show it while the page itself does not. */
function reach() {
  const shown = new Set<Element>();
  const watch = (places: string, bar: string) => {
    const seen = new IntersectionObserver((entries) => {
      for (const { target, isIntersecting } of entries) isIntersecting ? shown.add(target) : shown.delete(target);
      find(bar).toggleAttribute('data-away', all.some((one) => shown.has(one)));
    });
    const all = [...document.querySelectorAll(places)];
    for (const one of all) seen.observe(one);
  };
  watch('.act', '.bar-go');
  // The start has its own big button at the bottom of a phone.
  watch('.start, .end', '.reach');
}

await start();
write();
onLanguage(write);
menus();
mess();
reach();
find('#what-if').replaceWith(createWhatIf());
find('#window').replaceWith(createWindow());
for (const place of document.querySelectorAll('.link-buttons')) place.append(createShare());
delete document.documentElement.dataset.wait;
