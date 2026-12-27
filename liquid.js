// The one shape and its springs: a small port of src/liquid.rs and src/motion.rs of Suave.
// A plain polygon whose corners are softened, inward and outward alike, by no more than their sides allow.
'use strict';
(function () {
  const REACH = 1.28;
  const PULL = 0.32;
  const LEAST = 0.05;
  const STEPS = 48;
  const at = (x, y, r) => ({ x, y, r });

  // How far the two ends of a side lean apart. A side of a few pixels has no room for round corners;
  // it starts as a long gentle slope and stands up as it grows.
  const lean = d => {
    const k = Math.max(0, 1 - d / 84);
    return 30 * k * k;
  };

  // Path data of the softened polygon: a straight line to each corner, then a curve around it.
  function soften(p) {
    const n = p.length;
    const f = v => Math.round(v * 100) / 100;
    let out = '';
    for (let i = 0; i < n; i++) {
      const a = p[(i + n - 1) % n], c = p[i], b = p[(i + 1) % n];
      const la = Math.hypot(a.x - c.x, a.y - c.y), lb = Math.hypot(b.x - c.x, b.y - c.y);
      const r = Math.min(c.r * REACH, la / 2, lb / 2);
      const toward = (o, l, m) => l < 0.01 ? [f(c.x), f(c.y)] : [f(c.x + (o.x - c.x) / l * m), f(c.y + (o.y - c.y) / l * m)];
      out += (i ? 'L' : 'M') + toward(a, la, r) + 'C' + toward(a, la, r * PULL) + ' ' + toward(b, lb, r * PULL) + ' ' + toward(b, lb, r);
    }
    return out + 'Z';
  }

  // The dock and what swells out of it, as one. From right to left, as the outline runs there.
  function budding(left, right, d, from, to, up, b) {
    const top = b - d - up;
    const tall = lean(d + up), low = lean(up), q = lean(d);
    const side = (edge, mine, way) => {
      const inside = (edge - mine) * way;
      if (inside <= 0) return [at(mine + tall * way, b, 24), at(mine - tall * way, top, 32)];
      const p = [at(edge + q * way, b, 24), at(edge - q * way, b - d, 32)];
      const lift = Math.min(Math.max(STEPS - inside, 0), up);
      const wide = Math.max(inside - q - low, 0);
      if (lift < up || wide >= Math.min(up, STEPS) / 2) p.push(at(mine + Math.min(low, inside - q) * way, b - d - lift, 24));
      p.push(at(mine - low * way, top, 32));
      return p;
    };
    return side(right, to, 1).concat(side(left, from, -1).reverse());
  }

  // s: w, h, bar, side, pill [w, d], quick [w, d], dock [w, d], bud [from, to, up].
  function outline(s) {
    const l = s.side, t = s.bar, r = s.w - s.side, b = s.h - s.side, c = s.w / 2;
    const p = [at(l, t, 26)];
    let [w, d] = s.pill;
    w /= 2;
    if (d > LEAST) {
      const q = lean(d);
      p.push(at(c - w - q, t, 30), at(c - w + q, t + d, 32), at(c + w - q, t + d, 32), at(c + w + q, t, 30));
    }
    [w, d] = s.quick;
    if (d > LEAST) {
      const q = lean(d);
      p.push(at(r - w - q, t, 26), at(r - w + q, t + d, 34), at(r, t + d, 26));
    } else {
      p.push(at(r, t, 26));
    }
    p.push(at(r, b, 26));
    [w, d] = s.dock;
    w /= 2;
    const [from, to, up] = s.bud;
    if (d > LEAST && up > LEAST && to - from > LEAST) {
      p.push(...budding(c - w, c + w, d, from, to, up, b));
    } else if (d > LEAST) {
      const q = lean(d);
      p.push(at(c + w + q, b, 24), at(c + w - q, b - d, 32), at(c - w + q, b - d, 32), at(c - w - q, b, 24));
    }
    p.push(at(l, b, 26));
    return p;
  }

  // Critically damped: arrives without swinging past, can be turned around at any moment, and is the same
  // at 60 and at 144 Hz because the solution is exact.
  class Spring {
    constructor(x, speed, grain) {
      this.x = this.goal = x;
      this.v = 0;
      this.speed = speed;
      this.grain = grain || 0.2;
    }
    go(goal) { this.goal = goal; }
    set(x) { this.x = this.goal = x; this.v = 0; }
    moving() { return this.x !== this.goal || this.v !== 0; }
    step(dt) {
      if (!this.moving()) return;
      const w = this.speed, d = this.x - this.goal, a = this.v + w * d, e = Math.exp(-w * dt);
      this.x = this.goal + (d + a * dt) * e;
      this.v = (this.v - w * a * dt) * e;
      if (Math.abs(this.x - this.goal) < this.grain && Math.abs(this.v) < this.grain * w) this.set(this.goal);
    }
  }

  const smooth = t => {
    t = Math.min(1, Math.max(0, t));
    return t * t * (3 - 2 * t);
  };
  const lerp = (a, b, t) => a + (b - a) * t;

  window.Liquid = { at, soften, outline, Spring, smooth, lerp };
})();
