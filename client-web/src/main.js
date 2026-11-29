/**
 * main.js — Entry point for Deltarune Battle Simulator Web Client.
 * Manages AppState machine: LOADING → SAVE_SELECT → BOSS_SELECT → BATTLE → RESULT
 */

import { Renderer }    from './engine/renderer.js';
import { Input }       from './engine/input.js';
import { AudioEngine } from './engine/audio.js';
import { AssetLoader } from './loader/AssetLoader.js';
import { Updater }     from './loader/Updater.js';
import { BattleScene } from './battle/BattleScene.js';
import { SaveManager, defaultSave } from './battle/SaveManager.js';

// ── App states ────────────────────────────────────────────────────────────────
const STATE = {
  LOADING:     'loading',
  SAVE_SELECT: 'save_select',
  BOSS_SELECT: 'boss_select',
  BATTLE:      'battle',
  RESULT:      'result',
};

// ── Boss data (augmented with RE info from data.win) ─────────────────────────
const BOSSES_CH1 = [
  {
    id: 'lancer',
    name: 'Lancer',
    chapter: 1,
    maxHp: 650, def: 2,
    bgm: 'vs_lancer.ogg', bgmLoop: 1.4,
    bulletColor: '#3838e8',
    acts: ['Check', 'Flirt', 'Insult'],
    actMercy: { Check: 0.1, Flirt: 0.3, Insult: -0.1 },
    actDialog: {
      Check: '* Lancer\n  ATK 8  DEF 2  HP 650\n  "SPADE KID. SON OF THE KING."',
      Flirt: '* You tried to flirt with Lancer.\n  He looks very confused.',
      Insult: '* You insulted Lancer.\n  He\'s even more determined!',
    },
    hurtDialog: ['Hehehe!', 'You got me!', 'Ow!', 'Mwahaha!'],
    patterns: [
      { type: 'wave' },
      { type: 'rain' },
      { type: 'bounce' },
    ],
    xp: 50, gold: 20,
  },
  {
    id: 'king',
    name: 'King',
    chapter: 1,
    maxHp: 1200, def: 5,
    bgm: 'king.ogg', bgmLoop: 0,
    bulletColor: '#e8a030',
    acts: ['Check', 'Plead', 'Challenge'],
    actMercy: { Check: 0.0, Plead: 0.15, Challenge: 0.0 },
    actDialog: {
      Check: '* King\n  ATK 20  DEF 5  HP 1200\n  "THE ABSOLUTE RULER OF THE DARK WORLD."',
      Plead: '* You pleaded with the King.\n  He pauses for a moment.',
      Challenge: '* You challenged the King!\n  He looks amused.',
    },
    hurtDialog: ['Insolent!', 'You dare!', 'Is that all?', 'SILENCE!'],
    patterns: [
      { type: 'radial' },
      { type: 'aimed' },
      { type: 'rain' },
      { type: 'pull' },
    ],
    xp: 300, gold: 100,
  },
];

const BOSSES_CH2 = [
  {
    id: 'queen',
    name: 'Queen',
    chapter: 2,
    maxHp: 1800, def: 8,
    bgm: 'queen_boss.ogg', bgmLoop: 0,
    bulletColor: '#e038c0',
    acts: ['Check', 'Flatter', 'Debate'],
    actMercy: { Check: 0.0, Flatter: 0.2, Debate: 0.15 },
    actDialog: {
      Check: '* Queen\n  ATK 25  DEF 8  HP 1800\n  "THE QUEEN OF CYBER CITY."',
      Flatter: '* You flattered Queen.\n  "Oh ho ho! How DELIGHTFUL!"',
      Debate: '* You debated Queen.\n  She provides counterarguments.',
    },
    hurtDialog: ['How RUDE!', 'Oh ho ho!', 'Delightfully painful!', 'UNACCEPTABLE!'],
    patterns: [
      { type: 'sinwave' },
      { type: 'aimed' },
      { type: 'rain' },
      { type: 'radial' },
      { type: 'pull' },
    ],
    xp: 500, gold: 200,
  },
  {
    id: 'spamton_neo',
    name: 'Spamton NEO',
    chapter: 2,
    maxHp: 2800, def: 10,
    bgm: 'spamton_happy.ogg', bgmLoop: 0,
    bulletColor: '#ffe040',
    acts: ['Check', 'Offer', 'Pray'],
    actMercy: { Check: 0.0, Offer: 0.1, Pray: 0.35 },
    actDialog: {
      Check: '* Spamton NEO\n  ATK 35  DEF 10  HP 2800\n  "[[BIG SHOT]]"',
      Offer: '* You offered a deal.\n  He REALLY wants to hear more.',
      Pray: '* Ralsei prayed for Spamton.\n  Something seems to reach him.',
    },
    hurtDialog: ['[[YOU CANNOT WIN]]', '[[BIG SHOT]]', '[[CALL NOW]]', '[[DEAL OF A LIFETIME]]'],
    patterns: [
      { type: 'rain' },
      { type: 'bounce' },
      { type: 'sinwave' },
      { type: 'pull' },
      { type: 'radial' },
    ],
    xp: 1000, gold: 500,
  },
];

const ALL_BOSSES = [...BOSSES_CH1, ...BOSSES_CH2];

// ── Main App ──────────────────────────────────────────────────────────────────
class App {
  constructor() {
    this.state      = STATE.LOADING;
    this.canvas     = document.getElementById('gameCanvas');
    this.renderer   = new Renderer(this.canvas);
    this.input      = new Input();
    this.assetLoader = new AssetLoader();
    this.audio      = new AudioEngine(this.assetLoader);
    this.saveMgr    = new SaveManager();

    this.currentSave   = null;
    this.selectedBoss  = null;
    this.battleScene   = null;
    this.bossCursor    = 0;
    this.saveCursor    = 0;
    this.chapterFilter = 'all';

    this._lastTime = 0;
    this._frame    = this._frame.bind(this);

    // Auto-detect touch
    if ('ontouchstart' in window) {
      this.input.showTouchOverlay();
    }

    this._init();
  }

  async _init() {
    // Show loader screen
    document.getElementById('screen-loader').classList.remove('hidden');
    document.getElementById('screen-save').classList.add('hidden');
    document.getElementById('screen-boss').classList.add('hidden');
    document.getElementById('screen-battle').classList.add('hidden');

    // Run updater (checks for new assets)
    const updater = new Updater(this.assetLoader);
    await updater.run().catch(e => console.warn('Updater skipped:', e));

    // Init audio (need gesture first; we do it lazy on first interact)
    document.addEventListener('keydown',   () => this._ensureAudio(), { once: true });
    document.addEventListener('touchstart', () => this._ensureAudio(), { once: true });
    document.addEventListener('click',      () => this._ensureAudio(), { once: true });

    // Wire Export/Import buttons
    document.getElementById('btn-export')?.addEventListener('click', () => {
      this.saveMgr.exportJSON(this.saveCursor);
    });
    document.getElementById('btn-import')?.addEventListener('click', async () => {
      const save = await this.saveMgr.importJSON();
      if (save) this._refreshSaveUI();
    });

    // Wire chapter filter buttons
    document.querySelectorAll('.chapter-btn').forEach(btn => {
      btn.addEventListener('click', () => {
        this.chapterFilter = btn.dataset.chapter;
        document.querySelectorAll('.chapter-btn').forEach(b => b.classList.remove('active'));
        btn.classList.add('active');
        this._refreshBossUI();
      });
    });

    // Wire boss cards
    document.querySelectorAll('.boss-card').forEach(card => {
      card.addEventListener('click', () => {
        const bossId = card.dataset.boss;
        this._selectBoss(bossId);
      });
    });

    // Wire save slots
    document.querySelectorAll('.save-slot').forEach(slot => {
      slot.addEventListener('click', () => {
        const idx = parseInt(slot.dataset.slot, 10);
        this._selectSave(idx);
      });
    });

    // Transition to save select
    this.state = STATE.SAVE_SELECT;
    this._showScreen('save');
    this._refreshSaveUI();

    requestAnimationFrame(this._frame);
  }

  async _ensureAudio() {
    if (!this.audio._started) {
      await this.audio.init();
      // Preload common SFX
      ['snd_select', 'snd_menumove', 'snd_text', 'snd_save', 'snd_battleenter'].forEach(s =>
        this.audio.preload(`audio/sfx/${s}.ogg`).catch(() => {})
      );
    }
  }

  _showScreen(name) {
    ['loader','save','boss','battle'].forEach(s => {
      const el = document.getElementById(`screen-${s}`);
      if (el) el.classList.toggle('hidden', s !== name);
    });
    if (name === 'battle') {
      this.canvas.style.display = 'block';
    }
  }

  _refreshSaveUI() {
    document.querySelectorAll('.save-slot').forEach(slot => {
      const idx = parseInt(slot.dataset.slot, 10);
      const info = this.saveMgr.slotSummary(idx);
      const nameEl = slot.querySelector('.slot-name');
      const infoEl = slot.querySelector('.slot-info');
      if (info) {
        if (nameEl) nameEl.textContent = info.name;
        if (infoEl) infoEl.textContent = `Ch.${info.chapter} · LV${info.level} · ${info.location} · ${info.play_time}`;
        slot.classList.remove('empty');
      } else {
        if (nameEl) nameEl.textContent = `Slot ${idx + 1}`;
        if (infoEl) infoEl.textContent = '— Empty —';
        slot.classList.add('empty');
      }
    });
  }

  _refreshBossUI() {
    document.querySelectorAll('.boss-card').forEach(card => {
      const bossId = card.dataset.boss;
      const boss = ALL_BOSSES.find(b => b.id === bossId);
      if (!boss) { card.style.display = 'none'; return; }
      const show = this.chapterFilter === 'all' || boss.chapter === parseInt(this.chapterFilter);
      card.style.display = show ? '' : 'none';
    });
  }

  _selectSave(idx) {
    this.saveCursor = idx;
    const existing = this.saveMgr.load(idx);
    this.currentSave = existing ?? defaultSave();
    this.currentSave.slot = idx;

    // Mark active slot
    document.querySelectorAll('.save-slot').forEach((s, i) => {
      s.classList.toggle('active', i === idx);
    });

    this.state = STATE.BOSS_SELECT;
    this._showScreen('boss');
    this._refreshBossUI();

    this.audio.playSfx('audio/sfx/snd_select.ogg').catch(() => this.audio.bip(660));
  }

  _selectBoss(bossId) {
    this.selectedBoss = ALL_BOSSES.find(b => b.id === bossId);
    if (!this.selectedBoss) return;

    document.querySelectorAll('.boss-card').forEach(c => {
      c.classList.toggle('active', c.dataset.boss === bossId);
    });

    this.audio.playSfx('audio/sfx/snd_battleenter.ogg').catch(() => this.audio.bip(440, 0.1));

    // Transition to battle after short delay
    setTimeout(() => this._startBattle(), 400);
  }

  _startBattle() {
    this.state = STATE.BATTLE;
    this._showScreen('battle');

    // Preload boss BGM
    if (this.selectedBoss.bgm) {
      this.audio.preload(`audio/music/${this.selectedBoss.bgm}`);
    }

    const boss = {
      ...this.selectedBoss,
      hp: this.selectedBoss.maxHp,
    };

    this.battleScene = new BattleScene(
      this.renderer,
      this.input,
      this.audio,
      boss,
      this.currentSave.party,
      (result) => this._onBattleEnd(result)
    );
  }

  _onBattleEnd(result) {
    // Update save with new party HP/XP
    if (result === 'win' && this.currentSave) {
      this.currentSave.boss_defeated = this.currentSave.boss_defeated ?? [];
      this.currentSave.boss_defeated.push(this.selectedBoss.id);
      this.saveMgr.save(this.saveCursor, this.currentSave);
    }

    this.battleScene = null;
    this.state = STATE.BOSS_SELECT;
    this._showScreen('boss');
    this.audio.stopBgm();
    this.audio.playBgm('audio/music/battle.ogg').catch(() => {});
  }

  // ── RAF loop ─────────────────────────────────────────────────────────────────
  _frame(ts) {
    const dt = Math.min((ts - this._lastTime) / 1000, 0.1);
    this._lastTime = ts;

    this.input.update();

    if (this.state === STATE.BATTLE && this.battleScene) {
      this.battleScene.update(dt);
      this.battleScene.draw();
    }

    requestAnimationFrame(this._frame);
  }
}

// ── Boot ──────────────────────────────────────────────────────────────────────
window.addEventListener('DOMContentLoaded', () => {
  window._app = new App();
});
