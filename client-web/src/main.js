/**
 * main.js — Entry point untuk Deltarune Battle Simulator Web Client.
 * AppState: LOADING → SAVE_SELECT → BOSS_SELECT → BATTLE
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
};

// ── Boss data ─────────────────────────────────────────────────────────────────
const ALL_BOSSES = [
  {
    id: 'lancer', name: 'Lancer', chapter: 1,
    subtitle: 'Spade Kid. Son of the King.',
    maxHp: 650, def: 2,
    bgm: 'lancerfight.ogg', bgmLoop: 1.4,
    bulletColor: '#3838e8',
    acts: ['Check', 'Flirt', 'Insult'],
    actMercy: { Check: 0.1, Flirt: 0.3, Insult: -0.1 },
    actDialog: {
      Check:  '* Lancer\n  ATK 8  DEF 2  HP 650\n  "SPADE KID. SON OF THE KING."',
      Flirt:  '* You tried to flirt with Lancer.\n  He looks very confused.',
      Insult: '* You insulted Lancer.\n  He\'s even more determined!',
    },
    hurtDialog: ['Hehehe!', 'You got me!', 'Ow!', 'Mwahaha!'],
    patterns: [{ type:'wave' }, { type:'rain' }, { type:'bounce' }],
    xp: 50, gold: 20,
  },
  {
    id: 'king', name: 'King', chapter: 1,
    subtitle: 'The absolute ruler of the Dark World.',
    maxHp: 1200, def: 5,
    bgm: 'kingboss.ogg', bgmLoop: 0,
    bulletColor: '#e8a030',
    acts: ['Check', 'Plead', 'Challenge'],
    actMercy: { Check: 0.0, Plead: 0.15, Challenge: 0.0 },
    actDialog: {
      Check:     '* King\n  ATK 20  DEF 5  HP 1200\n  "THE ABSOLUTE RULER."',
      Plead:     '* You pleaded with the King.\n  He pauses for a moment.',
      Challenge: '* You challenged the King!\n  He looks amused.',
    },
    hurtDialog: ['Insolent!', 'You dare!', 'Is that all?', 'SILENCE!'],
    patterns: [{ type:'radial' }, { type:'aimed' }, { type:'rain' }, { type:'pull' }],
    xp: 300, gold: 100,
  },
  {
    id: 'queen', name: 'Queen', chapter: 2,
    subtitle: 'The Queen of Cyber City.',
    maxHp: 1800, def: 8,
    bgm: 'queen_boss.ogg', bgmLoop: 0,
    bulletColor: '#e038c0',
    acts: ['Check', 'Flatter', 'Debate'],
    actMercy: { Check: 0.0, Flatter: 0.2, Debate: 0.15 },
    actDialog: {
      Check:   '* Queen\n  ATK 25  DEF 8  HP 1800\n  "THE QUEEN OF CYBER CITY."',
      Flatter: '* You flattered Queen.\n  "Oh ho ho! How DELIGHTFUL!"',
      Debate:  '* You debated Queen.\n  She provides counterarguments.',
    },
    hurtDialog: ['How RUDE!', 'Oh ho ho!', 'Delightfully painful!', 'UNACCEPTABLE!'],
    patterns: [{ type:'sinwave' }, { type:'aimed' }, { type:'rain' }, { type:'radial' }, { type:'pull' }],
    xp: 500, gold: 200,
  },
  {
    id: 'spamton_neo', name: 'Spamton NEO', chapter: 2,
    subtitle: '[[BIG SHOT]]',
    maxHp: 2800, def: 10,
    bgm: 'spamton_happy.ogg', bgmLoop: 0,
    bulletColor: '#ffe040',
    acts: ['Check', 'Offer', 'Pray'],
    actMercy: { Check: 0.0, Offer: 0.1, Pray: 0.35 },
    actDialog: {
      Check: '* Spamton NEO\n  ATK 35  DEF 10  HP 2800\n  "[[BIG SHOT]]"',
      Offer: '* You offered a deal.\n  He REALLY wants to hear more.',
      Pray:  '* Ralsei prayed for Spamton.\n  Something seems to reach him.',
    },
    hurtDialog: ['[[YOU CANNOT WIN]]', '[[BIG SHOT]]', '[[CALL NOW]]', '[[DEAL OF A LIFETIME]]'],
    patterns: [{ type:'rain' }, { type:'bounce' }, { type:'sinwave' }, { type:'pull' }, { type:'radial' }],
    xp: 1000, gold: 500,
  },
];

// ── Main App ──────────────────────────────────────────────────────────────────
class App {
  constructor() {
    this.state     = STATE.LOADING;
    this.canvas    = document.getElementById('battle-canvas');
    this.renderer  = new Renderer(this.canvas);
    this.input     = new Input();
    this.assetLoader = new AssetLoader();
    this.audio     = new AudioEngine(this.assetLoader);
    this.saveMgr   = new SaveManager();

    this.currentSave  = null;
    this.selectedBoss = null;
    this.battleScene  = null;
    this.saveCursor   = 0;

    this._lastTime = 0;
    this._frame    = this._frame.bind(this);

    this._init();
  }

  async _init() {
    this._showScreen('loader');

    // Jalankan updater
    try {
      const updater = new Updater(this.assetLoader);
      await updater.run();
    } catch (e) {
      console.warn('Updater skipped:', e);
    }

    // Audio lazy-init on first interaction
    const ensureAudio = () => this._ensureAudio();
    document.addEventListener('keydown',    ensureAudio, { once: true });
    document.addEventListener('touchstart', ensureAudio, { once: true });
    document.addEventListener('click',      ensureAudio, { once: true });

    // Wire import save button
    const btnImport = document.getElementById('btn-import-save');
    const inputFile = document.getElementById('input-import-file');
    if (btnImport && inputFile) {
      btnImport.addEventListener('click', () => inputFile.click());
      inputFile.addEventListener('change', async () => {
        const save = await this.saveMgr.importJSON();
        if (save) this._buildSaveSlots();
      });
    }

    // Wire back button
    document.getElementById('btn-boss-back')?.addEventListener('click', () => {
      this._showScreen('save');
      this.state = STATE.SAVE_SELECT;
    });

    // Build UI
    this._buildSaveSlots();
    this._showScreen('save');
    this.state = STATE.SAVE_SELECT;

    requestAnimationFrame(this._frame);
  }

  async _ensureAudio() {
    if (!this.audio._started) {
      await this.audio.init().catch(() => {});
      ['snd_select','snd_menumove','snd_text','snd_save','snd_battleenter']
        .forEach(s => this.audio.preload(`assets/audio/sfx/${s}.ogg`).catch(() => {}));
    }
  }

  // ── Build save slot UI ───────────────────────────────────────────────────────
  _buildSaveSlots() {
    const container = document.getElementById('save-slots');
    if (!container) return;
    container.innerHTML = '';

    for (let i = 0; i < 3; i++) {
      const info = this.saveMgr.slotSummary(i);
      const slot = document.createElement('div');
      slot.className = 'save-slot';
      slot.dataset.slot = i;

      if (info) {
        const pt = info.play_time;
        slot.innerHTML = `
          <div>
            <div class="save-slot-label">📁 ${info.name}</div>
            <div class="save-slot-info">Ch.${info.chapter} · LV${info.level} · ${info.location} · ${pt}</div>
          </div>
          <div class="save-slot-actions">
            <button class="btn-secondary small btn-delete-slot" data-slot="${i}">🗑</button>
          </div>`;
      } else {
        slot.innerHTML = `
          <div>
            <div class="save-slot-label">── Slot ${i + 1} ──</div>
            <div class="save-slot-info">Empty — Start new game</div>
          </div>`;
      }

      slot.addEventListener('click', (e) => {
        if (e.target.classList.contains('btn-delete-slot')) {
          e.stopPropagation();
          this.saveMgr.delete(parseInt(e.target.dataset.slot));
          this._buildSaveSlots();
          return;
        }
        this._selectSave(i);
      });

      container.appendChild(slot);
    }
  }

  // ── Build boss list UI ────────────────────────────────────────────────────────
  _buildBossList() {
    const container = document.getElementById('boss-list');
    if (!container) return;
    container.innerHTML = '';

    const beaten = this.currentSave?.boss_defeated ?? [];

    for (const boss of ALL_BOSSES) {
      const entry = document.createElement('div');
      entry.className = 'boss-entry';
      entry.dataset.boss = boss.id;

      const wasBeaten = beaten.includes(boss.id);
      entry.innerHTML = `
        <span class="boss-ch-badge ch${boss.chapter}">Ch.${boss.chapter}</span>
        <div>
          <div class="boss-name">${boss.name}</div>
          <div class="boss-title">${boss.subtitle}</div>
        </div>
        <div style="margin-left:auto;display:flex;align-items:center;gap:8px">
          <span style="font-size:0.75rem;color:var(--muted)">HP ${boss.maxHp}</span>
          ${wasBeaten ? '<span class="boss-beaten-tag">✓ BEATEN</span>' : ''}
        </div>`;

      entry.addEventListener('click', () => this._selectBoss(boss.id));
      container.appendChild(entry);
    }
  }

  _selectSave(idx) {
    this.saveCursor = idx;
    this.currentSave = this.saveMgr.load(idx) ?? defaultSave();
    this.currentSave.slot = idx;

    // Highlight selected slot
    document.querySelectorAll('.save-slot').forEach((s, i) => {
      s.classList.toggle('selected', i === idx);
    });

    this.audio.playSfx('assets/audio/sfx/snd_select.ogg').catch(() => this.audio.bip(660));

    this._buildBossList();
    this._showScreen('boss');
    this.state = STATE.BOSS_SELECT;
  }

  _selectBoss(bossId) {
    this.selectedBoss = ALL_BOSSES.find(b => b.id === bossId);
    if (!this.selectedBoss) return;

    document.querySelectorAll('.boss-entry').forEach(c => {
      c.classList.toggle('selected', c.dataset.boss === bossId);
    });

    this.audio.playSfx('assets/audio/sfx/snd_battleenter.ogg').catch(() => this.audio.bip(440, 0.1));
    setTimeout(() => this._startBattle(), 400);
  }

  _startBattle() {
    this.state = STATE.BATTLE;
    this._showScreen('battle');

    if (this.selectedBoss.bgm) {
      this.audio.preload(`assets/audio/music/${this.selectedBoss.bgm}`).catch(() => {});
    }

    const boss = { ...this.selectedBoss, hp: this.selectedBoss.maxHp };

    this.battleScene = new BattleScene(
      this.renderer, this.input, this.audio,
      boss, this.currentSave.party,
      (result) => this._onBattleEnd(result)
    );
  }

  _onBattleEnd(result) {
    if (result === 'win' && this.currentSave) {
      this.currentSave.boss_defeated = this.currentSave.boss_defeated ?? [];
      if (!this.currentSave.boss_defeated.includes(this.selectedBoss.id)) {
        this.currentSave.boss_defeated.push(this.selectedBoss.id);
      }
      this.saveMgr.save(this.saveCursor, this.currentSave);
    }

    this.battleScene = null;
    this.audio.stopBgm();
    this._buildBossList();
    this._showScreen('boss');
    this.state = STATE.BOSS_SELECT;
  }

  _showScreen(name) {
    ['loader','save','boss','battle'].forEach(s => {
      const el = document.getElementById(`screen-${s}`);
      if (el) el.classList.toggle('hidden', s !== name);
    });
    // Show touch overlay hanya saat battle & touch device
    const overlay = document.getElementById('touch-overlay');
    if (overlay) {
      overlay.classList.toggle('hidden',
        name !== 'battle' || !('ontouchstart' in window));
    }
  }

  // ── RAF loop ──────────────────────────────────────────────────────────────────
  _frame(ts) {
    const dt = Math.min((ts - (this._lastTime || ts)) / 1000, 0.1);
    this._lastTime = ts;

    this.input.update();

    if (this.state === STATE.BATTLE && this.battleScene) {
      this.battleScene.update(dt);
      this.battleScene.draw();
    }

    requestAnimationFrame(this._frame);
  }
}

// ── Boot ───────────────────────────────────────────────────────────────────────
window.addEventListener('DOMContentLoaded', () => { window._app = new App(); });
