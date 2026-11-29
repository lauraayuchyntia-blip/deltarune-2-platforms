/**
 * BulletPattern.js
 * Full bullet-hell engine matching the Rust client's BulletKind variants.
 * Bullet kinds: Straight, Aimed, Bouncing, Homing, SinWave, Explosion, PullField
 */

export class Bullet {
  constructor({ x, y, vx, vy, r = 7, damage = 5, color = '#e03838', kind = 'straight', opts = {} }) {
    this.x = x; this.y = y;
    this.vx = vx; this.vy = vy;
    this.r  = r;
    this.damage  = damage;
    this.color   = color;
    this.kind    = kind;
    this.opts    = opts;
    this.alive   = true;
    this.age     = 0;
    this.lifetime = opts.lifetime ?? -1;

    // SinWave internal phase
    this._phase = opts.phase ?? 0;
  }

  update(dt, boxRect, soulX, soulY) {
    if (!this.alive) return;
    this.age += dt;
    if (this.lifetime > 0 && this.age > this.lifetime) { this.alive = false; return; }

    switch (this.kind) {
      case 'straight':
      case 'aimed':
        this.x += this.vx * dt;
        this.y += this.vy * dt;
        break;

      case 'bouncing': {
        this.x += this.vx * dt;
        this.y += this.vy * dt;
        const { x: bx, y: by, w: bw, h: bh } = boxRect;
        let hit = false;
        if (this.x - this.r < bx)      { this.vx =  Math.abs(this.vx); this.x = bx + this.r;      hit = true; }
        if (this.x + this.r > bx + bw) { this.vx = -Math.abs(this.vx); this.x = bx + bw - this.r; hit = true; }
        if (this.y - this.r < by)      { this.vy =  Math.abs(this.vy); this.y = by + this.r;       hit = true; }
        if (this.y + this.r > by + bh) { this.vy = -Math.abs(this.vy); this.y = by + bh - this.r;  hit = true; }
        if (hit) {
          if (this.opts.bouncesLeft === 0) { this.alive = false; return; }
          if (this.opts.bouncesLeft > 0) this.opts.bouncesLeft--;
        }
        break;
      }

      case 'homing': {
        const dx = soulX - this.x, dy = soulY - this.y;
        const len = Math.hypot(dx, dy);
        if (len > 1) {
          const strength = this.opts.strength ?? 100;
          this.vx += (dx / len) * strength * dt;
          this.vy += (dy / len) * strength * dt;
          const spd = Math.hypot(this.vx, this.vy);
          const maxSpd = 240;
          if (spd > maxSpd) { this.vx = this.vx / spd * maxSpd; this.vy = this.vy / spd * maxSpd; }
        }
        this.x += this.vx * dt;
        this.y += this.vy * dt;
        break;
      }

      case 'sinwave': {
        const amp   = this.opts.amplitude ?? 30;
        const freq  = this.opts.frequency ?? 3;
        this._phase += freq * dt;
        const spd   = Math.hypot(this.vx, this.vy);
        const nx    = this.vx / (spd || 1);
        const ny    = this.vy / (spd || 1);
        const px    = -ny;
        const py    =  nx;
        this.x += (nx * spd + px * Math.sin(this._phase) * amp) * dt;
        this.y += (ny * spd + py * Math.sin(this._phase) * amp) * dt;
        break;
      }

      case 'explosion':
        // Stationary — just ages out
        break;

      case 'pullfield':
        // Stationary — just ages out
        break;
    }

    // Kill if far outside box (non-bouncing)
    if (!['bouncing','explosion','pullfield'].includes(this.kind)) {
      const margin = this.r + 30;
      const { x: bx, y: by, w: bw, h: bh } = boxRect;
      if (this.x < bx - margin || this.x > bx + bw + margin ||
          this.y < by - margin || this.y > by + bh + margin) {
        this.alive = false;
      }
    }
  }

  draw(renderer) {
    if (!this.alive) return;
    const ctx = renderer.ctx;

    switch (this.kind) {
      case 'explosion': {
        const pct = this.lifetime > 0 ? Math.max(0, 1 - this.age / this.lifetime) : 1;
        renderer.setAlpha(pct * 0.4);
        renderer.fillCircle(this.x, this.y, this.r, this.color);
        renderer.setAlpha(pct);
        renderer.strokeCircle(this.x, this.y, this.r, this.color, 2);
        renderer.resetAlpha();
        break;
      }
      case 'pullfield': {
        const pct = this.lifetime > 0 ? Math.max(0, 1 - this.age / this.lifetime) : 1;
        renderer.setAlpha(pct * 0.12);
        renderer.fillRect(this.x - this.r, this.y - this.r, this.r * 2, this.r * 2, '#fff');
        renderer.resetAlpha();
        break;
      }
      default:
        renderer.strokeCircle(this.x, this.y, this.r + 1.5, 'rgba(255,255,255,0.3)', 1.5);
        renderer.fillCircle(this.x, this.y, this.r, this.color);
        break;
    }
  }

  // Returns pull force vector if pullfield
  pullOn(x, y) {
    if (this.kind !== 'pullfield') return { x: 0, y: 0 };
    const dx = x - this.x, dy = y - this.y;
    if (Math.hypot(dx, dy) > this.r) return { x: 0, y: 0 };
    const force = this.opts.force ?? 150;
    const dir   = this.opts.direction ?? { x: 1, y: 0 };
    return { x: dir.x * force, y: dir.y * force };
  }
}

// ── Spawn helpers ─────────────────────────────────────────────────────────────

function angleVel(angle, speed) {
  return { vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed };
}
function rand(min, max) { return min + Math.random() * (max - min); }

export function spawnRadialBurst(cx, cy, count, speed, r, damage, color, offset = 0) {
  return Array.from({ length: count }, (_, i) => {
    const angle = offset + (i / count) * Math.PI * 2;
    const { vx, vy } = angleVel(angle, speed);
    return new Bullet({ x: cx, y: cy, vx, vy, r, damage, color, kind: 'straight' });
  });
}

export function spawnAimedSpread(ox, oy, tx, ty, count, spreadRad, speed, r, damage, color) {
  const base = Math.atan2(ty - oy, tx - ox);
  return Array.from({ length: count }, (_, i) => {
    const t = count > 1 ? i / (count - 1) : 0.5;
    const angle = base + (t - 0.5) * spreadRad;
    const { vx, vy } = angleVel(angle, speed);
    return new Bullet({ x: ox, y: oy, vx, vy, r, damage, color, kind: 'aimed' });
  });
}

export function spawnFallingRain(boxRect, count, speed, r, damage, color) {
  return Array.from({ length: count }, () => {
    const x = rand(boxRect.x, boxRect.x + boxRect.w);
    return new Bullet({ x, y: boxRect.y - r - 4, vx: 0, vy: speed, r, damage, color, kind: 'straight' });
  });
}

export function spawnRisingWave(boxRect, count, speed, r, damage, color) {
  return Array.from({ length: count }, () => {
    const x = rand(boxRect.x, boxRect.x + boxRect.w);
    return new Bullet({ x, y: boxRect.y + boxRect.h + r + 4, vx: 0, vy: -speed, r, damage, color, kind: 'straight' });
  });
}

export function spawnHorizontalWave(boxRect, count, speed, r, damage, color, fromRight = false) {
  const step = boxRect.h / (count + 1);
  return Array.from({ length: count }, (_, i) => {
    const y  = boxRect.y + step * (i + 1);
    const x  = fromRight ? boxRect.x + boxRect.w + r : boxRect.x - r;
    const vx = fromRight ? -speed : speed;
    return new Bullet({ x, y, vx, vy: 0, r, damage, color, kind: 'straight' });
  });
}

export function spawnBouncing(x, y, angle, speed, bounces, r, damage, color) {
  const { vx, vy } = angleVel(angle, speed);
  return new Bullet({ x, y, vx, vy, r, damage, color, kind: 'bouncing', opts: { bouncesLeft: bounces } });
}

export function spawnSinWave(ox, oy, angle, speed, amplitude, frequency, r, damage, color) {
  const { vx, vy } = angleVel(angle, speed);
  return new Bullet({ x: ox, y: oy, vx, vy, r, damage, color, kind: 'sinwave', opts: { amplitude, frequency } });
}

export function spawnPullField(cx, cy, fieldR, force, direction, lifetime = 2.5) {
  return new Bullet({
    x: cx, y: cy, vx: 0, vy: 0, r: fieldR, damage: 0,
    color: 'rgba(255,255,255,0.1)', kind: 'pullfield',
    opts: { force, direction, lifetime },
  });
}

// ── Collision ─────────────────────────────────────────────────────────────────

export function checkSoulHit(bullets, sx, sy, sr) {
  for (const b of bullets) {
    if (!b.alive) continue;
    if (b.kind === 'pullfield') continue;
    if (Math.hypot(b.x - sx, b.y - sy) < b.r + sr) return b.damage;
  }
  return 0;
}

export function totalPull(bullets, sx, sy) {
  let px = 0, py = 0;
  for (const b of bullets) {
    if (!b.alive) continue;
    const p = b.pullOn(sx, sy);
    px += p.x; py += p.y;
  }
  return { x: px, y: py };
}
