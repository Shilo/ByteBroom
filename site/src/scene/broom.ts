// The broom of the social preview, as a thing in the scene. The logo and the icon are never touched.
// Its shape has the numbers of src-tauri/icons/icon.svg. 0, 0 is the middle of its foot, y points down.

/** One unit of the scene in the numbers of the icon: 1.8 times the icon stands beside blocks of 54. */
const SCALE = 1.8 / 54;
const FOOT_X = 116;
const FOOT_Y = 220;

export const BROOM_WIDTH = 112 * SCALE;
export const BROOM_HEIGHT = 274 * SCALE;
export const HANDLE = 36 * SCALE;
const NECK = 128;

function bristles() {
  const shape = new Path2D();
  // The outline of "M100 134H132L166 214H66Z" with a round edge of 6.
  shape.moveTo(100, 128);
  shape.lineTo(132, 128);
  shape.quadraticCurveTo(136, 128, 137.5, 131.7);
  shape.lineTo(171.5, 211.7);
  shape.quadraticCurveTo(174.5, 220, 166, 220);
  // Between the bristles is air.
  for (const x of [134, 98]) {
    shape.lineTo(x + 5, 220);
    shape.lineTo(x + 5, 194);
    shape.arc(x, 194, 5, 0, Math.PI, true);
    shape.lineTo(x - 5, 220);
  }
  shape.lineTo(66, 220);
  shape.quadraticCurveTo(57.5, 220, 60.5, 211.7);
  shape.lineTo(94.5, 131.7);
  shape.quadraticCurveTo(96, 128, 100, 128);
  shape.closePath();
  return shape;
}

let shape: Path2D | undefined;

/** `bend` is how far the tips stay behind the neck. The canvas is already in units of the scene. */
export function drawBroom(c: CanvasRenderingContext2D, bend: number, handle: string, straw: string) {
  shape ??= bristles();
  c.save();
  c.scale(SCALE, SCALE);
  c.translate(-FOOT_X, -FOOT_Y);
  c.strokeStyle = handle;
  c.lineWidth = 36;
  c.lineCap = 'round';
  c.beginPath();
  c.moveTo(116, -36);
  c.lineTo(116, 98);
  c.stroke();
  c.transform(1, 0, bend, 1, -bend * NECK, 0);
  c.fillStyle = straw;
  c.fill(shape);
  c.restore();
}
