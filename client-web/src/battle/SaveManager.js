/**
 * SaveManager.js
 * localStorage save/load with JSON compatible with Android SaveData struct.
 * Also provides Export (.json) and Import buttons.
 */

const SAVE_KEY = () => window.DELTARUNE_CONFIG?.SAVE_KEY ?? 'deltarune_save_v1';

/** Default new-game save state (mirrors Rust SaveData struct) */
export function defaultSave() {
  return {
    version:    1,
    slot:       0,
    chapter:    1,
    chapter2_unlocked: false,
    party: [
      { name: 'Kris',   hp: 92,  hp_max: 92,  atk: 10, def: 7,  level: 1, tp: 0,  xp: 0  },
      { name: 'Susie',  hp: 100, hp_max: 100, atk: 14, def: 5,  level: 1, tp: 0,  xp: 0  },
      { name: 'Ralsei', hp: 60,  hp_max: 60,  atk: 5,  def: 10, level: 1, tp: 0,  xp: 0  },
    ],
    inventory:  [],
    gold:       0,
    play_time:  0,
    flags:      {},
    boss_defeated: [],
    pacifist:   true,
    save_name:  'SAVE',
    location:   'Dark World',
    timestamp:  new Date().toISOString(),
  };
}

export class SaveManager {
  constructor() {
    this.slots    = [null, null, null];
    this.current  = 0;
    this._load();
  }

  _load() {
    try {
      const raw = localStorage.getItem(SAVE_KEY());
      if (raw) {
        const data = JSON.parse(raw);
        if (Array.isArray(data)) this.slots = data;
        else this.slots = [data, null, null]; // legacy single-slot
      }
    } catch {}
  }

  _persist() {
    try { localStorage.setItem(SAVE_KEY(), JSON.stringify(this.slots)); } catch {}
  }

  /** Save current state to a slot */
  save(slotIndex, state) {
    const save = {
      ...state,
      timestamp: new Date().toISOString(),
      slot: slotIndex,
    };
    this.slots[slotIndex] = save;
    this.current = slotIndex;
    this._persist();
    return save;
  }

  /** Load a slot; returns save object or null */
  load(slotIndex) {
    return this.slots[slotIndex] ?? null;
  }

  /** Delete a slot */
  delete(slotIndex) {
    this.slots[slotIndex] = null;
    this._persist();
  }

  /** Export save as downloadable JSON */
  exportJSON(slotIndex = this.current) {
    const save = this.slots[slotIndex];
    if (!save) return;
    const blob = new Blob([JSON.stringify(save, null, 2)], { type: 'application/json' });
    const url  = URL.createObjectURL(blob);
    const a    = document.createElement('a');
    a.href     = url;
    a.download = `deltarune_save_slot${slotIndex + 1}.json`;
    document.body.appendChild(a);
    a.click();
    setTimeout(() => { URL.revokeObjectURL(url); a.remove(); }, 1000);
  }

  /** Import save from JSON file (returns Promise<save|null>) */
  importJSON() {
    return new Promise(resolve => {
      const input = document.createElement('input');
      input.type  = 'file';
      input.accept = '.json';
      input.onchange = async e => {
        const file = e.target.files[0];
        if (!file) { resolve(null); return; }
        try {
          const text = await file.text();
          const save = JSON.parse(text);
          if (save && save.version && save.party) {
            const slot = save.slot ?? 0;
            this.slots[slot] = save;
            this._persist();
            resolve(save);
          } else resolve(null);
        } catch { resolve(null); }
        input.remove();
      };
      document.body.appendChild(input);
      input.click();
    });
  }

  /** Get save slot metadata for display */
  slotSummary(i) {
    const s = this.slots[i];
    if (!s) return null;
    const pt = Math.floor((s.play_time ?? 0) / 60);
    return {
      slot:      i,
      name:      s.save_name ?? `SAVE ${i+1}`,
      location:  s.location ?? '—',
      chapter:   s.chapter ?? 1,
      level:     s.party?.[0]?.level ?? 1,
      play_time: `${String(Math.floor(pt/60)).padStart(2,'0')}:${String(pt%60).padStart(2,'0')}`,
      timestamp: s.timestamp,
    };
  }

  get hasAnySave() { return this.slots.some(s => s !== null); }
}
