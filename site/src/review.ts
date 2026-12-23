import { formatNumber } from 'whisper-i18n';
import { size } from './facts';
import { app, getLocale, t } from './i18n';
import './review.css';

interface ReviewSizes {
  packages: Record<string, number>;
  copy: number;
}

function element<Tag extends keyof HTMLElementTagNameMap>(tag: Tag, className: string, text?: string) {
  const node = document.createElement(tag);
  node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function mark(fate: 'gone' | 'bin') {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  svg.setAttribute('viewBox', '0 0 16 16');
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(svg.namespaceURI, 'path');
  path.setAttribute('d', fate === 'gone'
    ? 'M14.5 8a6.5 6.5 0 1 1-13 0 6.5 6.5 0 0 1 13 0ZM6 6l4 4m0-4-4 4'
    : 'M2.5 4.25h11M3.75 4.25l.6 8.6a1 1 0 0 0 1 .9h5.3a1 1 0 0 0 1-.9l.6-8.6M6 4.25V2.75a.75.75 0 0 1 .75-.75h2.5a.75.75 0 0 1 .75.75v1.5');
  svg.append(path);
  return svg;
}

export function openReview(sizes: ReviewSizes): Promise<boolean> {
  const dialog = element('dialog', 'sweep-review');
  dialog.setAttribute('aria-labelledby', 'sweep-review-title');
  const locale = getLocale();
  const formatSize = (bytes: number) => size(bytes, locale);
  const packages = Object.entries(sizes.packages).sort((left, right) => right[1] - left[1]);
  const total = packages.reduce((sum, [, bytes]) => sum + bytes, 0);
  const items = { count: 2, n: formatNumber(2, undefined, locale) };

  const title = element('h2', 'sweep-review-title', app('review.titleCount', items));
  title.id = 'sweep-review-title';
  title.tabIndex = -1;
  title.autofocus = true;
  const close = element('button', 'sweep-review-close', app('back'));
  close.type = 'button';
  close.addEventListener('click', () => dialog.close());

  function summary(fate: 'gone' | 'bin', bytes: number) {
    const line = element('span', 'sweep-review-fate ' + fate);
    line.append(mark(fate), app(fate === 'gone' ? 'fate.good' : 'fate.bin'), element('strong', '', formatSize(bytes)));
    return line;
  }

  const totals = element('div', 'sweep-review-totals');
  totals.append(summary('gone', total), summary('bin', sizes.copy));

  const confirm = element('button', 'sweep-review-confirm', app('review.confirmCount', items));
  confirm.type = 'button';
  confirm.addEventListener('click', () => dialog.close('confirmed'));
  const actions = element('div', 'sweep-review-actions');
  actions.append(confirm, element('p', 'sweep-review-note', app('review.notYet')));

  const head = element('header', 'sweep-review-head');
  head.append(close, title, totals, actions);

  function list(entries: [string, number][]) {
    const rows = element('ul', 'sweep-review-list');
    for (const [name, bytes] of entries) {
      const row = element('li', '');
      row.append(element('span', '', name), element('span', '', formatSize(bytes)));
      rows.append(row);
    }
    return rows;
  }

  function part(fate: 'gone' | 'bin', words: string) {
    const section = element('section', 'sweep-review-part');
    const heading = element('h3', 'sweep-review-fate ' + fate);
    heading.append(mark(fate), words);
    section.append(heading);
    return section;
  }

  const permanent = part('gone', app('review.forGood'));
  permanent.append(
    element('p', '', app('review.byHand')),
    element('p', 'sweep-review-note', app('review.rebuild', { count: 1, n: formatNumber(1, undefined, locale) })),
    list(packages.slice(0, 5)),
  );
  if (packages.length > 5) {
    const more = element('details', 'sweep-review-more');
    const count = packages.length - 5;
    more.append(
      element('summary', '', t('review.morePackages', { count, n: formatNumber(count, undefined, locale) })),
      list(packages.slice(5)),
    );
    permanent.append(more);
  }

  const bin = part('bin', app('review.toBin'));
  bin.append(
    element('p', '', app('review.restore')),
    list([[t('mess.copy'), sizes.copy]]),
  );
  const body = element('div', 'sweep-review-body');
  body.append(permanent, bin, element('p', 'sweep-review-disclaimer', t('review.example', { anyAge: app('filter.any') })));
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
