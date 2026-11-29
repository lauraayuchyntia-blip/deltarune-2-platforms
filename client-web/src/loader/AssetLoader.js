/**
 * AssetLoader.js
 * IndexedDB wrapper for caching game assets (images, audio, JSON).
 * Provides get/store/delete for binary blobs and JSON.
 */

// Lazy getter so config.js is definitely loaded first
const CFG = () => window.DELTARUNE_CONFIG ?? {};

export class AssetLoader {
  constructor() {
    this.db = null;
  }

  // ── Open / init IDB ─────────────────────────────────────────────────────────
  init() {
    return new Promise((resolve, reject) => {
      const req = indexedDB.open(CFG().IDB_NAME ?? 'deltarune_assets', CFG().IDB_VERSION ?? 1);

      req.onupgradeneeded = (e) => {
        const db = e.target.result;
        const store = CFG().IDB_STORE ?? 'files';
        if (!db.objectStoreNames.contains(store)) {
          db.createObjectStore(store, { keyPath: 'path' });
        }
        // Metadata store
        if (!db.objectStoreNames.contains('meta')) {
          db.createObjectStore('meta', { keyPath: 'path' });
        }
      };

      req.onsuccess = (e) => { this.db = e.target.result; resolve(); };
      req.onerror   = (e) => reject(e.target.error);
    });
  }

  // ── Store raw binary + metadata ─────────────────────────────────────────────
  storeAsset(path, arrayBuffer, meta) {
    return new Promise((resolve, reject) => {
      const store = CFG().IDB_STORE ?? 'files';
      const tx = this.db.transaction([store, 'meta'], 'readwrite');
      tx.objectStore(store).put({ path, data: arrayBuffer });
      tx.objectStore('meta').put({ path, ...meta });
      tx.oncomplete = () => resolve();
      tx.onerror    = (e) => reject(e.target.error);
    });
  }

  // ── Get raw ArrayBuffer ─────────────────────────────────────────────────────
  getAsset(path) {
    return new Promise((resolve, reject) => {
      const store = CFG().IDB_STORE ?? 'files';
      const tx  = this.db.transaction([store], 'readonly');
      const req = tx.objectStore(store).get(path);
      req.onsuccess = (e) => resolve(e.target.result ? e.target.result.data : null);
      req.onerror   = (e) => reject(e.target.error);
    });
  }

  // ── Get metadata record ─────────────────────────────────────────────────────
  getMetadata(path) {
    return new Promise((resolve, reject) => {
      const tx  = this.db.transaction(['meta'], 'readonly');
      const req = tx.objectStore('meta').get(path);
      req.onsuccess = (e) => resolve(e.target.result || null);
      req.onerror   = (e) => reject(e.target.error);
    });
  }

  // ── Load as object URL (images, audio) ──────────────────────────────────────
  async getObjectURL(path) {
    const buf = await this.getAsset(path);
    if (!buf) return null;
    const meta = await this.getMetadata(path);
    const mime = meta ? meta.content_type : 'application/octet-stream';
    const blob = new Blob([buf], { type: mime });
    return URL.createObjectURL(blob);
  }

  // ── Load as parsed JSON ──────────────────────────────────────────────────────
  async getJSON(path) {
    const buf = await this.getAsset(path);
    if (!buf) return null;
    const text = new TextDecoder().decode(buf);
    try { return JSON.parse(text); } catch { return null; }
  }

  // ── Load HTMLImageElement from cache (or fallback URL) ──────────────────────
  async loadImage(path, fallbackUrl = null) {
    return new Promise(async (resolve) => {
      let src = await this.getObjectURL(path);
      if (!src && fallbackUrl) src = fallbackUrl;
      if (!src) { resolve(null); return; }
      const img = new Image();
      img.onload  = () => resolve(img);
      img.onerror = () => resolve(null);
      img.src = src;
    });
  }

  // ── Load AudioBuffer from cache ──────────────────────────────────────────────
  async loadAudioBuffer(path, audioCtx) {
    const buf = await this.getAsset(path);
    if (!buf) return null;
    try {
      return await audioCtx.decodeAudioData(buf.slice(0));
    } catch (e) {
      console.warn('Audio decode failed:', path, e);
      return null;
    }
  }

  // ── Convenience: load all JSON data files ───────────────────────────────────
  async loadAllJSON() {
    const paths = [
      'data/chapters/chapter1.json',
      'data/chapters/chapter2.json',
      'data/bosses/rudinn_hathy.json',
      'data/bosses/lancer_susie.json',
      'data/bosses/chaos_king.json',
      'data/bosses/jevil.json',
      'data/bosses/berdly.json',
      'data/bosses/queen.json',
      'data/bosses/spamton_neo.json',
      'data/party.json',
      'data/items.json',
    ];

    const result = {};
    for (const p of paths) {
      const data = await this.getJSON(p);
      if (data) result[p] = data;
      else {
        // Try fetching directly (first run before download, or dev mode)
        try {
          const r = await fetch(CFG.ASSETS_BASE_URL + p);
          if (r.ok) {
            const j = await r.json();
            result[p] = j;
          }
        } catch {}
      }
    }
    return result;
  }
}
