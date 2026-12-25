// How one piece of the heap looks.
import type { Look } from './look';
import { heightOf, widthOf, type Heap, type Piece } from './pile';

/** The round corners of a block, as in the social preview. */
export const RADIUS = 9 / 54;

/** Where a piece lies. `tone` is one of the shades of violet, or the color of the project copy. */
export interface Lying {
  piece: Piece;
  x: number;
  y: number;
  angle: number;
  tone: 'copy' | number;
}

/** Light comes from above: what lies deep in the heap is darker. */
export function tones({ pieces, poses }: Heap): Lying[] {
  const above = (x: number) =>
    pieces.reduce((top, piece, i) => (Math.abs(poses[i][0] - x) < widthOf(piece) / 2 ? Math.max(top, poses[i][1] + heightOf(piece) / 2) : top), 0);
  return pieces.map((piece, i) => {
    const [x, y, angle] = poses[i];
    const depth = (above(x) - y - heightOf(piece) / 2) / 1.7 + piece.shade * 1.6;
    return { piece, x, y, angle, tone: piece.part === 'copy' ? 'copy' : Math.min(4, Math.max(0, Math.floor(depth))) };
  });
}

/**
 * Draws it around 0, 0, in units of the scene. With `outline`, it is only the empty shape of what may go: a color and
 * a width.
 */
export function drawPiece(c: CanvasRenderingContext2D, { piece, angle, tone }: Lying, look: Look, outline?: [color: string, width: number]) {
  const { columns, rows, side } = piece;
  const w = widthOf(piece), h = heightOf(piece);
  const square = (x: number, y: number) => {
    c.beginPath();
    const inset = outline ? outline[1] / 2 : 0;
    c.roundRect(x + inset, y + inset, side - 2 * inset, side - 2 * inset, Math.min(RADIUS, side * 0.28));
    if (outline) c.stroke();
    else c.fill();
  };
  c.fillStyle = tone === 'copy' ? look.copy : look.packages[tone];
  if (outline) [c.strokeStyle, c.lineWidth] = outline;
  const row = rows > 1 ? 1 : 0;
  if (piece.named && !outline) {
    // A darker ribbon behind the blocks carries the name over the gaps. The blocks keep their exact size.
    const color = c.fillStyle;
    c.fillStyle = look.ribbon;
    c.fillRect(-w / 2 + side / 2, row - h / 2 + side * 0.08, w - side, side * 0.84);
    c.fillStyle = color;
  }
  for (let y = 0; y < rows; y++) for (let x = 0; x < columns; x++) square(x - w / 2, y - h / 2);
  if (!piece.named) return;
  // Never on its head.
  const turned = Math.cos(angle) < 0;
  if (turned) c.rotate(Math.PI);
  c.fillStyle = outline ? outline[0] : look.name;
  // Drawn at 10 px and made smaller, because tiny font sizes get rounded.
  c.font = '800 10px Nunito, sans-serif';
  c.textAlign = 'center';
  c.textBaseline = 'middle';
  const size = Math.min(0.058, (w - 0.3) / c.measureText(piece.of).width);
  c.scale(size, size);
  c.fillText(piece.of, 0, ((row + side / 2 - h / 2) * (turned ? -1 : 1)) / size + 0.6);
}
