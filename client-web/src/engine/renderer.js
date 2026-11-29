/**
 * renderer.js
 * Canvas 2D rendering helpers. All game drawing goes through this module.
 * Coordinates are in logical 1280×720 space; scaled to fit the viewport.
 */

const CFG = window.DELTARUNE_CONFIG;

export class Renderer {
  constructor(canvas) {
    this.canvas = canvas;
    this.ctx    = canvas.getContext('2d');
    this.W      = CFG.CANVAS_W;
    this.H      = CFG.CANVAS_H;
    this._resize();
    window.addEventListener('resize', () => this._resize());
  }

  _resize() {
    const W = CFG.CANVAS_W, H = CFG.CANVAS_H;
    const scaleX = window.innerWidth  / W;
    const scaleY = window.innerHeight / H;
    const scale  = Math.min(scaleX, scaleY);
    this.canvas.width  = Math.round(W * scale);
    this.canvas.height = Math.round(H * scale);
    this.scale = scale;
    this.ctx.setTransform(scale, 0, 0, scale, 0, 0);
  }

  clear(color = '#0d0d14') {
    this.ctx.fillStyle = color;
    this.ctx.fillRect(0, 0, this.W, this.H);
  }

  // ── Primitives ──────────────────────────────────────────────────────────────
  fillRect(x, y, w, h, color) {
    this.ctx.fillStyle = color;
    this.ctx.fillRect(x, y, w, h);
  }

  strokeRect(x, y, w, h, color, lw = 2) {
    this.ctx.strokeStyle = color;
    this.ctx.lineWidth   = lw;
    this.ctx.strokeRect(x + lw/2, y + lw/2, w - lw, h - lw);
  }

  fillCircle(x, y, r, color) {
    this.ctx.beginPath();
    this.ctx.arc(x, y, r, 0, Math.PI * 2);
    this.ctx.fillStyle = color;
    this.ctx.fill();
  }

  strokeCircle(x, y, r, color, lw = 2) {
    this.ctx.beginPath();
    this.ctx.arc(x, y, r, 0, Math.PI * 2);
    this.ctx.strokeStyle = color;
    this.ctx.lineWidth   = lw;
    this.ctx.stroke();
  }

  fillTriangle(x0, y0, x1, y1, x2, y2, color) {
    this.ctx.beginPath();
    this.ctx.moveTo(x0, y0);
    this.ctx.lineTo(x1, y1);
    this.ctx.lineTo(x2, y2);
    this.ctx.closePath();
    this.ctx.fillStyle = color;
    this.ctx.fill();
  }

  // ── Text ────────────────────────────────────────────────────────────────────
  text(str, x, y, {
    size    = 20,
    color   = '#e8e8f0',
    font    = 'Segoe UI',
    align   = 'left',
    baseline = 'top',
    bold    = false,
    shadow  = false,
  } = {}) {
    this.ctx.font         = `${bold ? '700 ' : ''}${size}px "${font}", sans-serif`;
    this.ctx.textAlign    = align;
    this.ctx.textBaseline = baseline;
    if (shadow) {
      this.ctx.shadowColor   = 'rgba(0,0,0,0.7)';
      this.ctx.shadowBlur    = 4;
      this.ctx.shadowOffsetX = 1;
      this.ctx.shadowOffsetY = 1;
    }
    this.ctx.fillStyle = color;
    this.ctx.fillText(str, x, y);
    if (shadow) {
      this.ctx.shadowColor   = 'transparent';
      this.ctx.shadowBlur    = 0;
      this.ctx.shadowOffsetX = 0;
      this.ctx.shadowOffsetY = 0;
    }
  }

  measureText(str, size = 20, bold = false) {
    this.ctx.font = `${bold ? '700 ' : ''}${size}px "Segoe UI", sans-serif`;
    return this.ctx.measureText(str).width;
  }

  // ── Rounded rect ───────────────────────────────────────────────────────────
  roundRect(x, y, w, h, r, fill, stroke = null, lw = 2) {
    this.ctx.beginPath();
    this.ctx.roundRect(x, y, w, h, r);
    if (fill)   { this.ctx.fillStyle = fill; this.ctx.fill(); }
    if (stroke) { this.ctx.strokeStyle = stroke; this.ctx.lineWidth = lw; this.ctx.stroke(); }
  }

  // ── HP bar ─────────────────────────────────────────────────────────────────
  hpBar(x, y, w, h, ratio, label = '') {
    ratio = Math.max(0, Math.min(1, ratio));
    this.fillRect(x, y, w, h, '#2a0000');
    const hpColor = ratio > 0.5 ? '#38c860' : ratio > 0.25 ? '#d4c038' : '#e03838';
    this.fillRect(x, y, w * ratio, h, hpColor);
    this.strokeRect(x, y, w, h, '#fff', 1.5);
    if (label) this.text(label, x + 4, y - 3, { size: 13, color: '#aaa' });
  }

  // ── Overlay fade ───────────────────────────────────────────────────────────
  fadeOverlay(alpha, color = '#000') {
    this.ctx.globalAlpha = alpha;
    this.fillRect(0, 0, this.W, this.H, color);
    this.ctx.globalAlpha = 1;
  }

  // ── Draw image (from HTMLImageElement) ─────────────────────────────────────
  drawImage(img, x, y, w, h) {
    if (!img) return;
    this.ctx.drawImage(img, x, y, w, h);
  }

  // ── Clip region ────────────────────────────────────────────────────────────
  clipRect(x, y, w, h) {
    this.ctx.save();
    this.ctx.beginPath();
    this.ctx.rect(x, y, w, h);
    this.ctx.clip();
  }
  unclip() { this.ctx.restore(); }

  // ── Global alpha ───────────────────────────────────────────────────────────
  setAlpha(a) { this.ctx.globalAlpha = a; }
  resetAlpha() { this.ctx.globalAlpha = 1; }

  // ── Word-wrap helper ───────────────────────────────────────────────────────
  wrapText(text, x, y, maxW, lineH, opts = {}) {
    const words = text.split(' ');
    let line = '';
    let cy   = y;
    for (const word of words) {
      const test = line ? line + ' ' + word : word;
      if (this.measureText(test, opts.size || 20) > maxW && line) {
        this.text(line, x, cy, opts);
        line = word;
        cy  += lineH;
      } else {
        line = test;
      }
    }
    if (line) this.text(line, x, cy, opts);
    return cy + lineH;
  }
}
