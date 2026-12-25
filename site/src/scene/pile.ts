// Turns the measured sizes into things that lie in a heap. The areas are exact: a full block is 1 MB, and what is
// left of a size becomes a smaller piece. The heap is calculated when the site is built, for a wide and a narrow page.
import { body, World, type Body } from './solver';

export interface Leftovers {
  measured: string;
  how: string;
  page: number;
  copy: number;
  packages: Record<string, number>;
}

/** The three parts of the folder that end in three different ways. */
export type Part = 'packages' | 'copy' | 'page';

/** One thing in the heap: a crate of blocks, one block, or a crumb of one. */
export interface Piece {
  part: Part;
  /** The package it belongs to. */
  of: string;
  columns: number;
  rows: number;
  /** The width of each block. 1 MB is `BLOCK` wide. */
  side: number;
  /** Has the name on it. */
  named: boolean;
  /** Picks its shade. */
  shade: number;
}

/** Where it lies: the middle, and how it leans. y is up from the floor. */
export type Pose = [x: number, y: number, angle: number];

export interface Heap {
  pieces: Piece[];
  poses: Pose[];
  /** How far it reaches. It starts at 0. */
  width: number;
  height: number;
}

export const MB = 1024 ** 2;
/** A block without the gap to the next one, as in the social preview. */
export const BLOCK = 46 / 54;
export const widthOf = ({ columns, side }: Piece) => columns - 1 + side;
export const heightOf = ({ rows, side }: Piece) => rows - 1 + side;

/** The same numbers every time. */
export function randomFrom(seed: number) {
  let state = seed;
  return () => (state = (state * 16807) % 2147483647) / 2147483647;
}

/** Big crates are cut up, so that the heap has pieces of many sizes. */
const CRATES: [columns: number, rows: number][] = [[4, 2], [3, 2], [2, 2], [3, 1], [2, 1]];

function piecesOf(part: Part, of: string, bytes: number, random: () => number): Piece[] {
  const pieces: Piece[] = [];
  const add = (columns: number, rows: number, side = BLOCK) =>
    pieces.push({ part, of, columns, rows, side, named: pieces.length === 0 && columns > 1, shade: random() });
  let blocks = Math.floor(bytes / MB);
  const rest = bytes / MB - blocks;
  // The name needs room: the first crate is a wide one.
  if (part === 'packages')
    for (const [columns, rows] of CRATES)
      if (blocks >= columns * rows * (pieces.length === 0 ? 1 : 2)) {
        add(columns, rows);
        blocks -= columns * rows;
      }
  for (; blocks > 0; blocks--) add(1, 1);
  if (rest > 0) add(1, 1, BLOCK * Math.sqrt(rest));
  return pieces;
}

export function pieces({ packages, copy }: Leftovers): Piece[] {
  const random = randomFrom(8);
  return [
    ...Object.entries(packages).flatMap(([name, bytes]) => piecesOf('packages', name, bytes, random)),
    ...piecesOf('copy', '', copy, random),
  ];
}

/** Smaller than this, a piece is a crumb: it lies on the floor and holds nothing up. */
export const CRUMB = 0.3;

/**
 * Pours everything out against the right edge of the page and waits until it lies still, so it rises to that side, as
 * in the social preview. `base` is how wide it may get, and a bigger `slope` lets more fall on the right.
 */
export function pour(all: Piece[], base: number, slope: number, seed: number): Heap {
  const random = randomFrom(seed);
  const world = new World();
  const floor = body(0, -5, 400, 10, 0, 0);
  floor.friction = 1;
  world.add(floor, body(base + 1, 30, 2, 100, 0, 0));
  const area = (piece: Piece) => piece.columns * piece.rows * piece.side ** 2;
  // The big crates come early and lie low, and the small pieces find the holes and the top.
  const order = all
    .map((piece, index) => ({ piece, index, turn: area(piece) > 2 ? random() * 0.6 : 0.1 + random() * 0.9 }))
    .sort((a, b) => a.turn - b.turn);
  const poses: Pose[] = [];
  const falling: { index: number; one: Body }[] = [];
  const dt = 1 / 120;
  const reach = (one: Body) => Math.max(one.hw, one.hh);
  const topAt = (x: number, half: number) =>
    falling.reduce((top, { one }) => (Math.abs(one.x - x) < half + reach(one) ? Math.max(top, one.y + reach(one)) : top), 0);
  for (const { piece, index } of order) {
    if (piece.side < CRUMB) continue;
    const half = widthOf(piece) / 2;
    const x = half + 0.1 + (base - 2 * half - 0.2) * random() ** (1 / slope);
    const y = topAt(x, half) + heightOf(piece) + 0.4;
    const one = body(x, y, widthOf(piece) + 0.03, heightOf(piece) + 0.03, (random() - 0.5) * 1.2);
    one.friction = 1;
    world.add(one);
    falling.push({ index, one });
    for (let i = 0; i < 34; i++) world.step(dt);
  }
  for (let i = 0; i < 900; i++) {
    world.step(dt);
    // It calms down in the end, so that nothing trembles.
    if (i > 500) for (const one of world.bodies) { one.vx *= 0.96; one.vy *= 0.96; one.spin *= 0.94; }
  }
  for (const { index, one } of falling) poses[index] = [one.x, one.y, one.angle];
  const left = Math.min(...falling.map(({ one }) => one.x - one.hw));
  all.forEach((piece, index) => {
    if (piece.side >= CRUMB) return;
    // Most crumbs lie in front, where the heap ends.
    poses[index] = [left - 1.5 + random() ** 1.6 * (base - left + 1), piece.side / 2, (random() - 0.5) * 0.3];
  });
  const round = (value: number) => Math.round(value * 1000) / 1000;
  return {
    pieces: all,
    poses: poses.map(([x, y, angle]) => [round(x - left), round(y), round(angle)]),
    width: round(base - left),
    height: round(Math.max(...falling.map(({ one }) => one.y + reach(one)))),
  };
}

export const heaps = (sizes: Leftovers) => {
  const all = pieces(sizes);
  return { wide: pour(all, 17, 2.2, 404), narrow: pour(all, 12, 1.8, 262) };
};
