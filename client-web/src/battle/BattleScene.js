/**
 * BattleScene.js
 * Full Deltarune battle loop connecting all modules.
 * Phases: INTRO → MENU → FIGHT_TIMING → BULLET_PHASE → DIALOG → WIN/LOSE
 */

import { NarrativeBox, SpeechBubble } from './DialogBox.js';
import { CommandMenu, ActMenu, FightTimingBar } from './Menu.js';
import {
  Bullet, spawnRadialBurst, spawnAimedSpread, spawnFallingRain,
  spawnRisingWave, spawnHorizontalWave, spawnBouncing,
  spawnSinWave, spawnPullField, checkSoulHit, totalPull,
} from './BulletPattern.js';

const CFG = () => window.DELTARUNE_CONFIG;

// ── Battle phases ─────────────────────────────────────────────────────────────
const PHASE = {
  INTRO:         'intro',
  MENU:          'menu',
  FIGHT_TIMING:  'fight_timing',
  ENEMY_TURN:    'enemy_turn',   // bullet phase
  ACT_MENU:      'act_menu',
  DIALOG:        'dialog',       // mid-battle text
  ITEM:          'item',
  WIN:           'win',
  LOSE:          'lose',
  TRANSITION:    'transition',
};

// ── Soul (player heart) ────────────────────────────────────────────────────────
class Soul {
  constructor(boxRect) {
    this.r   = 7;
    this.x   = boxRect.x + boxRect.w / 2;
    this.y   = boxRect.y + boxRect.h / 2;
    this.spd = CFG()?.SOUL_SPEED ?? 300;
    this.invincible = 0;    // seconds of iframes
    this.dead = false;
    this.box = boxRect;
  }

  update(dt, input, bullets) {
    if (this.dead) return;
    if (this.invincible > 0) this.invincible -= dt;

    // Movement
    const mx = input.moveX, my = input.moveY;
    const len = Math.hypot(mx, my);
    const nx = len > 0.1 ? mx / len : mx;
    const ny = len > 0.1 ? my / len : my;

    // Apply pull forces
    const pull = totalPull(bullets, this.x, this.y);
    this.x += (nx * this.spd + pull.x) * dt;
    this.y += (ny * this.spd + pull.y) * dt;

    // Clamp to box
    const { x: bx, y: by, w: bw, h: bh } = this.box;
    this.x = Math.max(bx + this.r, Math.min(bx + bw - this.r, this.x));
    this.y = Math.max(by + this.r, Math.min(by + bh - this.r, this.y));

    // Collision
    if (this.invincible <= 0) {
      const dmg = checkSoulHit(bullets, this.x, this.y, this.r - 1);
      if (dmg > 0) return dmg;
    }
    return 0;
  }

  draw(R) {
    if (this.dead) return;
    const alpha = this.invincible > 0 ? (Math.floor(this.invincible * 20) % 2 ? 0.3 : 1) : 1;
    R.setAlpha(alpha);
    // Heart shape via path
    const ctx = R.ctx;
    const r = this.r;
    ctx.save();
    ctx.translate(this.x, this.y);
    ctx.beginPath();
    ctx.moveTo(0, r * 0.6);
    ctx.bezierCurveTo(-r, -r * 0.1, -r * 1.2, -r, 0, -r * 0.4);
    ctx.bezierCurveTo( r * 1.2, -r,  r,  -r * 0.1, 0, r * 0.6);
    ctx.closePath();
    ctx.fillStyle = '#e03838';
    ctx.fill();
    ctx.restore();
    R.resetAlpha();
  }
}

// ── Main BattleScene class ─────────────────────────────────────────────────────
export class BattleScene {
  /**
   * @param {Renderer}     renderer
   * @param {Input}        input
   * @param {AudioEngine}  audio
   * @param {BossInfo}     boss      { name, hp, maxHp, sprite?, actsHTML?, patterns, dialog[] }
   * @param {object[]}     party     [{ name, hp, hp_max, atk, def, tp }]
   * @param {function}     onEnd     (result: 'win'|'lose'|'flee') => void
   */
  constructor(renderer, input, audio, boss, party, onEnd) {
    this.R      = renderer;
    this.input  = input;
    this.audio  = audio;
    this.boss   = { ...boss, hp: boss.hp ?? boss.maxHp };
    this.party  = party.map(p => ({ ...p }));
    this.onEnd  = onEnd;
    this.phase  = PHASE.INTRO;

    // Battle box (logical coords)
    const W = renderer.W, H = renderer.H;
    this.boxRect = {
      x: W * 0.25, y: H * 0.52,
      w: W * 0.50, h: H * 0.22,
    };

    this.soul    = new Soul(this.boxRect);
    this.bullets = [];
    this.cmdMenu = new CommandMenu();
    this.actMenu = new ActMenu(boss.acts ?? ['Check']);
    this.timingBar = new FightTimingBar();

    this.dialog   = null;   // NarrativeBox | null
    this.bubbles  = [];     // SpeechBubble[]
    this.turn     = 0;
    this.introTimer = 1.2;
    this.resultTimer = 0;
    this.flashTimer  = 0;
    this.flashColor  = '#fff';
    this.damagePops  = [];  // { x,y, text, timer }
    this.spareProgress = 0; // 0–1 mercy meter per enemy
    this.mercyFull = false;

    // TP for all party members
    this._tp = this.party[0]?.tp ?? 0;
    this._tpMax = CFG()?.TP_MAX ?? 100;

    // Active party member HP tracker (index 0 = Kris)
    this._targetIdx = 0;

    // Start BGM — path relative to deployed root
    if (boss.bgm) {
      const bgmPath = boss.bgm.startsWith('assets/') ? boss.bgm : `assets/audio/music/${boss.bgm}`;
      audio.playBgm(bgmPath, boss.bgmLoop ?? 0);
    }

    setTimeout(() => this._startMenu(), this.introTimer * 1000);
  }

  // ── State transitions ────────────────────────────────────────────────────────
  _startMenu() {
    this.phase = PHASE.MENU;
    this.cmdMenu.show();
    this.bullets = [];
  }

  _startFightTiming() {
    this.phase = PHASE.FIGHT_TIMING;
    this.cmdMenu.hide();
    this.timingBar.start(1.2 + this.turn * 0.05);
  }

  _startEnemyTurn() {
    this.phase = PHASE.ENEMY_TURN;
    this.cmdMenu.hide();
    this.soul = new Soul(this.boxRect);
    this.bullets = [];
    this._spawnPattern();
  }

  _startActMenu() {
    this.phase = PHASE.ACT_MENU;
    this.cmdMenu.hide();
    this.actMenu.show();
  }

  _showDialog(text, afterCb) {
    this.phase = PHASE.DIALOG;
    this.cmdMenu.hide();
    this.dialog = new NarrativeBox(text);
    this._dialogCb = afterCb;
  }

  // ── Pattern spawning ─────────────────────────────────────────────────────────
  _spawnPattern() {
    const br   = this.boxRect;
    const cx   = br.x + br.w / 2, cy = br.y + br.h / 2;
    const turn = this.turn % (this.boss.patterns?.length ?? 3);
    const patterns = this.boss.patterns ?? [];
    const pat = patterns[turn] ?? { type: 'rain' };

    const color = this.boss.bulletColor ?? '#e03838';

    switch (pat.type) {
      case 'rain':
        this._scheduleSpawn(0,   () => this.bullets.push(...spawnFallingRain(br, 6, 160, 7, 5, color)));
        this._scheduleSpawn(0.6, () => this.bullets.push(...spawnFallingRain(br, 5, 180, 7, 5, color)));
        this._scheduleSpawn(1.2, () => this.bullets.push(...spawnFallingRain(br, 7, 200, 7, 5, color)));
        break;
      case 'radial':
        this._scheduleSpawn(0,   () => this.bullets.push(...spawnRadialBurst(cx, cy-100, 8, 160, 6, 5, color)));
        this._scheduleSpawn(0.5, () => this.bullets.push(...spawnRadialBurst(cx, cy-100, 8, 160, 6, 5, color, Math.PI/8)));
        break;
      case 'aimed':
        this._scheduleSpawn(0,   () => this.bullets.push(...spawnAimedSpread(cx, br.y-20, this.soul.x, this.soul.y, 3, 0.4, 170, 6, 6, color)));
        this._scheduleSpawn(0.7, () => this.bullets.push(...spawnAimedSpread(cx, br.y-20, this.soul.x, this.soul.y, 3, 0.4, 170, 6, 6, color)));
        break;
      case 'wave':
        this._scheduleSpawn(0,   () => this.bullets.push(...spawnHorizontalWave(br, 4, 150, 6, 5, color)));
        this._scheduleSpawn(0.8, () => this.bullets.push(...spawnHorizontalWave(br, 4, 150, 6, 5, color, true)));
        break;
      case 'bounce':
        for (let i = 0; i < 4; i++) {
          this._scheduleSpawn(i * 0.25, () =>
            this.bullets.push(spawnBouncing(cx, br.y, Math.PI/4 + Math.random()*Math.PI/4, 180, 5, 6, 5, color))
          );
        }
        break;
      case 'sinwave':
        this._scheduleSpawn(0, () => this.bullets.push(spawnSinWave(br.x-10, cy, 0, 140, 25, 2.5, 7, 5, color)));
        this._scheduleSpawn(0.3, () => this.bullets.push(spawnSinWave(br.x-10, cy-20, 0, 140, 25, 2.5, 7, 5, color)));
        this._scheduleSpawn(0.6, () => this.bullets.push(spawnSinWave(br.x-10, cy+20, 0, 140, 25, 2.5, 7, 5, color)));
        break;
      case 'pull':
        this._scheduleSpawn(0, () => this.bullets.push(spawnPullField(cx, cy, br.w/2, 120, {x:1,y:0}, 2.5)));
        this._scheduleSpawn(0.3, () => this.bullets.push(...spawnRisingWave(br, 5, 150, 7, 5, color)));
        break;
      default:
        this._scheduleSpawn(0, () => this.bullets.push(...spawnFallingRain(br, 5, 160, 7, 5, color)));
    }
  }

  _scheduleSpawn(delay, fn) {
    setTimeout(fn, delay * 1000);
  }

  // ── Update loop ──────────────────────────────────────────────────────────────
  update(dt) {
    this.damagePops.forEach(p => p.timer -= dt);
    this.damagePops = this.damagePops.filter(p => p.timer > 0);
    this.bubbles.forEach(b => b.update(dt));
    this.bubbles = this.bubbles.filter(b => b.visible);
    if (this.flashTimer > 0) this.flashTimer -= dt;

    switch (this.phase) {
      case PHASE.INTRO:
        this.introTimer -= dt;
        if (this.introTimer <= 0) this._startMenu();
        break;

      case PHASE.MENU: {
        const cmd = this.cmdMenu.update(this.input);
        if (cmd) this._handleCommand(cmd);
        break;
      }

      case PHASE.FIGHT_TIMING:
        this.timingBar.update(dt, this.input);
        if (!this.timingBar.active && this.timingBar.score !== null) {
          this._resolveFight();
        }
        break;

      case PHASE.ENEMY_TURN: {
        // Update bullets
        this.bullets.forEach(b => b.update(dt, this.boxRect, this.soul.x, this.soul.y));
        this.bullets = this.bullets.filter(b => b.alive);

        // Soul movement + damage
        const dmg = this.soul.update(dt, this.input, this.bullets);
        if (dmg > 0) this._takeDamage(dmg);

        // End enemy turn after 4 seconds of no bullets
        if (this.bullets.length === 0 && this.phase === PHASE.ENEMY_TURN) {
          this._scheduleSpawn(0.5, () => {
            if (this.phase === PHASE.ENEMY_TURN) this._startMenu();
          });
        }
        break;
      }

      case PHASE.ACT_MENU: {
        const act = this.actMenu.update(this.input);
        if (act === 'BACK') { this._startMenu(); break; }
        if (act) this._handleAct(act);
        break;
      }

      case PHASE.DIALOG:
        if (this.dialog) {
          this.dialog.update(dt);
          if (this.input.confirmPressed) {
            if (!this.dialog.finished) {
              this.dialog.finish();
            } else {
              this.dialog = null;
              if (this._dialogCb) { this._dialogCb(); this._dialogCb = null; }
            }
          }
        }
        break;

      case PHASE.WIN:
        this.resultTimer += dt;
        if (this.resultTimer > 0.5 && this.input.confirmPressed) this.onEnd('win');
        break;

      case PHASE.LOSE:
        this.resultTimer += dt;
        if (this.resultTimer > 0.5 && this.input.confirmPressed) this.onEnd('lose');
        break;
    }
  }

  // ── Command handling ─────────────────────────────────────────────────────────
  _handleCommand(cmd) {
    switch (cmd) {
      case 'FIGHT':
        this._startFightTiming();
        this.audio.playSfx('assets/audio/sfx/snd_select.ogg').catch?.(() => this.audio.bip(660, 0.05));
        break;
      case 'ACT':
        this._startActMenu();
        break;
      case 'ITEM':
        this._showDialog('(No items in this demo.)', () => this._startMenu());
        break;
      case 'SPARE':
        if (this.spareProgress >= 1 || this.mercyFull) {
          this._spareEnemy();
        } else {
          this._showDialog(
            `${this.boss.name} seems willing to listen… (Mercy: ${Math.round(this.spareProgress * 100)}%)`,
            () => this._startEnemyTurn()
          );
        }
        break;
      case 'MAGIC':
        this._castMagic();
        break;
      case 'DEFEND':
        this._showDialog('* You brace yourself…', () => this._startEnemyTurn());
        break;
    }
  }

  _handleAct(act) {
    this.actMenu.hide();
    const line = this.boss.actDialog?.[act] ??
      `* ${this.party[0].name} used ${act}! ${this.boss.name} seems unimpressed.`;
    this.spareProgress = Math.min(1, this.spareProgress + (this.boss.actMercy?.[act] ?? 0.25));
    this._showDialog(line, () => this._startEnemyTurn());
    this.turn++;
    this._addBubble(`*${act}*`);
  }

  _castMagic() {
    if (this._tp < 20) {
      this._showDialog('* Not enough TP!', () => this._startMenu());
      return;
    }
    this._tp = Math.max(0, this._tp - 20);
    const heal = 20;
    this.party.forEach(p => { p.hp = Math.min(p.hp_max, p.hp + heal); });
    this._showDialog(
      `* Ralsei cast Heal! Party recovered ${heal} HP.`,
      () => this._startEnemyTurn()
    );
    this.turn++;
  }

  // ── Fight result ─────────────────────────────────────────────────────────────
  _resolveFight() {
    const atk = this.party[0].atk ?? 10;
    const def = Math.max(0, (this.boss.def ?? 0));
    let dmg = Math.max(1, Math.round(atk * this.timingBar.multiplier) - def);
    // Pacifist: cap damage for sparing
    this.boss.hp = Math.max(0, this.boss.hp - dmg);
    this._addDamagePop(
      this.R.W * 0.5,
      this.R.H * 0.35,
      `-${dmg}`,
      this.timingBar.rating === 'PERFECT' ? '#ffe000' : '#ff4444'
    );
    this.audio.bip(220, 0.08);
    this.flashTimer = 0.15;
    this.flashColor = '#ff4444';

    // Gain TP from attacking
    this._tp = Math.min(this._tpMax, this._tp + 10);

    if (this.boss.hp <= 0) {
      this._win();
    } else {
      const lines = this.boss.hurtDialog ?? [];
      const line  = lines[Math.floor(Math.random() * lines.length)];
      if (line) {
        this._addBubble(line);
        this._showDialog(`* ${this.boss.name}: "${line}"`, () => this._startEnemyTurn());
      } else {
        this._startEnemyTurn();
      }
    }
    this.turn++;
  }

  _takeDamage(dmg) {
    const target = this.party[this._targetIdx];
    if (!target) return;
    const actual = Math.max(1, dmg - (target.def ?? 0));
    target.hp = Math.max(0, target.hp - actual);
    this.soul.invincible = 1.0;
    this._tp = Math.min(this._tpMax, this._tp + 5);
    this._addDamagePop(this.soul.x, this.soul.y - 20, `-${actual}`, '#fff');
    this.audio.bip(180, 0.1);
    this.flashTimer = 0.1;
    this.flashColor = '#fff';

    if (target.hp <= 0) {
      target.hp = 0;
      // Check if all party dead
      if (this.party.every(p => p.hp <= 0)) {
        this._lose();
      }
    }
  }

  _spareEnemy() {
    this._win();
  }

  _win() {
    this.phase = PHASE.WIN;
    this.resultTimer = 0;
    this.bullets = [];
    this.audio.stopBgm();
    this.audio.playSfx('assets/audio/sfx/snd_won.ogg').catch?.(() => this.audio.bip(880, 0.3));
    const xpGain = this.boss.xp ?? 50;
    const goldGain = this.boss.gold ?? 20;
    this._showDialog(
      `* ${this.boss.name} was defeated!\n* Gained ${xpGain} EXP and ${goldGain} GOLD.`,
      () => { this.phase = PHASE.WIN; this.resultTimer = 0; }
    );
  }

  _lose() {
    this.phase = PHASE.LOSE;
    this.resultTimer = 0;
    this.bullets = [];
    this.audio.stopBgm();
  }

  // ── Helpers ───────────────────────────────────────────────────────────────────
  _addDamagePop(x, y, text, color) {
    this.damagePops.push({ x, y, text, color, timer: 1.2 });
  }

  _addBubble(text) {
    const br = this.boxRect;
    this.bubbles.push(new SpeechBubble(text, br.x + br.w / 2, br.y - 10, 2.5));
  }

  // ── Draw ──────────────────────────────────────────────────────────────────────
  draw() {
    const R = this.R;
    const W = R.W, H = R.H;

    R.clear('#0d0d14');

    // ── Boss sprite area ───────────────────────────────────────────────────────
    const bossW = W * 0.28, bossH = H * 0.38;
    const bossX = W * 0.36, bossY = H * 0.08;
    if (this.boss.sprite) {
      R.drawImage(this.boss.sprite, bossX, bossY, bossW, bossH);
    } else {
      // Placeholder box
      R.roundRect(bossX, bossY, bossW, bossH, 8, 'rgba(30,20,50,0.9)', '#a060e8', 2);
      R.text(this.boss.name, bossX + bossW/2, bossY + bossH/2 - 12, {
        size: 22, bold: true, color: '#fff', align: 'center',
      });
    }

    // Boss HP bar
    const hpRatio = Math.max(0, this.boss.hp / (this.boss.maxHp ?? this.boss.hp));
    R.hpBar(W * 0.1, H * 0.48, W * 0.80, 14, hpRatio, this.boss.name);

    // ── Battle box ─────────────────────────────────────────────────────────────
    if (this.phase === PHASE.ENEMY_TURN) {
      const { x, y, w, h } = this.boxRect;
      R.fillRect(x, y, w, h, '#0a0810');
      R.strokeRect(x, y, w, h, '#fff', 2.5);

      // Bullets & soul
      R.clipRect(x, y, w, h);
      this.bullets.forEach(b => b.draw(R));
      this.soul.draw(R);
      R.unclip();
    }

    // ── Party HP/TP row ────────────────────────────────────────────────────────
    const partyY = H * 0.76;
    this.party.forEach((p, i) => {
      const px = W * 0.08 + i * W * 0.30;
      const hpR = p.hp / p.hp_max;
      R.text(`${p.name}`, px, partyY, { size: 14, bold: true, color: '#fff' });
      R.hpBar(px, partyY + 16, W * 0.26, 10, hpR, `HP ${p.hp}/${p.hp_max}`);
    });
    // TP bar
    R.text('TP', W * 0.08, H * 0.835, { size: 13, color: '#a060e8' });
    R.hpBar(W * 0.14, H * 0.835, W * 0.76, 8, this._tp / this._tpMax);

    // ── Fight timing bar ───────────────────────────────────────────────────────
    if (this.phase === PHASE.FIGHT_TIMING) {
      this.timingBar.draw(R, W * 0.1, H * 0.70, W * 0.80);
      R.text('Press Z to strike!', W/2, H * 0.68, { size: 16, color: '#fff', align: 'center' });
      if (!this.timingBar.active && this.timingBar.score !== null) {
        R.text(this.timingBar.rating, W/2, H * 0.65, {
          size: 20, bold: true, color: '#ffe000', align: 'center',
        });
      }
    }

    // ── Menus ──────────────────────────────────────────────────────────────────
    this.cmdMenu.draw(R);
    this.actMenu.draw(R);

    // ── Dialog box ────────────────────────────────────────────────────────────
    if (this.dialog) this.dialog.draw(R);

    // ── Speech bubbles ────────────────────────────────────────────────────────
    this.bubbles.forEach(b => b.draw(R));

    // ── Damage pops ───────────────────────────────────────────────────────────
    for (const pop of this.damagePops) {
      const alpha = Math.min(1, pop.timer * 2);
      const dy    = (1.2 - pop.timer) * 30;
      R.setAlpha(alpha);
      R.text(pop.text, pop.x, pop.y - dy, {
        size: 22, bold: true, color: pop.color, align: 'center', shadow: true,
      });
      R.resetAlpha();
    }

    // ── Flash overlay ─────────────────────────────────────────────────────────
    if (this.flashTimer > 0) {
      R.fadeOverlay(this.flashTimer * 3, this.flashColor);
    }

    // ── Intro overlay ─────────────────────────────────────────────────────────
    if (this.phase === PHASE.INTRO) {
      const alpha = Math.min(1, this.introTimer);
      R.fadeOverlay(alpha, '#000');
      R.setAlpha(1 - alpha);
      R.text(this.boss.name, W/2, H * 0.45, {
        size: 36, bold: true, color: '#fff', align: 'center', shadow: true,
      });
      R.resetAlpha();
    }

    // ── Win / Lose overlays ────────────────────────────────────────────────────
    if (this.phase === PHASE.WIN) {
      R.fadeOverlay(0.6, '#000');
      R.text('★ VICTORY ★', W/2, H * 0.4, {
        size: 40, bold: true, color: '#ffe000', align: 'center', shadow: true,
      });
      if (this.resultTimer > 0.5) {
        R.text('[Z] Continue', W/2, H * 0.55, { size: 18, color: '#aaa', align: 'center' });
      }
    }
    if (this.phase === PHASE.LOSE) {
      R.fadeOverlay(0.75, '#200000');
      R.text('GAME OVER', W/2, H * 0.4, {
        size: 42, bold: true, color: '#e03838', align: 'center', shadow: true,
      });
      if (this.resultTimer > 0.5) {
        R.text('[Z] Try Again', W/2, H * 0.55, { size: 18, color: '#aaa', align: 'center' });
      }
    }
  }
}
