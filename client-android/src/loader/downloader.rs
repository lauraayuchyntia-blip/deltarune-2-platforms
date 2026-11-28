use crate::loader::manifest::{
    fetch_remote_manifest, fetch_version_info, LocalIndex, ManifestEntry, RemoteManifest,
    REPO_BASE,
};
use macroquad::prelude::*;
use serde_json;
use std::collections::HashMap;

// ── Android internal storage path helpers ────────────────────────────────────

#[cfg(target_os = "android")]
pub fn internal_data_dir() -> String {
    // NativeActivity exposes getFilesDir() via JNI; macroquad surfaces it
    // through the MACROQUAD_INTERNAL_DATA env var on startup, or we fall back
    // to a known path under /data/data/<package>.
    std::env::var("MACROQUAD_INTERNAL_DATA")
        .unwrap_or_else(|_| "/data/data/com.lauraayuchyntia.deltarune_battle_sim/files".to_string())
}

#[cfg(not(target_os = "android"))]
pub fn internal_data_dir() -> String {
    "./local_cache".to_string()
}

pub fn asset_path(rel_path: &str) -> String {
    format!("{}/{}", internal_data_dir(), rel_path)
}

pub fn index_path() -> String {
    format!("{}/local_index.json", internal_data_dir())
}

// ── SHA-256 (pure-Rust, no_std-compatible) ───────────────────────────────────
// Minimal SHA-256 implementation so we don't need an extra crate.

fn sha256_hex(data: &[u8]) -> String {
    // Rotate right
    macro_rules! rotr {
        ($x:expr, $n:expr) => {
            ($x >> $n) | ($x << (32 - $n))
        };
    }

    let k: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0x00);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i*4], chunk[i*4+1], chunk[i*4+2], chunk[i*4+3]]);
        }
        for i in 16..64 {
            let s0 = rotr!(w[i-15], 7) ^ rotr!(w[i-15], 18) ^ (w[i-15] >> 3);
            let s1 = rotr!(w[i-2], 17) ^ rotr!(w[i-2], 19) ^ (w[i-2] >> 10);
            w[i] = w[i-16].wrapping_add(s0).wrapping_add(w[i-7]).wrapping_add(s1);
        }

        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);

        for i in 0..64 {
            let s1 = rotr!(e, 6) ^ rotr!(e, 11) ^ rotr!(e, 25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(k[i]).wrapping_add(w[i]);
            let s0 = rotr!(a, 2) ^ rotr!(a, 13) ^ rotr!(a, 22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g; g = f; f = e;
            e = d.wrapping_add(temp1);
            d = c; c = b; b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a); h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c); h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e); h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g); h[7] = h[7].wrapping_add(hh);
    }

    h.iter().map(|x| format!("{:08x}", x)).collect()
}

// ── Local index load/save ─────────────────────────────────────────────────────

pub fn load_local_index() -> LocalIndex {
    let path = index_path();
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_local_index(index: &LocalIndex) {
    let path = index_path();
    if let Some(parent) = std::path::Path::new(&path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(index) {
        let _ = std::fs::write(&path, json);
    }
}

// ── File-level download ───────────────────────────────────────────────────────

async fn download_bytes(url: &str) -> Result<Vec<u8>, String> {
    macroquad::file::load_file(url)
        .await
        .map_err(|e| format!("download {url}: {e:?}"))
}

pub async fn download_and_verify(entry: &ManifestEntry) -> Result<Vec<u8>, String> {
    let url = format!("{}/{}", REPO_BASE, entry.path);
    let bytes = download_bytes(&url).await?;

    let got = sha256_hex(&bytes);
    if got != entry.sha256 {
        return Err(format!(
            "SHA256 mismatch for {}: expected {} got {}",
            entry.path, entry.sha256, got
        ));
    }
    Ok(bytes)
}

fn write_asset(rel_path: &str, data: &[u8]) -> Result<(), String> {
    let full = asset_path(rel_path);
    if let Some(parent) = std::path::Path::new(&full).parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    std::fs::write(&full, data).map_err(|e| format!("write {full}: {e}"))
}

// ── UI colours ────────────────────────────────────────────────────────────────

const BG: Color = Color::new(0.07, 0.07, 0.10, 1.0);
const FG: Color = WHITE;
const BAR_BG: Color = Color::new(0.2, 0.2, 0.25, 1.0);
const BAR_FG: Color = Color::new(0.3, 0.8, 0.4, 1.0);
const ACCENT: Color = Color::new(1.0, 0.85, 0.2, 1.0);
const ERR_COL: Color = Color::new(1.0, 0.3, 0.3, 1.0);

fn draw_progress_screen(label: &str, progress: f32, detail: &str) {
    let sw = screen_width();
    let sh = screen_height();
    clear_background(BG);

    // Title
    draw_text(
        "DELTARUNE Battle Sim",
        sw * 0.5 - 180.0,
        sh * 0.3,
        36.0,
        ACCENT,
    );

    // Status label
    draw_text(label, sw * 0.5 - 160.0, sh * 0.45, 24.0, FG);

    // Progress bar
    let bar_w = sw * 0.7;
    let bar_h = 28.0;
    let bar_x = sw * 0.15;
    let bar_y = sh * 0.52;
    draw_rectangle(bar_x, bar_y, bar_w, bar_h, BAR_BG);
    draw_rectangle(bar_x, bar_y, bar_w * progress.clamp(0.0, 1.0), bar_h, BAR_FG);
    draw_rectangle_lines(bar_x, bar_y, bar_w, bar_h, 2.0, FG);

    // Percentage
    let pct_text = format!("{:.0}%", progress * 100.0);
    draw_text(&pct_text, bar_x + bar_w + 12.0, bar_y + 20.0, 22.0, FG);

    // Detail
    draw_text(detail, sw * 0.15, sh * 0.63, 18.0, Color::new(0.7, 0.7, 0.7, 1.0));
}

// ── APK update notification ───────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum UpdateDecision {
    OpenLink(String),
    Skip,
}

pub async fn show_apk_update_prompt(
    current_version: &str,
    remote_version: &str,
    apk_url: &str,
    changelog: &str,
) -> UpdateDecision {
    let sw = screen_width();
    let sh = screen_height();

    loop {
        clear_background(BG);

        draw_text("New Version Available!", sw * 0.5 - 170.0, sh * 0.22, 34.0, ACCENT);
        draw_text(
            &format!("Current: v{}  →  New: v{}", current_version, remote_version),
            sw * 0.15,
            sh * 0.32,
            22.0,
            FG,
        );

        // Changelog (up to 3 lines)
        let lines: Vec<&str> = changelog.lines().take(3).collect();
        for (i, line) in lines.iter().enumerate() {
            draw_text(line, sw * 0.15, sh * 0.4 + i as f32 * 26.0, 20.0, Color::new(0.75, 0.75, 0.75, 1.0));
        }

        // Buttons
        let btn_y = sh * 0.68;
        let btn_w = 220.0;
        let btn_h = 52.0;

        // "Download" button
        let dl_x = sw * 0.5 - btn_w - 20.0;
        draw_rectangle(dl_x, btn_y, btn_w, btn_h, Color::new(0.2, 0.6, 0.3, 1.0));
        draw_text("⬇  Download APK", dl_x + 20.0, btn_y + 33.0, 22.0, WHITE);

        // "Skip" button
        let skip_x = sw * 0.5 + 20.0;
        draw_rectangle(skip_x, btn_y, btn_w, btn_h, Color::new(0.3, 0.3, 0.35, 1.0));
        draw_text("Skip for now", skip_x + 30.0, btn_y + 33.0, 22.0, FG);

        if is_mouse_button_pressed(MouseButton::Left) || touches().len() > 0 {
            let (mx, my) = if touches().len() > 0 {
                let t = &touches()[0];
                (t.position.x, t.position.y)
            } else {
                mouse_position()
            };

            if mx >= dl_x && mx <= dl_x + btn_w && my >= btn_y && my <= btn_y + btn_h {
                return UpdateDecision::OpenLink(apk_url.to_string());
            }
            if mx >= skip_x && mx <= skip_x + btn_w && my >= btn_y && my <= btn_y + btn_h {
                return UpdateDecision::Skip;
            }
        }

        next_frame().await;
    }
}

// ── Download confirm screen ───────────────────────────────────────────────────

pub async fn show_download_confirm(pending_mb: f32, file_count: usize) -> bool {
    let sw = screen_width();
    let sh = screen_height();

    loop {
        clear_background(BG);
        draw_text("Asset Update Required", sw * 0.5 - 180.0, sh * 0.28, 32.0, ACCENT);
        draw_text(
            &format!("{} files  ({:.1} MB)", file_count, pending_mb),
            sw * 0.5 - 100.0,
            sh * 0.40,
            24.0,
            FG,
        );
        draw_text(
            "Download now? (requires internet)",
            sw * 0.5 - 180.0,
            sh * 0.50,
            20.0,
            Color::new(0.75, 0.75, 0.75, 1.0),
        );

        let btn_y = sh * 0.63;
        let btn_w = 200.0;
        let btn_h = 50.0;

        let yes_x = sw * 0.5 - btn_w - 15.0;
        draw_rectangle(yes_x, btn_y, btn_w, btn_h, Color::new(0.2, 0.55, 0.3, 1.0));
        draw_text("Download", yes_x + 40.0, btn_y + 32.0, 22.0, WHITE);

        let no_x = sw * 0.5 + 15.0;
        draw_rectangle(no_x, btn_y, btn_w, btn_h, Color::new(0.35, 0.15, 0.15, 1.0));
        draw_text("Play Offline", no_x + 20.0, btn_y + 32.0, 22.0, WHITE);

        if is_mouse_button_pressed(MouseButton::Left) || touches().len() > 0 {
            let (mx, my) = if touches().len() > 0 {
                let t = &touches()[0];
                (t.position.x, t.position.y)
            } else {
                mouse_position()
            };

            if mx >= yes_x && mx <= yes_x + btn_w && my >= btn_y && my <= btn_y + btn_h {
                return true;
            }
            if mx >= no_x && mx <= no_x + btn_w && my >= btn_y && my <= btn_y + btn_h {
                return false;
            }
        }

        next_frame().await;
    }
}

// ── Main update flow ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum UpdaterResult {
    Ready,                // assets up to date, proceed
    NeedsApkUpdate(String), // APK URL — open in browser
    OfflineMode,          // network unavailable but local assets exist
    FatalError(String),   // no local assets and no network
}

pub async fn run_updater(current_app_version: &str) -> UpdaterResult {
    // ── Step 1: Show splash while fetching version.json ──────────────────
    draw_progress_screen("Checking for updates…", 0.0, VERSION_URL);
    next_frame().await;

    let version_result = fetch_version_info().await;
    let manifest_result = fetch_remote_manifest().await;

    // ── Step 2: Offline fallback if both fail ─────────────────────────────
    if version_result.is_err() && manifest_result.is_err() {
        let local = load_local_index();
        if !local.files.is_empty() {
            draw_progress_screen("Offline mode — using local assets", 1.0, "");
            next_frame().await;
            return UpdaterResult::OfflineMode;
        } else {
            return UpdaterResult::FatalError(
                "No network and no local assets. Connect to internet for first run.".to_string(),
            );
        }
    }

    // ── Step 3: APK update notification ──────────────────────────────────
    if let Ok(ref ver) = version_result {
        if ver.version != current_app_version {
            if let Some(ref apk_url) = ver.apk_url {
                let changelog = ver.changelog.as_deref().unwrap_or("Bug fixes and improvements.");
                let decision = show_apk_update_prompt(
                    current_app_version,
                    &ver.version,
                    apk_url,
                    changelog,
                )
                .await;
                if let UpdateDecision::OpenLink(url) = decision {
                    return UpdaterResult::NeedsApkUpdate(url);
                }
            }
        }
    }

    // ── Step 4: Diff local vs remote manifest ─────────────────────────────
    let remote = match manifest_result {
        Ok(m) => m,
        Err(e) => {
            // manifest fetch failed but version.json worked — offline mode
            let local = load_local_index();
            if !local.files.is_empty() {
                return UpdaterResult::OfflineMode;
            }
            return UpdaterResult::FatalError(format!("manifest fetch failed: {e}"));
        }
    };

    let mut local_index = load_local_index();
    let pending = local_index.missing_or_changed(&remote);

    if pending.is_empty() {
        return UpdaterResult::Ready;
    }

    let pending_bytes: u64 = pending.iter().map(|e| e.size).sum();
    let pending_mb = pending_bytes as f32 / (1024.0 * 1024.0);

    // ── Step 5: Confirm download ──────────────────────────────────────────
    let do_download = show_download_confirm(pending_mb, pending.len()).await;
    if !do_download {
        // Check if we have enough local files to play offline
        if !local_index.files.is_empty() {
            return UpdaterResult::OfflineMode;
        }
        return UpdaterResult::FatalError(
            "Cannot play without required assets. Please download.".to_string(),
        );
    }

    // ── Step 6: Download with progress bar ───────────────────────────────
    let total = pending.len();
    let mut downloaded_bytes: u64 = 0;

    // Clone the list since we need to iterate
    let entries_to_download: Vec<ManifestEntry> = pending.iter().map(|e| (*e).clone()).collect();

    for (i, entry) in entries_to_download.iter().enumerate() {
        let progress = i as f32 / total as f32;
        let detail = format!(
            "({}/{}) {} — {:.1} KB",
            i + 1,
            total,
            &entry.path,
            entry.size as f32 / 1024.0
        );
        draw_progress_screen("Downloading assets…", progress, &detail);
        next_frame().await;

        match download_and_verify(entry).await {
            Ok(bytes) => {
                if let Err(e) = write_asset(&entry.path, &bytes) {
                    // Non-fatal: log and continue
                    eprintln!("write asset failed: {e}");
                    continue;
                }
                downloaded_bytes += entry.size;
                local_index.files.insert(entry.path.clone(), entry.sha256.clone());
            }
            Err(e) => {
                eprintln!("download failed for {}: {e}", entry.path);
                // Continue downloading other files
            }
        }
    }

    // ── Step 7: Save updated index ────────────────────────────────────────
    if let Ok(ref ver) = version_result {
        local_index.version = ver.version.clone();
    }
    save_local_index(&local_index);

    draw_progress_screen(
        &format!("Done! Downloaded {:.1} MB", downloaded_bytes as f32 / (1024.0 * 1024.0)),
        1.0,
        "Starting game…",
    );
    next_frame().await;
    next_frame().await;

    UpdaterResult::Ready
}
