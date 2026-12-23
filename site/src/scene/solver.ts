// A small solver for stiff boxes that fall, lean on each other, and get pushed. It follows Erin Catto's Box2D Lite
// (MIT license): sequential impulses with warm starting. y points up, and one unit is one block of 1 MB with its gap.

export interface Body {
  x: number;
  y: number;
  angle: number;
  vx: number;
  vy: number;
  spin: number;
  /** Half of its width and height. */
  hw: number;
  hh: number;
  /** One divided by the mass. 0 is for what nothing can move. */
  im: number;
  ii: number;
  friction: number;
}

export const GRAVITY = 70;
const SLOP = 0.006;
const PUSH_OUT = 0.2;

/** `mass` 0 makes something that nothing can move. */
export function body(x: number, y: number, width: number, height: number, angle = 0, density = 1): Body {
  const mass = width * height * density;
  const inertia = (mass * (width * width + height * height)) / 12;
  const heavy = density === 0;
  return {
    x, y, angle, vx: 0, vy: 0, spin: 0, hw: width / 2, hh: height / 2,
    im: heavy ? 0 : 1 / mass, ii: heavy ? 0 : 1 / inertia, friction: 0.55,
  };
}

interface Contact {
  /** Where they touch. */
  x: number;
  y: number;
  gap: number;
  /** Which corners and edges touch, to find the same contact in the next step. */
  key: number;
  /** Impulses so far, along the normal and across it. */
  pn: number;
  pt: number;
  massN: number;
  massT: number;
  bias: number;
}

interface Pair {
  a: Body;
  b: Body;
  nx: number;
  ny: number;
  friction: number;
  contacts: Contact[];
}

interface Corner {
  x: number;
  y: number;
  key: number;
}

/** Cuts the edge at a line. */
function clip(corners: Corner[], nx: number, ny: number, offset: number, side: number): Corner[] {
  const [p, q] = corners;
  const dp = nx * p.x + ny * p.y - offset;
  const dq = nx * q.x + ny * q.y - offset;
  const out: Corner[] = [];
  if (dp <= 0) out.push(p);
  if (dq <= 0) out.push(q);
  if (dp * dq < 0) {
    const part = dp / (dp - dq);
    out.push({ x: p.x + part * (q.x - p.x), y: p.y + part * (q.y - p.y), key: side });
  }
  return out;
}

/** Where two boxes touch. `null` when they do not. */
function collide(a: Body, b: Body): Pair | null {
  const ca = Math.cos(a.angle), sa = Math.sin(a.angle), cb = Math.cos(b.angle), sb = Math.sin(b.angle);
  const dx = b.x - a.x, dy = b.y - a.y;
  const dax = ca * dx + sa * dy, day = -sa * dx + ca * dy;
  const dbx = cb * dx + sb * dy, dby = -sb * dx + cb * dy;
  const c = Math.abs(ca * cb + sa * sb), s = Math.abs(sa * cb - ca * sb);
  const fax = Math.abs(dax) - a.hw - (c * b.hw + s * b.hh);
  const fay = Math.abs(day) - a.hh - (s * b.hw + c * b.hh);
  if (fax > 0 || fay > 0) return null;
  const fbx = Math.abs(dbx) - b.hw - (c * a.hw + s * a.hh);
  const fby = Math.abs(dby) - b.hh - (s * a.hw + c * a.hh);
  if (fbx > 0 || fby > 0) return null;

  // The side with the least overlap. A small bonus for the one before keeps it from jumping.
  let axis = 0, gap = fax;
  if (fay > 0.95 * gap + 0.01 * a.hh) { axis = 1; gap = fay; }
  if (fbx > 0.95 * gap + 0.01 * b.hw) { axis = 2; gap = fbx; }
  if (fby > 0.95 * gap + 0.01 * b.hh) { axis = 3; gap = fby; }

  // `r` has the side that counts, `i` is the box that touches it.
  const [r, i, cr, sr, ci, si, lx, ly] = axis < 2 ? [a, b, ca, sa, cb, sb, dax, day] : [b, a, cb, sb, ca, sa, -dbx, -dby];
  const wide = axis % 2 === 0;
  const sign = (wide ? lx : ly) > 0 ? 1 : -1;
  const nx = (wide ? cr : -sr) * sign, ny = (wide ? sr : cr) * sign;
  const front = nx * r.x + ny * r.y + (wide ? r.hw : r.hh);
  const tx = wide ? -sr : cr, ty = wide ? cr : sr;
  const reach = wide ? r.hh : r.hw;
  const middle = tx * r.x + ty * r.y;

  // The side of the other box that looks this way.
  const mx = -(ci * nx + si * ny), my = -(-si * nx + ci * ny);
  const [h, v] = [i.hw, i.hh];
  let ends: [number, number, number][];
  if (Math.abs(mx) > Math.abs(my)) ends = mx > 0 ? [[h, -v, 1], [h, v, 2]] : [[-h, v, 3], [-h, -v, 4]];
  else ends = my > 0 ? [[h, v, 2], [-h, v, 3]] : [[-h, -v, 4], [h, -v, 1]];
  let corners: Corner[] = ends.map(([px, py, key]) => ({ x: i.x + ci * px - si * py, y: i.y + si * px + ci * py, key }));
  corners = clip(corners, -tx, -ty, reach - middle, 5);
  if (corners.length < 2) return null;
  corners = clip(corners, tx, ty, reach + middle, 6);
  if (corners.length < 2) return null;

  const contacts: Contact[] = [];
  for (const { x, y, key } of corners) {
    const depth = nx * x + ny * y - front;
    if (depth <= 0) contacts.push({ x: x - depth * nx, y: y - depth * ny, gap: depth, key: axis * 16 + key, pn: 0, pt: 0, massN: 0, massT: 0, bias: 0 });
  }
  if (contacts.length === 0) return null;
  const turn = axis < 2 ? 1 : -1;
  return { a, b, nx: nx * turn, ny: ny * turn, friction: Math.sqrt(a.friction * b.friction), contacts };
}

export class World {
  bodies: Body[] = [];
  /** Pairs that ignore each other: `true` skips them. */
  apart: (a: Body, b: Body) => boolean = () => false;
  /** Hears of every pair that touches, before it is pushed apart. */
  touched: (a: Body, b: Body) => void = () => {};
  private pairs = new Map<number, Pair>();
  private ids = new WeakMap<Body, number>();
  private last = 0;

  add(...bodies: Body[]) {
    for (const one of bodies) {
      this.ids.set(one, ++this.last);
      this.bodies.push(one);
    }
  }

  remove(one: Body) {
    this.bodies.splice(this.bodies.indexOf(one), 1);
    for (const [key, pair] of this.pairs) if (pair.a === one || pair.b === one) this.pairs.delete(key);
  }

  step(dt: number, rounds = 10) {
    const { bodies } = this;
    const reach = bodies.map((one) => {
      const c = Math.abs(Math.cos(one.angle)), s = Math.abs(Math.sin(one.angle));
      return [c * one.hw + s * one.hh, s * one.hw + c * one.hh];
    });
    const next = new Map<number, Pair>();
    for (let i = 0; i < bodies.length; i++) {
      const a = bodies[i];
      for (let j = i + 1; j < bodies.length; j++) {
        const b = bodies[j];
        if (a.im === 0 && b.im === 0) continue;
        if (Math.abs(a.x - b.x) > reach[i][0] + reach[j][0] || Math.abs(a.y - b.y) > reach[i][1] + reach[j][1]) continue;
        if (this.apart(a, b)) continue;
        const pair = collide(a, b);
        if (!pair) continue;
        this.touched(a, b);
        const key = this.ids.get(a)! * 65536 + this.ids.get(b)!;
        const before = this.pairs.get(key);
        if (before)
          for (const contact of pair.contacts) {
            const same = before.contacts.find((old) => old.key === contact.key);
            if (same) { contact.pn = same.pn; contact.pt = same.pt; }
          }
        next.set(key, pair);
      }
    }
    this.pairs = next;

    for (const one of bodies) if (one.im > 0) one.vy -= GRAVITY * dt;

    const push = (pair: Pair, contact: Contact, px: number, py: number) => {
      const { a, b } = pair;
      a.vx -= a.im * px; a.vy -= a.im * py;
      a.spin -= a.ii * ((contact.x - a.x) * py - (contact.y - a.y) * px);
      b.vx += b.im * px; b.vy += b.im * py;
      b.spin += b.ii * ((contact.x - b.x) * py - (contact.y - b.y) * px);
    };

    for (const pair of next.values()) {
      const { a, b, nx, ny } = pair;
      for (const contact of pair.contacts) {
        const ax = contact.x - a.x, ay = contact.y - a.y, bx = contact.x - b.x, by = contact.y - b.y;
        const an = ax * ny - ay * nx, bn = bx * ny - by * nx;
        const at = ax * -nx - ay * ny, bt = bx * -nx - by * ny;
        contact.massN = 1 / (a.im + b.im + a.ii * an * an + b.ii * bn * bn);
        contact.massT = 1 / (a.im + b.im + a.ii * at * at + b.ii * bt * bt);
        contact.bias = (-PUSH_OUT / dt) * Math.min(0, contact.gap + SLOP);
        push(pair, contact, contact.pn * nx + contact.pt * ny, contact.pn * ny - contact.pt * nx);
      }
    }

    for (let round = 0; round < rounds; round++)
      for (const pair of next.values()) {
        const { a, b, nx, ny } = pair;
        for (const contact of pair.contacts) {
          const ax = contact.x - a.x, ay = contact.y - a.y, bx = contact.x - b.x, by = contact.y - b.y;
          let dvx = b.vx - b.spin * by - a.vx + a.spin * ay, dvy = b.vy + b.spin * bx - a.vy - a.spin * ax;
          const pn = Math.max(contact.pn + contact.massN * (contact.bias - (dvx * nx + dvy * ny)), 0);
          push(pair, contact, (pn - contact.pn) * nx, (pn - contact.pn) * ny);
          contact.pn = pn;
          dvx = b.vx - b.spin * by - a.vx + a.spin * ay; dvy = b.vy + b.spin * bx - a.vy - a.spin * ax;
          const most = pair.friction * contact.pn;
          const pt = Math.max(-most, Math.min(most, contact.pt - contact.massT * (dvx * ny - dvy * nx)));
          push(pair, contact, (pt - contact.pt) * ny, -(pt - contact.pt) * nx);
          contact.pt = pt;
        }
      }

    for (const one of bodies) {
      one.x += dt * one.vx;
      one.y += dt * one.vy;
      one.angle += dt * one.spin;
    }
  }
}
