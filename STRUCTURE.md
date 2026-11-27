# Deltarune Battle Simulator — Struktur Repositori

Repositori ini berisi **hanya bagian battle/fight + dialog pertarungan** dari Deltarune,
tidak ada overworld. Semua aset disimpan di folder `assets/` dan diakses via GitHub Raw URL.

---

## 📁 Struktur Folder

```
deltarune-battle-sim/
├── assets/                        # Pusat aset tunggal (GitHub Raw URL)
│   ├── data/
│   │   └── bosses/                # Data JSON per boss
│   │       ├── jevil.json         # Schema boss Jevil (Chapter 1)
│   │       ├── king.json
│   │       ├── lancer.json
│   │       ├── rouxls.json
│   │       ├── spamton.json       # Chapter 2
│   │       ├── queen.json
│   │       ├── berdly.json
│   │       └── ...
│   ├── audio/
│   │   ├── music/                 # File .ogg musik pertarungan
│   │   │   ├── battle.ogg
│   │   │   ├── lancerfight.ogg
│   │   │   ├── kingboss.ogg
│   │   │   ├── spamton_battle.ogg
│   │   │   ├── queen_boss.ogg
│   │   │   └── ...
│   │   └── sfx/                   # Sound effects
│   ├── sprites/
│   │   ├── bosses/                # Sprite PNG per boss
│   │   ├── ui/                    # UI elements (battle box, HP bar, dll)
│   │   └── bullets/               # Bullet pattern sprites
│   ├── manifest.json              # Auto-generated: SHA256 + size semua aset
│   └── version.json               # Versi manifest + APK download URL
│
├── client-android/                # Klien native Android (Rust + Macroquad)
│   ├── Cargo.toml
│   ├── Cargo.lock
│   ├── src/
│   │   ├── main.rs
│   │   ├── battle/
│   │   │   ├── mod.rs
│   │   │   ├── engine.rs          # Battle state machine
│   │   │   ├── boss.rs            # Boss loader dari JSON
│   │   │   ├── bullets.rs         # Bullet pattern renderer
│   │   │   └── dialog.rs          # Battle dialog renderer
│   │   ├── assets/
│   │   │   ├── loader.rs          # Download aset dari GitHub Raw
│   │   │   └── manifest.rs        # Parse manifest.json
│   │   └── ui/
│   │       ├── battle_box.rs      # Kotak battle (area gerak player)
│   │       └── hud.rs             # HP bar, ACT menu, dll
│   └── android/
│       ├── AndroidManifest.xml
│       └── res/
│
├── client-web/                    # Klien web (HTML5 Canvas + pure JS)
│   ├── index.html
│   ├── src/
│   │   ├── main.js
│   │   ├── battle/
│   │   │   ├── engine.js
│   │   │   ├── boss.js
│   │   │   ├── bullets.js
│   │   │   └── dialog.js
│   │   ├── assets/
│   │   │   └── loader.js          # Fetch dari GitHub Raw URL
│   │   └── ui/
│   │       ├── battleBox.js
│   │       └── hud.js
│   └── public/
│       └── favicon.ico
│
├── tools/
│   └── generate_manifest.py       # Scan assets/, generate manifest.json + version.json
│
└── .github/
    └── workflows/
        └── deploy.yml             # 4-job CI/CD pipeline
```

---

## 🌐 URL Konvensi Aset (GitHub Raw)

Semua aset diakses via URL GitHub Raw berikut:

```
https://raw.githubusercontent.com/lauraayuchyntia-blip/deltarune-battle-sim/main/assets/{path}
```

Contoh:
- Musik: `https://raw.githubusercontent.com/.../assets/audio/music/battle.ogg`
- Boss data: `https://raw.githubusercontent.com/.../assets/data/bosses/jevil.json`
- Manifest: `https://raw.githubusercontent.com/.../assets/manifest.json`
- Version: `https://raw.githubusercontent.com/.../assets/version.json`

---

## 🗄️ Schema Boss JSON

Setiap file boss JSON mengikuti schema lengkap dengan field:

| Field | Deskripsi |
|-------|-----------|
| `meta` | Nama, chapter, difficulty |
| `stats` | HP, DEF, ATK, gold, XP |
| `assets` | Path sprite, musik |
| `cutscene_intro` | Dialog sebelum battle dimulai |
| `cutscene_defeat` | Dialog saat boss dikalahkan |
| `act_menu` | List opsi ACT yang tersedia |
| `battle_dialogs` | Dialog random saat giliran player |
| `narrative_boxes` | Narasi (kotak kuning bawah layar) |
| `attack_phases` | Fase serangan (tiap fase = set bullet patterns) |
| `bullet_patterns` | Detail setiap pola peluru |

Lihat `assets/data/bosses/jevil.json` untuk contoh lengkap.

---

## 🔄 CI/CD Pipeline (4 Jobs)

```
Job 1: generate-manifest
  └─► Jalankan tools/generate_manifest.py
      Commit manifest.json + version.json ke repo

Job 2: build-apk (needs: generate-manifest)
  └─► Setup Android NDK r25c + Rust + cargo-apk
      Build APK dari client-android/
      Upload APK ke GitHub Release artifact

Job 3: release (needs: build-apk)
  └─► Buat GitHub Release
      Upload APK sebagai release asset
      Inject APK download URL ke version.json
      Commit version.json yang sudah ada URL-nya

Job 4: deploy-web (needs: generate-manifest)
  └─► Deploy client-web/ ke GitHub Pages
```

---

## 📱 Target Platform

| Platform | Client | Engine | Build |
|----------|--------|--------|-------|
| Android | `client-android/` | Rust + Macroquad | cargo-apk + NDK r25c |
| Web | `client-web/` | HTML5 Canvas + JS | Static, langsung deploy |
| iOS | — | Belum didukung | — |

APK target: **< 5 MB** (aset diunduh on-demand dari GitHub Raw, tidak dibundle)

---

## ⚡ Cara Kerja Battle Engine

1. Load `manifest.json` → verifikasi SHA256 semua aset
2. Load boss JSON dari `assets/data/bosses/{boss_id}.json`
3. Tampilkan `cutscene_intro` → masuk battle loop
4. Battle loop:
   - **Player turn**: tampilkan `act_menu`, pilihan FIGHT/ACT/ITEM/SPARE
   - **Boss turn**: jalankan `attack_phases[current_phase].bullet_patterns`
   - Tampilkan `battle_dialogs` random saat giliran player
   - Tampilkan `narrative_boxes` sesuai kondisi
5. Jika HP boss = 0 → tampilkan `cutscene_defeat` → selesai
