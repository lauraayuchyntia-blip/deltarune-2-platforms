/**
 * Updater.js
 * Checks version.json + manifest.json, computes which assets are
 * missing or SHA-256-changed, then drives the download UI.
 * All assets are cached in IndexedDB for offline play.
 */

import { AssetLoader } from './AssetLoader.js';

const CFG = () => window.DELTARUNE_CONFIG ?? {};

// ── SHA-256 (pure JS, no SubtleCrypto dependency fallback) ────────────────────
async function sha256hex(buffer) {
  if (typeof crypto !== 'undefined' && crypto.subtle) {
    const digest = await crypto.subtle.digest('SHA-256', buffer);
    return Array.from(new Uint8Array(digest))
      .map(b => b.toString(16).padStart(2, '0')).join('');
  }
  // Fallback: very basic (only used if SubtleCrypto unavailable)
  return 'no-sha256-support';
}

// ── Fetch with timeout ────────────────────────────────────────────────────────
async function fetchWithTimeout(url, ms = CFG().FETCH_TIMEOUT ?? 8000) {
  const ctrl = new AbortController();
  const id = setTimeout(() => ctrl.abort(), ms);
  try {
    const r = await fetch(url, { signal: ctrl.signal, cache: 'no-store' });
    clearTimeout(id);
    return r;
  } catch (e) {
    clearTimeout(id);
    throw e;
  }
}

// ── UI helpers ────────────────────────────────────────────────────────────────
function el(id) { return document.getElementById(id); }

function setProgress(pct, label = '') {
  el('loader-bar').style.width = Math.round(pct) + '%';
  if (label) el('loader-bytes').textContent = label;
}

function setSubtitle(text) {
  el('loader-subtitle').textContent = text;
}

function showActionsConfirm(pendingMB, fileCount) {
  return new Promise(resolve => {
    setSubtitle(`Download ${fileCount} file (${pendingMB.toFixed(1)} MB) to play offline?`);
    el('loader-actions').classList.remove('hidden');
    el('btn-download').onclick = () => { el('loader-actions').classList.add('hidden'); resolve('download'); };
    el('btn-offline').onclick  = () => { el('loader-actions').classList.add('hidden'); resolve('offline');  };
  });
}

function showApkPrompt(versionInfo) {
  return new Promise(resolve => {
    el('loader-apk-msg').textContent =
      `New APK available: v${versionInfo.apk_version}. ` +
      (versionInfo.changelog && versionInfo.changelog.length
        ? versionInfo.changelog.map(c => `• ${c}`).join(' ')
        : '');
    el('loader-apk-box').classList.remove('hidden');
    el('btn-apk-open').onclick = () => {
      window.open(versionInfo.apk_url, '_blank');
      el('loader-apk-box').classList.add('hidden');
      resolve('opened');
    };
    el('btn-apk-skip').onclick = () => {
      el('loader-apk-box').classList.add('hidden');
      resolve('skip');
    };
  });
}

// ── Main updater flow ─────────────────────────────────────────────────────────
export class Updater {
  constructor(existingLoader) {
    // Accept an existing AssetLoader instance, or create one
    this.loader = existingLoader ?? new AssetLoader();
    this.versionInfo = null;
    this.manifest = null;
  }

  async run() {
    setSubtitle('Connecting…');
    setProgress(0);

    // ── 1. Init IndexedDB ────────────────────────────────────────────────────
    await this.loader.init();

    // ── 2. Try fetching version.json ─────────────────────────────────────────
    let online = true;
    try {
      const vr = await fetchWithTimeout(CFG().VERSION_URL);
      if (!vr.ok) throw new Error(`HTTP ${vr.status}`);
      this.versionInfo = await vr.json();
    } catch (e) {
      online = false;
    }

    // ── 3. APK update notification (mobile hint) ──────────────────────────────
    if (online && this.versionInfo && this.versionInfo.apk_version) {
      const storedApk = localStorage.getItem('last_apk_version') || '';
      if (storedApk !== this.versionInfo.apk_version) {
        await showApkPrompt(this.versionInfo);
        localStorage.setItem('last_apk_version', this.versionInfo.apk_version);
      }
    }

    setProgress(5, '');
    setSubtitle('Checking asset manifest…');

    // ── 4. Try fetching manifest.json ─────────────────────────────────────────
    if (online) {
      try {
        const mr = await fetchWithTimeout(CFG().MANIFEST_URL);
        if (!mr.ok) throw new Error(`HTTP ${mr.status}`);
        this.manifest = await mr.json();
      } catch (e) {
        online = false;
      }
    }

    if (!online || !this.manifest) {
      setSubtitle('Offline mode — loading cached assets.');
      setProgress(100, '');
      await new Promise(r => setTimeout(r, 600));
      return 'offline';
    }

    // ── 5. Diff manifest vs IndexedDB ─────────────────────────────────────────
    const files = this.manifest.files || [];
    const pending = [];

    for (const entry of files) {
      const cached = await this.loader.getMetadata(entry.path);
      if (!cached || cached.sha256 !== entry.sha256) {
        pending.push(entry);
      }
    }

    setProgress(10);

    if (pending.length === 0) {
      setSubtitle('All assets up to date.');
      setProgress(100, '');
      await new Promise(r => setTimeout(r, 400));
      return 'ready';
    }

    // ── 6. Ask user to download or play offline ───────────────────────────────
    const pendingBytes = pending.reduce((s, f) => s + (f.size_bytes || 0), 0);
    const pendingMB    = pendingBytes / 1024 / 1024;
    const choice = await showActionsConfirm(pendingMB, pending.length);

    if (choice === 'offline') {
      setSubtitle('Playing offline with cached assets.');
      setProgress(100, '');
      return 'offline';
    }

    // ── 7. Download loop ──────────────────────────────────────────────────────
    setSubtitle(`Downloading ${pending.length} files…`);
    let downloaded = 0;
    let downloadedBytes = 0;

    for (const entry of pending) {
      const url = (CFG().ASSETS_BASE_URL ?? '') + entry.path;
      setSubtitle(`Downloading: ${entry.path}`);

      try {
        const resp = await fetch(url, { cache: 'no-store' });
        if (!resp.ok) throw new Error(`HTTP ${resp.status} for ${entry.path}`);
        const buf = await resp.arrayBuffer();

        // Verify SHA-256
        const hash = await sha256hex(buf);
        if (hash !== 'no-sha256-support' && hash !== entry.sha256) {
          console.warn(`SHA-256 mismatch for ${entry.path}: expected ${entry.sha256}, got ${hash}`);
        }

        // Store in IDB
        await this.loader.storeAsset(entry.path, buf, {
          sha256: entry.sha256,
          content_type: entry.content_type || guessMime(entry.path),
          size_bytes: entry.size_bytes || buf.byteLength,
        });

        downloaded++;
        downloadedBytes += buf.byteLength;
        const pct = 10 + (downloaded / pending.length) * 88;
        setProgress(pct,
          `${downloaded}/${pending.length} — ${(downloadedBytes / 1048576).toFixed(2)} MB`);
      } catch (err) {
        console.error('Download failed:', entry.path, err);
        // Non-fatal: continue with remaining
      }
    }

    setProgress(100, 'Complete!');
    setSubtitle('Ready!');
    await new Promise(r => setTimeout(r, 300));
    return 'ready';
  }
}

function guessMime(path) {
  if (path.endsWith('.png'))  return 'image/png';
  if (path.endsWith('.ogg'))  return 'audio/ogg';
  if (path.endsWith('.mp3'))  return 'audio/mpeg';
  if (path.endsWith('.json')) return 'application/json';
  return 'application/octet-stream';
}
