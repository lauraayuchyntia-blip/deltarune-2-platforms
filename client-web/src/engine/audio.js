/**
 * audio.js
 * Web Audio API wrapper. Loads ogg/mp3 from IndexedDB via AssetLoader.
 * Handles BGM (looping) and SFX (one-shot). Falls back silently if
 * AudioContext is unavailable or if audio files aren't cached yet.
 */

export class AudioEngine {
  constructor(assetLoader) {
    this.loader = assetLoader;
    this.ctx    = null;
    this.buffers = {};       // path → AudioBuffer
    this.bgmNode = null;     // current BGM source
    this.bgmPath = null;
    this.musicVol = 0.7;
    this.sfxVol   = 0.9;
    this._gainBgm = null;
    this._gainSfx = null;
    this._started = false;
  }

  // ── Initialize AudioContext (must be after user gesture) ───────────────────
  async init() {
    try {
      this.ctx = new (window.AudioContext || window.webkitAudioContext)();
      this._gainBgm = this.ctx.createGain();
      this._gainSfx = this.ctx.createGain();
      this._gainBgm.gain.value = this.musicVol;
      this._gainSfx.gain.value = this.sfxVol;
      this._gainBgm.connect(this.ctx.destination);
      this._gainSfx.connect(this.ctx.destination);
      this._started = true;
    } catch (e) {
      console.warn('AudioContext unavailable:', e);
    }
  }

  _ensureCtx() {
    if (this.ctx && this.ctx.state === 'suspended') {
      this.ctx.resume().catch(() => {});
    }
  }

  // ── Preload a sound file ────────────────────────────────────────────────────
  async preload(path) {
    if (!this._started || this.buffers[path]) return;
    try {
      const buf = await this.loader.loadAudioBuffer(path, this.ctx);
      if (buf) this.buffers[path] = buf;
    } catch (e) {
      console.warn('Audio preload failed:', path, e);
    }
  }

  // ── Play BGM (loops) ────────────────────────────────────────────────────────
  async playBgm(path, loopStart = 0) {
    if (!this._started) return;
    this._ensureCtx();
    if (this.bgmPath === path) return;  // already playing
    this.stopBgm();
    if (!this.buffers[path]) await this.preload(path);
    if (!this.buffers[path]) return;

    const src = this.ctx.createBufferSource();
    src.buffer    = this.buffers[path];
    src.loop      = true;
    src.loopStart = loopStart;
    src.loopEnd   = this.buffers[path].duration;
    src.connect(this._gainBgm);
    src.start();
    this.bgmNode = src;
    this.bgmPath = path;
  }

  stopBgm() {
    if (this.bgmNode) {
      try { this.bgmNode.stop(); } catch {}
      this.bgmNode = null;
      this.bgmPath = null;
    }
  }

  // ── Play SFX (one-shot) ─────────────────────────────────────────────────────
  async playSfx(path, volume = 1) {
    if (!this._started) return;
    this._ensureCtx();
    if (!this.buffers[path]) await this.preload(path);
    if (!this.buffers[path]) return;

    const src  = this.ctx.createBufferSource();
    const gain = this.ctx.createGain();
    gain.gain.value = volume;
    src.buffer = this.buffers[path];
    src.connect(gain);
    gain.connect(this._gainSfx);
    src.start();
  }

  // ── Typewriter "bip" (synthetic beep fallback if no ogg cached) ─────────────
  bip(freq = 440, dur = 0.04) {
    if (!this._started) return;
    this._ensureCtx();
    try {
      const osc  = this.ctx.createOscillator();
      const gain = this.ctx.createGain();
      osc.type            = 'square';
      osc.frequency.value = freq;
      gain.gain.setValueAtTime(0.08 * this.sfxVol, this.ctx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.001, this.ctx.currentTime + dur);
      osc.connect(gain);
      gain.connect(this.ctx.destination);
      osc.start();
      osc.stop(this.ctx.currentTime + dur);
    } catch {}
  }

  // ── Volume controls ─────────────────────────────────────────────────────────
  setMusicVolume(v) {
    this.musicVol = v;
    if (this._gainBgm) this._gainBgm.gain.value = v;
  }
  setSfxVolume(v) {
    this.sfxVol = v;
    if (this._gainSfx) this._gainSfx.gain.value = v;
  }
}
