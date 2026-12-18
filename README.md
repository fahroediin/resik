# Resik

Aplikasi Windows gratis dan open source untuk melihat apa yang membebani laptop, menemukan apa yang memenuhi SSD, membersihkan cache dengan aman, dan memindai virus memakai mesin Microsoft Defender.

Status: dalam pengembangan menuju rilis 1.0.0.

## Pengembangan

Kebutuhan: Rust (stable, MSVC), Node.js 20+, WebView2.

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
