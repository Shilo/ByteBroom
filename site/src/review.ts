import { formatNumber } from 'whisper-i18n';
import { button, el } from '../../src/dom';
import { icon } from '../../src/icons';
import { size } from './facts';
import { app, getLocale, t } from './i18n';
import './review.css';

interface ReviewSizes {
  packages: Record<string, number>;
  copy: number;
}

export function openReview(sizes: ReviewSizes): Promise<boolean> {
  const dialog = el('dialog', { class: 'sweep-review' });
  dialog.setAttribute('aria-labelledby', 'sweep-review-title');
  const locale = getLocale();
  const formatSize = (bytes: number) => size(bytes, locale);
  const packages = Object.entries(sizes.packages).sort((left, right) => right[1] - left[1]);
  const total = packages.reduce((sum, [, bytes]) => sum + bytes, 0);
  const items = { count: 2, n: formatNumber(2, undefined, locale) };

  const title = el('h2', { class: 'sweep-review-title' }, app('review.titleCount', items));
  title.id = 'sweep-review-title';
  title.tabIndex = -1;
  title.autofocus = true;
  const close = button({ class: 'sweep-review-close' }, () => dialog.close(), icon('back'), app('back'));

  function summary(fate: 'gone' | 'bin', bytes: number) {
    const line = el('span', { class: 'sweep-review-fate ' + fate });
    line.append(icon(fate), app(fate === 'gone' ? 'fate.good' : 'fate.bin'), el('strong', {}, formatSize(bytes)));
    return line;
  }

  const totals = el('div', { class: 'sweep-review-totals' });
  totals.append(summary('gone', total), summary('bin', sizes.copy));

  const confirm = button({ class: 'sweep-review-confirm' }, () => dialog.close('confirmed'), app('review.confirmCount', items));
  const actions = el('div', { class: 'sweep-review-actions' });
  actions.append(confirm, el('p', { class: 'sweep-review-note' }, app('review.notYet')));

  const head = el('header', { class: 'sweep-review-head' });
  head.append(close, title, totals, actions);

  function list(entries: [string, number][]) {
    const rows = el('ul', { class: 'sweep-review-list' });
    for (const [name, bytes] of entries) {
      const row = el('li', {});
      row.append(el('span', {}, name), el('span', {}, formatSize(bytes)));
      rows.append(row);
    }
    return rows;
  }

  function part(fate: 'gone' | 'bin', words: string) {
    const section = el('section', { class: 'sweep-review-part' });
    const heading = el('h3', { class: 'sweep-review-fate ' + fate });
    heading.append(icon(fate), words);
    section.append(heading);
    return section;
  }

  const permanent = part('gone', app('review.forGood'));
  permanent.append(
    el('p', {}, app('review.byHand')),
    el('p', { class: 'sweep-review-note' }, app('review.rebuild', { count: 1, n: formatNumber(1, undefined, locale) })),
    list(packages.slice(0, 5)),
  );
  if (packages.length > 5) {
    const more = el('details', { class: 'sweep-review-more' });
    const count = packages.length - 5;
    more.append(
      el('summary', {}, t('review.morePackages', { count, n: formatNumber(count, undefined, locale) })),
      list(packages.slice(5)),
    );
    permanent.append(more);
  }

  const bin = part('bin', app('review.toBin'));
  bin.append(
    el('p', {}, app('review.restore')),
    list([[t('mess.copy'), sizes.copy]]),
  );
  const body = el('div', { class: 'sweep-review-body' });
  body.append(permanent, bin, el('p', { class: 'sweep-review-disclaimer' }, t('review.example', { anyAge: app('filter.any') })));
  dialog.append(head, body);

  let startedOutside = false;
  dialog.addEventListener('pointerdown', (event) => { startedOutside = event.target === dialog; });
  dialog.addEventListener('click', (event) => {
    if (startedOutside && event.target === dialog) dialog.close();
  });

  return new Promise((resolve) => {
    dialog.addEventListener('close', () => {
      dialog.remove();
      resolve(dialog.returnValue === 'confirmed');
    }, { once: true });
    document.body.append(dialog);
    dialog.showModal();
    title.focus();
  });
}
