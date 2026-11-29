/**
 * Menu.js
 * CommandMenu (FIGHT/ACT/MAGIC/ITEM/SPARE/DEFEND) + FightTimingBar + ACT submenu
 * Matches Deltarune Chapter 1&2 battle UI layout.
 */

const COMMANDS = ['FIGHT', 'ACT', 'MAGIC', 'ITEM', 'SPARE', 'DEFEND'];
const CMD_COLORS = {
  FIGHT:  '#e03838',
  ACT:    '#38c8e0',
  MAGIC:  '#a060e8',
  ITEM:   '#e0b838',
  SPARE:  '#38e860',
  DEFEND: '#8888aa',
};

export class CommandMenu {
  constructor() {
    this.cursor   = 0;    // 0–5
    this.visible  = false;
    this.selected = null; // string | null
  }

  show() { this.visible = true; this.selected = null; }
  hide() { this.visible = false; }

  /**
   * @param {Input} input
   * @returns {string|null} selected command or null
   */
  update(input) {
    if (!this.visible) return null;
    if (input.moveXPressed) {
      const dir = input.moveXDir;
      this.cursor = (this.cursor + dir + COMMANDS.length) % COMMANDS.length;
    }
    if (input.moveYPressed) {
      const dir = input.moveYDir;
      // 2-column layout: col0 = 0,2,4; col1 = 1,3,5
      const col = this.cursor % 2;
      const row = Math.floor(this.cursor / 2);
      const newRow = (row + dir + 3) % 3;
      this.cursor = newRow * 2 + col;
    }
    if (input.confirmPressed) {
      this.selected = COMMANDS[this.cursor];
      return this.selected;
    }
    return null;
  }

  /**
   * Draw command grid at bottom of canvas.
   * @param {Renderer} R
   */
  draw(R) {
    if (!this.visible) return;
    const W = R.W, H = R.H;
    const startX = W * 0.08;
    const startY = H * 0.76;
    const colW   = W * 0.42;
    const rowH   = 42;
    const pad    = 8;

    for (let i = 0; i < COMMANDS.length; i++) {
      const col  = i % 2;
      const row  = Math.floor(i / 2);
      const x    = startX + col * colW;
      const y    = startY + row * rowH;
      const w    = colW - pad;
      const h    = rowH - 6;
      const cmd  = COMMANDS[i];
      const isSel = i === this.cursor;

      const bg   = isSel ? CMD_COLORS[cmd] : 'rgba(10,10,18,0.9)';
      const border = isSel ? '#fff' : CMD_COLORS[cmd];
      R.roundRect(x, y, w, h, 4, bg, border, isSel ? 2.5 : 1.5);
      R.text(cmd, x + w/2, y + h/2 - 9, {
        size: 18, bold: true,
        color: isSel ? '#fff' : CMD_COLORS[cmd],
        align: 'center',
      });
    }
  }
}

// ── ACT submenu ──────────────────────────────────────────────────────────────

export class ActMenu {
  /**
   * @param {string[]} actions e.g. ['Check','Hum','Stare']
   */
  constructor(actions) {
    this.actions  = actions;
    this.cursor   = 0;
    this.visible  = false;
    this.selected = null;
  }

  show() { this.visible = true; this.cursor = 0; this.selected = null; }
  hide() { this.visible = false; }

  update(input) {
    if (!this.visible) return null;
    if (input.moveYPressed) {
      this.cursor = (this.cursor + input.moveYDir + this.actions.length) % this.actions.length;
    }
    if (input.confirmPressed) {
      this.selected = this.actions[this.cursor];
      return this.selected;
    }
    if (input.cancelPressed) return 'BACK';
    return null;
  }

  draw(R) {
    if (!this.visible) return;
    const W = R.W, H = R.H;
    const bx = W * 0.08, bw = W * 0.84;
    const itemH = 36;
    const totalH = this.actions.length * itemH + 16;
    const by = H * 0.72 - totalH;

    R.roundRect(bx, by, bw, totalH, 6, 'rgba(10,10,18,0.96)', '#38c8e0', 2);
    R.text('ACT', bx + 12, by + 4, { size: 14, bold: true, color: '#38c8e0' });

    for (let i = 0; i < this.actions.length; i++) {
      const iy  = by + 20 + i * itemH;
      const isSel = i === this.cursor;
      if (isSel) R.fillRect(bx + 4, iy, bw - 8, itemH - 4, 'rgba(56,200,224,0.18)');
      if (isSel) R.text('♥', bx + 14, iy + 8, { size: 16, color: '#e03838' });
      R.text(this.actions[i], bx + 34, iy + 8, {
        size: 18, color: isSel ? '#fff' : '#aaccd8',
      });
    }
  }
}

// ── Fight timing bar ─────────────────────────────────────────────────────────

export class FightTimingBar {
  constructor() {
    this.active   = false;
    this.progress = 0;      // 0–1, bar position
    this.speed    = 1.5;    // full traversal per second
    this.dir      = 1;      // 1 or -1
    this.pressed  = false;
    this.score    = null;   // null = not done yet; 0–1 = timing score
    this.flash    = 0;
  }

  start(speed = 1.5) {
    this.active   = true;
    this.progress = 0;
    this.speed    = speed;
    this.dir      = 1;
    this.pressed  = false;
    this.score    = null;
    this.flash    = 0;
  }

  update(dt, input) {
    if (!this.active) return;
    this.progress += this.speed * this.dir * dt;
    if (this.progress >= 1) { this.progress = 1; this.dir = -1; }
    if (this.progress <= 0) { this.progress = 0; this.dir =  1; }
    if (this.flash > 0) this.flash -= dt;

    if (input.confirmPressed && !this.pressed) {
      this.pressed = true;
      // Perfect zone = 0.4–0.6 around center
      const dist = Math.abs(this.progress - 0.5);
      this.score  = Math.max(0, 1 - dist * 2.5);
      this.flash  = 0.3;
      this.active = false;
    }
  }

  /**
   * Draw the timing bar above the battle box.
   * @param {Renderer} R
   * @param {number} x  bar left
   * @param {number} y  bar top
   * @param {number} w  bar width
   */
  draw(R, x, y, w) {
    if (!this.active && this.score === null) return;
    const h = 18;
    // Background
    R.fillRect(x, y, w, h, '#1a1a2a');
    R.strokeRect(x, y, w, h, '#fff', 1.5);
    // Perfect zone
    R.fillRect(x + w * 0.4, y, w * 0.2, h, 'rgba(255,220,0,0.3)');
    // Indicator
    const ix = x + this.progress * (w - 4);
    const iColor = this.flash > 0
      ? (this.score > 0.5 ? '#ffe000' : '#ff4444')
      : '#fff';
    R.fillRect(ix, y, 4, h, iColor);
  }

  get rating() {
    if (this.score === null) return '';
    if (this.score > 0.85) return 'PERFECT';
    if (this.score > 0.6)  return 'GOOD';
    if (this.score > 0.3)  return 'OK';
    return 'MISS';
  }
  get multiplier() {
    if (this.score === null) return 1;
    return 0.5 + this.score * 1.5; // 0.5x–2.0x
  }
}
