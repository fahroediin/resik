# Resik

Aplikasi gratis dan open source untuk Windows, macOS, dan Linux: melihat apa yang membebani laptop, menemukan apa yang memenuhi SSD, membersihkan cache dengan aman, dan memindai virus (Microsoft Defender di Windows, ClamAV di macOS dan Linux bila sudah terpasang).

Status: dalam pengembangan menuju rilis 1.0.0. Belum ada versi yang bisa diunduh.

## Pengembangan

Kebutuhan:

- Semua OS: Rust (stable) dan Node.js 20+.
- Windows: WebView2 dan Visual Studio Build Tools (MSVC).
- macOS: Xcode Command Line Tools.
- Linux: paket pengembangan WebKitGTK 4.1, lihat `.github/workflows/ci.yml` untuk daftarnya.

```powershell
npm install
npm run tauri dev
```

Tes:

```powershell
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

Dokumen desain dan plan ada di `docs/`.

## Lisensi

MIT. Lihat [LICENSE](LICENSE).
