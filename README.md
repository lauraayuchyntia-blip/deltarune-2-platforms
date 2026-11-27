# Deltarune Battle Simulator / Boss Rush

Rekonstruksi bagian battle/fight + dialog pertarungan dari Deltarune — tanpa overworld.

## Platform
| Platform | Status |
|----------|--------|
| Android (APK) | 🚧 Build via GitHub Actions |
| Web (HTML5) | 🚧 GitHub Pages |

## Struktur
Lihat [STRUCTURE.md](STRUCTURE.md) untuk dokumentasi lengkap.

## CI/CD
4 job pipeline otomatis:
1. Generate manifest aset (SHA256 + size)
2. Build APK (Rust + Macroquad + Android NDK r25c)
3. GitHub Release + inject APK URL
4. Deploy web ke GitHub Pages

## Aset
Semua aset diakses via GitHub Raw URL — tidak dibundle ke dalam APK.
APK target size: **< 5 MB**
