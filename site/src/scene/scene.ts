// The heap of blocks, the broom, and the one big moment: the sweep. Nothing here moves before somebody confirms.
import heaps from 'virtual:heaps';
import { onTheme, theme } from '../theme';
import { BROOM_HEIGHT, BROOM_WIDTH, drawBroom, HANDLE } from './broom';
import { LOOKS, type Look } from './look';
import { BLOCK, CRUMB, heightOf, randomFrom, widthOf, type Heap, type Piece } from './pile';
import { body, World, type Body } from './solver';

const DT = 1 / 120;
/** How long the broom needs from its place to the edge of the page, in seconds. */
const PUSH = 1.25;
const RADIUS = 9 / 54;

/** Something to draw. A crate that broke is drawn as its blocks. */
interface Thing {
  piece: Piece;
  x: number;
  y: number;
  angle: number;
  tone: string | number;
  one?: Body;
  /** Crumbs fall and slide by themselves. */
  vx: number;
  vy: number;
  gone: boolean;
}

interface Puff {
  x: number;
  y: number;
  vx: number;
  vy: number;
  size: number;
  age: number;
  life: number;
}

/** One moment of a sweep, kept so that everything can go back the same way. */
interface Frame {
  things: [thing: Thing, x: number, y: number, angle: number][];
  broom: [x: number, angle: number, bend: number];
  puffs: [x: number, y: number, size: number][];
  bin: number;
}

export interface Scene {
  /** Ends when the floor is clean. */
  sweep(): Promise<void>;
  putBack(): Promise<void>;
  readonly isClean: boolean;
}

const calm = matchMedia('(prefers-reduced-motion: reduce)');

/**
 * `pageAt` says where the block of this page stands, in pixels from the left. `page` is its size in MB.
 */
export function createScene(host: HTMLElement, options: { page: number; pageAt: () => number }): Scene {
  const canvas = document.createElement('canvas');
  const c = canvas.getContext('2d')!;
  host.append(canvas);
  const pageSide = BLOCK * Math.sqrt(options.page);

  let width = 0, height = 0, unit = 1, base = 0;
  let heap: Heap = heaps.wide;
  let things: Thing[] = [];
  let specks: [x: number, y: number, size: number][] = [];
  let rest = { x: 0, angle: 0 };
  let broom: Frame['broom'] = [0, 0, 0];
  let puffs: Puff[] = [];
  /** 0 is above the page, 1 on the floor. */
  let bin = 0;
  let state: 'full' | 'moving' | 'clean' = 'full';
  let film: Frame[] = [];

  const binX = () => 3.2;
  const BIN = { width: 3, height: 2.9 };

  function lay() {
    heap = width < 700 ? heaps.narrow : heaps.wide;
    const poses = heap.poses;
    const above = (x: number) =>
      heap.pieces.reduce((top, piece, i) => (Math.abs(poses[i][0] - x) < widthOf(piece) / 2 ? Math.max(top, poses[i][1] + heightOf(piece) / 2) : top), 0);
    things = heap.pieces.map((piece, i) => {
      const [x, y, angle] = poses[i];
      // Light comes from above: what lies deep in the heap is darker.
      const depth = (above(x) - y - heightOf(piece) / 2) / 1.7 + piece.shade * 1.6;
      const tone = piece.part === 'copy' ? 'copy' : Math.min(4, Math.max(0, Math.floor(depth)));
      return { piece, x, y, angle, tone, vx: 0, vy: 0, gone: false };
    });
    const random = randomFrom(4);
    specks = Array.from({ length: 70 }, () => [-3 + random() ** 1.4 * (heap.width + 3), random() ** 3 * 0.12, 0.05 + random() * 0.09]);
    rest = lean();
    broom = [rest.x, rest.angle, 0.02];
    puffs = [];
    bin = 0;
  }

  /** The broom leans on the heap: it tips to the right until the handle touches something. */
  function lean() {
    const x = -BROOM_WIDTH / 2 - 0.15;
    const world = new World();
    let touches = false;
    world.touched = () => (touches = true);
    const handle = body(0, 0, HANDLE, BROOM_HEIGHT);
    world.add(handle);
    for (const { piece, x, y, angle } of things) if (piece.side >= CRUMB) world.add(body(x, y, widthOf(piece), heightOf(piece), angle, 0));
    for (let angle = 0; angle < 0.7; angle += 0.01) {
      handle.x = x + Math.sin(angle) * (BROOM_HEIGHT / 2);
      handle.y = Math.cos(angle) * (BROOM_HEIGHT / 2);
      handle.angle = -angle;
      handle.vx = handle.vy = handle.spin = 0;
      world.step(1e-6, 0);
      if (touches) return { x, angle };
    }
    return { x, angle: 0.3 };
  }

  function resize() {
    const box = host.getBoundingClientRect();
    if (box.width === 0 || (box.width === width && box.height === height)) return;
    const isOther = width === 0 || width < 700 !== box.width < 700;
    [width, height] = [box.width, box.height];
    if (isOther) {
      lay();
      if (state === 'clean') finish();
    }
    // A strip of floor in front of the heap, for shadows.
    const across = width < 700 ? (width - 24) / (heap.width + BROOM_WIDTH + 2.1) : width * 0.0295;
    unit = Math.min(across, 66, (height - 24) / (heap.height + 0.6));
    base = height - Math.round(unit * 0.55);
    const ratio = Math.min(devicePixelRatio, 3);
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    draw();
  }

  /** From units to pixels: the heap ends at the right edge of the page. */
  const left = (x: number) => width - (heap.width - x) * unit;

  const at = (x: number, y: number, angle: number, paint: () => void) => {
    c.save();
    c.translate(left(x), base - y * unit);
    c.rotate(-angle);
    c.scale(unit, unit);
    paint();
    c.restore();
  };

  const square = (x: number, y: number, side: number, wide = side) => {
    c.beginPath();
    c.roundRect(x, y, wide, side, Math.min(RADIUS, side * 0.28));
    c.fill();
  };

  function drawPiece({ piece, angle, tone }: Thing, look: Look) {
    const { columns, rows, side } = piece;
    const w = widthOf(piece), h = heightOf(piece);
    c.fillStyle = tone === 'copy' ? look.copy : look.packages[tone as number];
    const row = rows > 1 ? 1 : 0;
    for (let y = 0; y < rows; y++)
      if (piece.named && y === row) square(-w / 2, y - h / 2, side, w);
      else for (let x = 0; x < columns; x++) square(x - w / 2, y - h / 2, side);
    if (!piece.named) return;
    // Never on its head.
    if (Math.cos(angle) < 0) c.rotate(Math.PI);
    const middle = (row + side / 2 - h / 2) * (Math.cos(angle) < 0 ? -1 : 1);
    c.fillStyle = look.name;
    c.font = '800 10px Nunito, sans-serif';
    c.textAlign = 'center';
    c.textBaseline = 'middle';
    // Drawn at 10 px and made smaller, because tiny font sizes get rounded.
    const size = Math.min(0.058, (w - 0.3) / c.measureText(piece.of).width);
    c.scale(size, size);
    c.fillText(piece.of, 0, middle / size + 0.6);
  }

  function drawBin(look: Look, front: boolean) {
    const { width: w, height: h } = BIN;
    const drop = (1 - bin) * (base / unit + h);
    at(binX(), drop, 0, () => {
      c.fillStyle = front ? look.bin : look.binInside;
      c.beginPath();
      if (front) {
        c.moveTo(-w / 2, -h * 0.72);
        c.lineTo(w / 2, -h * 0.72);
        c.lineTo(w * 0.4, -0.2);
        c.quadraticCurveTo(w * 0.39, 0, w * 0.32, 0);
        c.lineTo(-w * 0.32, 0);
        c.quadraticCurveTo(-w * 0.39, 0, -w * 0.4, -0.2);
        c.closePath();
        c.fill();
        c.beginPath();
        c.roundRect(-w / 2 - 0.15, -h * 0.8, w + 0.3, 0.36, 0.18);
      } else c.roundRect(-w / 2 + 0.1, -h * 0.9, w - 0.2, h * 0.4, 0.2);
      c.fill();
    });
  }

  function draw() {
    const look = LOOKS[theme()];
    const ratio = canvas.width / width;
    c.setTransform(ratio, 0, 0, ratio, 0, 0);
    c.clearRect(0, 0, width, height);
    c.fillStyle = look.floor;
    c.fillRect(0, base, width, height - base);

    // Shadows fall to the right on the floor.
    c.fillStyle = look.shadow;
    const shadow = (x: number, half: number, up: number) => {
      const fade = Math.max(0, 1 - up / 3);
      if (fade === 0) return;
      c.beginPath();
      c.moveTo(left(x - half), base);
      c.lineTo(left(x + half), base);
      c.lineTo(left(x + half) + unit * 0.5 * fade, base + unit * 0.22 * fade);
      c.lineTo(left(x - half) + unit * 0.5 * fade, base + unit * 0.22 * fade);
      c.fill();
    };
    for (const { piece, x, y, gone } of things) if (!gone) shadow(x, widthOf(piece) / 2, y - heightOf(piece) / 2);
    const [broomX, broomAngle, bend] = broom;
    shadow(broomX, BROOM_WIDTH / 2, 0);

    c.fillStyle = look.dust;
    if (state === 'full') for (const [x, y, size] of specks) c.fillRect(left(x), base + (y * 2 - size) * unit, size * unit, size * unit);

    // The page, always in the same place.
    const pageX = options.pageAt();
    c.fillStyle = look.shadow;
    c.beginPath();
    c.moveTo(pageX, base);
    c.lineTo(pageX + pageSide * unit, base);
    c.lineTo(pageX + (pageSide + 0.5) * unit, base + unit * 0.22);
    c.lineTo(pageX + 0.5 * unit, base + unit * 0.22);
    c.fill();
    c.fillStyle = look.page;
    c.beginPath();
    c.roundRect(pageX, base - pageSide * unit, pageSide * unit, pageSide * unit, RADIUS * unit);
    c.fill();

    if (bin > 0) drawBin(look, false);
    for (const thing of things) if (!thing.gone && thing.tone === 'copy' && bin > 0) at(thing.x, thing.y, thing.angle, () => drawPiece(thing, look));
    if (bin > 0) drawBin(look, true);
    for (const thing of things) if (!thing.gone && !(thing.tone === 'copy' && bin > 0)) at(thing.x, thing.y, thing.angle, () => drawPiece(thing, look));

    at(broomX, 0, -broomAngle, () => drawBroom(c, bend, look.handle, look.straw));

    c.fillStyle = look.dust;
    for (const { x, y, size, age, life } of puffs) {
      c.beginPath();
      c.arc(left(x), base - y * unit, size * unit * Math.sin(Math.min(1, (age / life) * 1.15 + 0.12) * Math.PI) ** 0.6 || 0, 0, 7);
      c.fill();
    }
  }

  /** How it looks after the sweep, without the way there. */
  function finish() {
    let place = 0;
    for (const thing of things) {
      if (thing.tone !== 'copy') thing.gone = true;
      else [thing.x, thing.y, thing.angle] = inBin(place++);
    }
    bin = 1;
    puffs = [];
    broom = [heap.width + 20, 0, 0];
    state = 'clean';
  }

  const inBin = (place: number): [number, number, number] => [binX() + [-0.62, 0.5, -0.1][place % 3], 2.05 + Math.floor(place / 3) * 0.8, [0.22, -0.3, 0.5][place % 3]];

  function sweep(): Promise<void> {
    if (state !== 'full') return Promise.resolve();
    if (calm.matches) {
      finish();
      draw();
      return Promise.resolve();
    }
    state = 'moving';
    film = [];
    const world = new World();
    const floor = body(heap.width / 2, -5, 400, 10, 0, 0);
    floor.friction = 0.5;
    // What pushes is as high as the page, so that nothing falls over the broom onto the clean floor.
    const pusher = body(rest.x, 14, 2, 30, 0, 0);
    pusher.friction = 0.25;
    world.add(floor, pusher);
    const owner = new Map<Body, Thing>();
    const give = (thing: Thing, vx = 0, vy = 0, spin = 0) => {
      const one = body(thing.x, thing.y, widthOf(thing.piece), heightOf(thing.piece), thing.angle);
      [one.vx, one.vy, one.spin] = [vx, vy, spin];
      thing.one = one;
      owner.set(one, thing);
      world.add(one);
    };
    for (const thing of things) if (thing.piece.side >= CRUMB) give(thing);

    const hit = new Set<Thing>();
    world.touched = (a, b) => {
      const other = a === pusher ? b : b === pusher ? a : null;
      const thing = other && owner.get(other);
      if (thing) hit.add(thing);
    };
    const random = randomFrom(9);
    const flights: { thing: Thing; from: [number, number, number]; to: [number, number, number]; time: number }[] = [];
    let copies = 0;

    const breakUp = (thing: Thing) => {
      const { one, piece } = thing;
      if (!one || piece.columns * piece.rows === 1) return;
      world.remove(one);
      owner.delete(one);
      thing.gone = true;
      const cos = Math.cos(one.angle), sin = Math.sin(one.angle);
      const w = widthOf(piece), h = heightOf(piece);
      for (let row = 0; row < piece.rows; row++)
        for (let column = 0; column < piece.columns; column++) {
          const px = column + piece.side / 2 - w / 2, py = h / 2 - row - piece.side / 2;
          const part: Thing = {
            ...thing, gone: false, one: undefined, piece: { ...piece, columns: 1, rows: 1, named: false },
            x: one.x + cos * px - sin * py, y: one.y + sin * px + cos * py, angle: one.angle,
          };
          things.push(part);
          give(part, one.vx - one.spin * (part.y - one.y) + 1 + random() * 5, one.vy + one.spin * (part.x - one.x) + random() * 6, (random() - 0.5) * 9);
        }
    };

    // Slow at first, then as fast as the way is long.
    const way = heap.width + 4.6 - rest.x;
    const place = (time: number) => {
      const part = Math.min(1, Math.max(0, (time - 0.22) / PUSH));
      return rest.x + way * (part < 0.25 ? 2 * part * part : part - 0.125) / 0.875;
    };
    let time = 0;

    const step = () => {
      time += DT;
      const before = broom[0];
      const x = place(time);
      const speed = (x - before) / DT;
      // The broom gets up from the heap, leans into its way, and the bristles stay behind.
      const ready = Math.min(1, time / 0.22);
      const angle = rest.angle + (-0.21 - rest.angle) * (1 - (1 - ready) ** 3);
      const bend = 0.02 + Math.min(0.34, speed * 0.018);
      broom = [x, angle, -bend];
      pusher.x = x + BROOM_WIDTH / 2 - 1.2;
      pusher.vx = 0;
      pusher.angle = 0.16;
      pusher.x += Math.tan(0.16) * -14;
      pusher.vx = speed;
      hit.clear();
      world.step(DT, 8);
      const front = x + BROOM_WIDTH / 2;
      for (const thing of hit) {
        if (thing.tone === 'copy' && thing.one) {
          // The copy flies back over the broom into the Recycle Bin.
          world.remove(thing.one);
          owner.delete(thing.one);
          thing.one = undefined;
          flights.push({ thing, from: [thing.x, thing.y, thing.angle], to: inBin(copies++), time: 0 });
        } else breakUp(thing);
      }
      for (const thing of things) {
        if (thing.gone) continue;
        if (thing.one) {
          [thing.x, thing.y, thing.angle] = [thing.one.x, thing.one.y, thing.one.angle];
          if (thing.x > heap.width + 9 || thing.y < -3) {
            world.remove(thing.one);
            thing.gone = true;
          }
        } else if (thing.piece.side < CRUMB) {
          if (thing.x < front - 0.2 && thing.x > x - BROOM_WIDTH / 2 - 1) {
            thing.vx = speed * (0.9 + random() * 0.35);
            thing.vy = 2 + random() * 9;
          }
          thing.vy -= 70 * DT;
          thing.x += thing.vx * DT;
          thing.y += thing.vy * DT;
          thing.angle -= thing.vx * DT * 0.8;
          if (thing.y < thing.piece.side / 2) {
            thing.y = thing.piece.side / 2;
            thing.vy *= -0.3;
            thing.vx *= 0.93;
          }
          if (thing.x > heap.width + 2) thing.gone = true;
        }
      }
      for (const flight of flights) {
        flight.time += DT;
        const part = Math.min(1, flight.time / 0.62);
        const { from, to, thing } = flight;
        thing.x = from[0] + (to[0] - from[0]) * part;
        thing.y = from[1] + (to[1] - from[1]) * part + 4 * (heap.height - Math.min(from[1], heap.height - 2) + 1.2) * part * (1 - part);
        thing.angle = from[2] + (to[2] - from[2] + 6.283) * part;
      }
      // The bin comes down on the clean floor.
      const fall = Math.min(1, Math.max(0, (time - 0.5) / 0.28));
      bin = fall * fall;
      if (speed > 4 && x < heap.width + 2 && random() < 0.55)
        puffs.push({ x: x - 0.6 + random() * 2.2, y: 0.1, vx: speed * (0.1 + random() * 0.5), vy: 1.5 + random() * 5, size: 0.08 + random() * 0.22, age: 0, life: 0.35 + random() * 0.4 });
      for (const puff of puffs) {
        puff.age += DT;
        puff.x += puff.vx * DT;
        puff.y += puff.vy * DT;
        puff.vx *= 0.96;
        puff.vy = puff.vy * 0.95 - 0.06;
      }
      puffs = puffs.filter(({ age, life }) => age < life);
    };

    const keep = () =>
      film.push({
        things: things.filter(({ gone }) => !gone).map((thing) => [thing, thing.x, thing.y, thing.angle]),
        broom, puffs: puffs.map(({ x, y, size }) => [x, y, size]), bin,
      });
    keep();

    return new Promise((done) => {
      let last = performance.now(), owed = 0;
      const tick = (now: number) => {
        // A slow frame is made up for, but a stopped tab does not jump.
        owed += Math.min(0.05, (now - last) / 1000);
        last = now;
        while (owed >= DT) {
          step();
          owed -= DT;
        }
        keep();
        draw();
        const isDone = time > 0.22 + PUSH + 0.1 && puffs.length === 0 && flights.every((flight) => flight.time > 0.62);
        if (!isDone && time < 3) return requestAnimationFrame(tick);
        finish();
        draw();
        done();
      };
      requestAnimationFrame(tick);
    });
  }

  /** Everything goes back the way it came, twice as fast. */
  function putBack(): Promise<void> {
    if (state !== 'clean') return Promise.resolve();
    const reset = () => {
      lay();
      state = 'full';
      film = [];
      draw();
    };
    if (calm.matches || film.length === 0) {
      reset();
      return Promise.resolve();
    }
    state = 'moving';
    return new Promise((done) => {
      const start = performance.now();
      const length = Math.min(900, film.length * 8);
      const tick = (now: number) => {
        const part = Math.min(1, (now - start) / length);
        const frame = film[Math.round((film.length - 1) * (1 - part) ** 1.6)];
        for (const thing of things) thing.gone = true;
        for (const [thing, x, y, angle] of frame.things) Object.assign(thing, { x, y, angle, gone: false });
        broom = frame.broom;
        bin = frame.bin;
        puffs = [];
        draw();
        if (part < 1) return requestAnimationFrame(tick);
        reset();
        done();
      };
      requestAnimationFrame(tick);
    });
  }

  new ResizeObserver(resize).observe(host);
  onTheme(draw);
  // The names on the crates need their font.
  void document.fonts.load('800 10px Nunito').then(() => width > 0 && draw());

  return { sweep, putBack, get isClean() { return state === 'clean'; } };
}
