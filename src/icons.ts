/** Drawn on 16 x 16 with lines only, so they follow the color of the text, also in a high contrast theme. */
const PATHS = {
  arrow: 'm4 6 4 4 4-4',
  folder: 'M1.75 12.25v-8.5a1 1 0 0 1 1-1h3.1l1.6 1.75h5.8a1 1 0 0 1 1 1v6.75a1 1 0 0 1-1 1H2.75a1 1 0 0 1-1-1Z',
  warning: 'M8 2 14.5 13.5h-13ZM8 6.25v3.5M8 11.6v.15',
  search: 'M11.5 7a4.5 4.5 0 1 1-9 0 4.5 4.5 0 0 1 9 0Zm-1.3 3.2L14 14',
  clear: 'm4 4 8 8M12 4l-8 8',
  file: 'M9.25 1.75H4.5a1 1 0 0 0-1 1v10.5a1 1 0 0 0 1 1h7a1 1 0 0 0 1-1V5ZM9.25 1.75V5h3.25M6 8.25h4M6 11h4',
  out: 'M6 4h6v6M12 4l-8 8',
};

const SVG = 'http://www.w3.org/2000/svg';

/** Always beside words that say the same, so a screen reader skips it. */
export function icon(name: keyof typeof PATHS): SVGSVGElement {
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('viewBox', '0 0 16 16');
  svg.setAttribute('class', `icon ${name}`);
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(SVG, 'path');
  path.setAttribute('d', PATHS[name]);
  svg.append(path);
  return svg;
}
