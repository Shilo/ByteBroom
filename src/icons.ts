import { el, type Child } from './dom';

/** Drawn on 16 x 16 with lines only, so they follow the color of the text, also in a high contrast theme. */
const PATHS = {
  arrow: 'm6 4 4 4-4 4',
  ask: 'M14 7.75A5.75 5.5 0 0 1 5.6 12.6L2.25 13.75 3.3 10.7A5.75 5.5 0 1 1 14 7.75ZM6.75 6.4a1.6 1.6 0 1 1 2.35 1.4c-.55.3-.8.6-.8 1.1M8.3 10.6v.1',
  back: 'M13 8H3M7 4 3 8l4 4',
  bin: 'M2.5 4.25h11M12.25 4.25l-.6 8.6a1 1 0 0 1-1 .9h-5.3a1 1 0 0 1-1-.9l-.6-8.6M6 4.25V2.75a.75.75 0 0 1 .75-.75h2.5a.75.75 0 0 1 .75.75v1.5',
  check: 'm3 8.5 3.25 3.25L13 5',
  clear: 'm4 4 8 8M12 4l-8 8',
  folder: 'M1.75 12.25v-8.5a1 1 0 0 1 1-1h3.1l1.6 1.75h5.8a1 1 0 0 1 1 1v6.75a1 1 0 0 1-1 1H2.75a1 1 0 0 1-1-1Z',
  gear: 'M6.73 3.42 6.84 1.76H9.16L9.27 3.42 10.34 3.87 11.6 2.77 13.23 4.4 12.13 5.66 12.58 6.73 14.24 6.84V9.16L12.58 9.27 12.13 10.34 13.23 11.6 11.6 13.23 10.34 12.13 9.27 12.58 9.16 14.24H6.84L6.73 12.58 5.66 12.13 4.4 13.23 2.77 11.6 3.87 10.34 3.42 9.27 1.76 9.16V6.84L3.42 6.73 3.87 5.66 2.77 4.4 4.4 2.77 5.66 3.87ZM10 8a2 2 0 1 1-4 0 2 2 0 0 1 4 0Z',
  gone: 'M14.25 8a6.25 6.25 0 1 1-12.5 0 6.25 6.25 0 0 1 12.5 0ZM10 6l-4 4M6 6l4 4',
  info: 'M14.25 8a6.25 6.25 0 1 1-12.5 0 6.25 6.25 0 0 1 12.5 0ZM8 7.5v3.25M8 5.2v.1',
  maximize: 'M3.5 3.5h9v9h-9Z',
  minimize: 'M3 8h10',
  out: 'M6 4h6v6M12 4l-8 8',
  restore: 'M3.5 5.5h7v7h-7ZM5.5 5.5v-2h7v7h-2',
  scan: 'M13.25 8a5.25 5.25 0 1 1-1.6-3.75l1.6 1.55M13.25 2.75V5.8H10.2',
  search: 'M11.5 7a4.5 4.5 0 1 1-9 0 4.5 4.5 0 0 1 9 0Zm-1.3 3.2L14 14',
  stay: 'M4.25 7.25h7.5a.75.75 0 0 1 .75.75v5a.75.75 0 0 1-.75.75h-7.5A.75.75 0 0 1 3.5 13V8a.75.75 0 0 1 .75-.75ZM5.25 7.25V5a2.75 2.75 0 0 1 5.5 0v2.25',
  warning: 'M8 2 14.5 13.5h-13ZM8 6.25v3.5M8 11.6v.15',
};

export type IconName = keyof typeof PATHS;

const SVG = 'http://www.w3.org/2000/svg';

/** Always beside words that say the same, so a screen reader skips it. */
export function icon(name: IconName): SVGSVGElement {
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('viewBox', '0 0 16 16');
  svg.setAttribute('class', `icon icon-${name}`);
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(SVG, 'path');
  path.setAttribute('d', PATHS[name]);
  svg.append(path);
  return svg;
}

/** An icon and the words that it stands for. */
export const sign = (name: IconName, kind: '' | 'good' | 'look' | 'strong', ...words: Child[]) =>
  el('span', { class: `sign ${kind}` }, icon(name), el('span', {}, ...words));
