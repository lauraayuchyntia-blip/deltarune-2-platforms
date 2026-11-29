/**
 * input.js
 * Unified keyboard + touch input manager.
 * - On desktop: Arrow keys, Z (confirm), X (cancel), C (menu), Shift (defend)
 * - On touch: virtual stick + action buttons via HTML overlay
 */

export class Input {
  constructor() {
    this.keys    = {};  // currently held
    this._prev   = {};  // held last frame (for edge detection)
    this._justUp = {};  // released this frame

    // Analog stick from touch overlay
    this._stickX = 0;
    this._stickY = 0;

    // Touch button states
    this._touchBtns = { z: false, x: false, c: false, shift: false };
    this._touchBtnsPrev = { z: false, x: false, c: false, shift: false };

    // Is touch device?
    this.isTouchDevice = false;

    this._bindKeyboard();
    this._bindTouchOverlay();
    window.addEventListener('ontouchstart' in window ? 'touchstart' : 'pointerdown',
      () => { this.isTouchDevice = 'ontouchstart' in window; }, { once: true });
  }

  _bindKeyboard() {
    window.addEventListener('keydown', e => {
      const k = e.key.toLowerCase();
      if (!this.keys[k]) this.keys[k] = true;
      // Prevent default for game keys to stop page scroll
      if (['arrowup','arrowdown','arrowleft','arrowright',' '].includes(k)) e.preventDefault();
    });
    window.addEventListener('keyup', e => {
      const k = e.key.toLowerCase();
      this.keys[k] = false;
      this._justUp[k] = true;
    });
  }

  _bindTouchOverlay() {
    const stickZone = document.getElementById('stick-zone');
    const knob      = document.getElementById('stick-knob');
    if (!stickZone || !knob) return;

    let stickActive = null;
    let stickOrigin = { x: 0, y: 0 };

    const getStickRect = () => stickZone.getBoundingClientRect();

    const updateKnob = (dx, dy) => {
      knob.style.transform = `translate(${dx}px, ${dy}px)`;
    };

    stickZone.addEventListener('touchstart', e => {
      e.preventDefault();
      const t = e.changedTouches[0];
      const r = getStickRect();
      stickActive = t.identifier;
      stickOrigin = { x: r.left + r.width / 2, y: r.top + r.height / 2 };
    }, { passive: false });

    stickZone.addEventListener('touchmove', e => {
      e.preventDefault();
      for (const t of e.changedTouches) {
        if (t.identifier !== stickActive) continue;
        const r    = getStickRect();
        const maxR = r.width / 2;
        let dx = t.clientX - stickOrigin.x;
        let dy = t.clientY - stickOrigin.y;
        const dist = Math.hypot(dx, dy);
        if (dist > maxR) { dx = dx / dist * maxR; dy = dy / dist * maxR; }
        this._stickX = dx / maxR;
        this._stickY = dy / maxR;
        updateKnob(dx, dy);
      }
    }, { passive: false });

    const endStick = e => {
      for (const t of e.changedTouches) {
        if (t.identifier === stickActive) {
          stickActive   = null;
          this._stickX  = 0;
          this._stickY  = 0;
          updateKnob(0, 0);
        }
      }
    };
    stickZone.addEventListener('touchend',    endStick, { passive: false });
    stickZone.addEventListener('touchcancel', endStick, { passive: false });

    // Action buttons
    document.querySelectorAll('.touch-btn').forEach(btn => {
      const key = btn.dataset.key;
      btn.addEventListener('touchstart', e => {
        e.preventDefault();
        this._touchBtns[key] = true;
        btn.classList.add('pressed');
      }, { passive: false });
      const up = e => {
        e.preventDefault();
        this._touchBtns[key] = false;
        btn.classList.remove('pressed');
      };
      btn.addEventListener('touchend',    up, { passive: false });
      btn.addEventListener('touchcancel', up, { passive: false });
    });
  }

  // ── Show/hide touch overlay ─────────────────────────────────────────────────
  showTouchOverlay() {
    const o = document.getElementById('touch-overlay');
    if (o) o.classList.remove('hidden');
  }
  hideTouchOverlay() {
    const o = document.getElementById('touch-overlay');
    if (o) o.classList.add('hidden');
  }

  // ── Called once per frame to snapshot state ─────────────────────────────────
  update() {
    this._prev        = { ...this.keys };
    this._touchBtnsPrev = { ...this._touchBtns };
    this._justUp      = {};
  }

  // ── Accessors ───────────────────────────────────────────────────────────────
  held(key)    { return !!(this.keys[key] || this._touchBtns[key]); }
  pressed(key) {
    // Edge: not held last frame, held this frame
    return !!(
      (this.keys[key] && !this._prev[key]) ||
      (this._touchBtns[key] && !this._touchBtnsPrev[key])
    );
  }
  released(key) {
    return !!(this._justUp[key] || (!this._touchBtns[key] && this._touchBtnsPrev[key]));
  }

  // ── Shorthand game actions ──────────────────────────────────────────────────
  get confirmPressed() { return this.pressed('z') || this.pressed('enter'); }
  get confirmHeld()    { return this.held('z') || this.held('enter'); }
  get cancelPressed()  { return this.pressed('x') || this.pressed('escape'); }
  get menuPressed()    { return this.pressed('c'); }
  get defendHeld()     { return this.held('shift'); }

  get moveX() {
    if (this._stickX !== 0) return this._stickX;
    if (this.held('arrowleft')  || this.held('a')) return -1;
    if (this.held('arrowright') || this.held('d')) return  1;
    return 0;
  }
  get moveY() {
    if (this._stickY !== 0) return this._stickY;
    if (this.held('arrowup')   || this.held('w')) return -1;
    if (this.held('arrowdown') || this.held('s')) return  1;
    return 0;
  }

  get moveXPressed() {
    return this.pressed('arrowleft') || this.pressed('a')
        || this.pressed('arrowright') || this.pressed('d');
  }
  get moveYPressed() {
    return this.pressed('arrowup') || this.pressed('w')
        || this.pressed('arrowdown') || this.pressed('s');
  }
  get moveXDir() {
    if (this.pressed('arrowright') || this.pressed('d')) return  1;
    if (this.pressed('arrowleft')  || this.pressed('a')) return -1;
    return 0;
  }
  get moveYDir() {
    if (this.pressed('arrowdown') || this.pressed('s')) return  1;
    if (this.pressed('arrowup')   || this.pressed('w')) return -1;
    return 0;
  }
}
