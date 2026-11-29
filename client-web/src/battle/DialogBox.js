/**
 * DialogBox.js
 * Typewriter NarrativeBox + SpeechBubble, matching Rust client behavior.
 */

export class NarrativeBox {
  /**
   * @param {string} text  Full dialog text (supports * prefix like Deltarune)
   * @param {number} speed Characters per second
   */
  constructor(text, speed = 28) {
    this.fullText      = text;
    this.speed         = speed;
    this.visibleChars  = 0;
    this.finished      = false;
    this._bipTimer     = 0;
    this._bipInterval  = 1 / speed;
  }

  update(dt) {
    if (this.finished) return;
    const prev = Math.floor(this.visibleChars);
    this.visibleChars = Math.min(
      this.visibleChars + this.speed * dt,
      this.fullText.length
    );
    if (Math.floor(this.visibleChars) > prev) this._bipTimer = 0;
    if (this.visibleChars >= this.fullText.length) this.finished = true;
  }

  /** Returns true once per bip-interval while text is revealing */
  shouldBip(dt) {
    if (this.finished) return false;
    this._bipTimer += dt;
    if (this._bipTimer >= this._bipInterval) {
      this._bipTimer = 0;
      return true;
    }
    return false;
  }

  finish() {
    this.visibleChars = this.fullText.length;
    this.finished     = true;
  }

  get visibleText() {
    return this.fullText.slice(0, Math.floor(this.visibleChars));
  }

  /**
   * Draw the narrative box at the bottom of the logical canvas.
   * @param {Renderer} R
   */
  draw(R) {
    const W = R.W, H = R.H;
    const bx = W * 0.08, bw = W * 0.84;
    const bh = H * 0.18, by = H - bh - 6;

    R.roundRect(bx, by, bw, bh, 6, 'rgba(10,10,18,0.96)', '#fff', 2);

    // Word-wrap text
    const textX   = bx + 16;
    const maxW    = bw - 32;
    const fontSize = 20;
    const lineH    = fontSize + 6;
    R.wrapText(this.visibleText, textX, by + 18, maxW, lineH, {
      size: fontSize, color: '#e8e8f0',
    });

    // Blinking ▼ when done
    if (this.finished && Math.sin(performance.now() * 0.004) > 0) {
      R.text('▼', bx + bw - 22, by + bh - 20, { size: 16, color: '#fff' });
    }
  }
}

// ── Speech bubble (enemy dialog) ─────────────────────────────────────────────

export class SpeechBubble {
  constructor(text, anchorX, anchorY, duration = 3.0) {
    this.text     = text;
    this.anchorX  = anchorX;
    this.anchorY  = anchorY;
    this.duration = duration;
    this.timer    = 0;
    this.visible  = true;
  }

  update(dt) {
    if (!this.visible) return;
    this.timer += dt;
    if (this.timer >= this.duration) this.visible = false;
  }

  draw(R) {
    if (!this.visible) return;
    const fade = this.timer / this.duration > 0.75
      ? 1 - (this.timer / this.duration - 0.75) / 0.25
      : 1;

    const fontSize = 18;
    const pad      = 10;
    const tw       = R.measureText(this.text, fontSize);
    const bw       = tw + pad * 2;
    const bh       = fontSize + pad * 2;
    const bx       = this.anchorX - bw / 2;
    const by       = this.anchorY - bh - 18;

    R.setAlpha(fade);
    R.roundRect(bx, by, bw, bh, 5, 'rgba(242,242,230,0.96)', 'rgba(20,20,20,0.9)', 1.5);
    // Tail triangle
    R.fillTriangle(
      this.anchorX - 7, by + bh,
      this.anchorX + 7, by + bh,
      this.anchorX,     this.anchorY - 2,
      'rgba(242,242,230,0.96)'
    );
    R.text(this.text, bx + pad, by + pad, { size: fontSize, color: '#111' });
    R.resetAlpha();
  }
}
