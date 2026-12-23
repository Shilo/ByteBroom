// Drawn on 16 x 16 with lines only, like the icons of the app.
const PATHS = {
  arrow: 'm4.5 6.5 3.5 3.5 3.5-3.5',
  auto: 'M14.25 8a6.25 6.25 0 1 1-12.5 0 6.25 6.25 0 0 1 12.5 0ZM8 1.75v12.5M8 4.5l4 0M8 7.5h6M8 10.5h5',
  check: 'm3 8.5 3.25 3.25L13 5',
  language: 'M1.75 3.75h7.5M5.5 2v1.75M7.75 3.75c-.6 2.9-2.6 5-5.5 6.25M3.6 6c.9 1.7 2.3 3 4.1 3.8M7.5 14l3.4-8 3.4 8M8.7 11.4h4.4',
  light: 'M10.75 8a2.75 2.75 0 1 1-5.5 0 2.75 2.75 0 0 1 5.5 0ZM8 1.5v1.25M8 13.25v1.25M1.5 8h1.25M13.25 8h1.25M3.4 3.4l.9.9M11.7 11.7l.9.9M3.4 12.6l.9-.9M11.7 4.3l.9-.9',
  dark: 'M13.5 9.6A5.9 5.9 0 0 1 6.4 2.5a5.75 5.75 0 1 0 7.1 7.1Z',
};

export type IconName = keyof typeof PATHS;

const SVG = 'http://www.w3.org/2000/svg';

/** Always beside words that say the same, so a screen reader skips it. */
export function icon(name: IconName): SVGSVGElement {
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('viewBox', '0 0 16 16');
  svg.setAttribute('class', 'icon');
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(SVG, 'path');
  path.setAttribute('d', PATHS[name]);
  svg.append(path);
  return svg;
}
