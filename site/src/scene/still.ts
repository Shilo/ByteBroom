// The same heap without the broom. It shows what may go as empty shapes, and what stays as solid blocks.
import heaps from 'virtual:heaps';
import { onTheme, theme } from '../theme';
import { LOOKS } from './look';
import { drawPiece, tones } from './piece';
import type { Part } from './pile';

/** `gone` is what may go, `look` is what a person has to look at first. */
export type Shown = Record<Exclude<Part, 'page'>, 'gone' | 'stays' | 'look'>;

/** Fills `host`. The heap stands in the middle, on the lower edge. */
export function createStill(host: HTMLElement, shown: Shown) {
  const canvas = document.createElement('canvas');
  const c = canvas.getContext('2d')!;
  host.append(canvas);
  const heap = heaps.narrow;
  const lying = tones(heap);
  let width = 0, height = 0;

  function draw() {
    if (width === 0) return;
    const look = LOOKS[theme()];
    const ratio = Math.min(devicePixelRatio, 3);
    c.setTransform(ratio, 0, 0, ratio, 0, 0);
    c.clearRect(0, 0, width, height);
    const unit = Math.min((width - 8) / (heap.width + 0.4), (height - 8) / (heap.height + 0.2));
    const left = (width - heap.width * unit) / 2;
    const line = 1.5 / unit;
    // Solid blocks lie over the empty shapes.
    for (const isSolid of [false, true])
      for (const one of lying) {
        const state = shown[one.piece.part as keyof Shown];
        if ((state !== 'gone') !== isSolid) continue;
        c.save();
        c.translate(left + one.x * unit, height - 2 - one.y * unit);
        c.rotate(-one.angle);
        c.scale(unit, unit);
        drawPiece(c, one, look, isSolid ? undefined : [look.empty, line]);
        if (state === 'look') {
          c.scale(1.18, 1.18);
          drawPiece(c, { ...one, piece: { ...one.piece, named: false } }, look, [look.look, line * 1.6]);
        }
        c.restore();
      }
  }

  new ResizeObserver(() => {
    const box = host.getBoundingClientRect();
    if (box.width === 0) return;
    [width, height] = [box.width, box.height];
    const ratio = Math.min(devicePixelRatio, 3);
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    draw();
  }).observe(host);
  onTheme(draw);
  void document.fonts.load('800 10px Nunito').then(draw);

  return {
    show(next: Shown) {
      shown = next;
      draw();
    },
  };
}
