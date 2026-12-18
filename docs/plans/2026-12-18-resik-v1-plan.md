# Resik 1.0.0 - Plan

Penulis: Fahrudin
Tanggal: 18-12-2026
Revisi: 2 (tiga OS)
Acuan: `docs/specs/2026-12-18-resik-v1-design.md` revisi 2

Plan ini tingkat fitur. Setiap tahap: TDD untuk logika Rust (tes gagal dulu, lalu kode minimal, lalu semua tes hijau), commit kecil berbahasa Inggris, lalu berhenti untuk verifikasi sebelum tahap berikutnya. Bagian yang butuh OS nyata (UAC, dialog admin, Defender, ClamAV, penjadwal, webview) diverifikasi manual dan disebut terang-terangan.

Aturan lintas platform di setiap tahap:
- Logika inti ditulis sekali; yang khusus OS masuk `platform/` di balik trait.
- Setiap fitur selesai bila implementasi Windows, Linux, dan macOS ada. Bila suatu OS tidak punya kemampuannya, `capabilities()` melaporkannya dan UI menjelaskan.
- Tes yang menyentuh perilaku OS ditandai `#[cfg(target_os = ...)]` dan berjalan di CI OS tersebut.
- Uji manual: Windows di laptop pengembang; Linux di Ubuntu WSL; macOS hanya CI.

Urutan sengaja menaruh bagian paling berisiko (penjaga penghapusan) sebelum UI.

## Gerbang izin (selalu ditanyakan dulu)

| Aksi | Tahap |
|---|---|
| Memasang Rust (sudah, Tahap 0) | 0 |
| Memasang Ubuntu di WSL, mengaktifkan systemd di WSL, memasang paket build Tauri dan ClamAV di dalamnya | 1 |
| Membuat repo GitHub publik `fahroediin/resik` dan push (dibutuhkan agar CI tiga OS bisa jalan) | 2 |
| Menerbitkan GitHub Release 1.0.0 | 13 |
| Pull request manifest ke `microsoft/winget-pkgs` | 13 |
| Mengirim installer ke portal analisis malware Microsoft dan VirusTotal | 12-13 |

## Tahap 0 - Persiapan (selesai, commit d705c4c)

Prototipe dipindah, Rust terpasang, kerangka Tauri 2 + React + TS, lisensi, CI satu OS, token warna, `formatSize` dengan 5 tes.

## Tahap 1 - Fondasi Rust dan lapisan platform

- `cli`: mode jendela, `--job <nama>`, `--elevated <aksi> --id <uuid> [--user-data <path>]`; allowlist job dan aksi.
- `paths`: lokasi pengaturan, data, log, ipc per OS (desain 6.8).
- `settings` (tulis atomik, `.bak` bila rusak) dan `log` (JSON Lines, rotasi 30 hari hanya pada nama yang cocok).
- `platform/`: definisi trait dan kerangka tiga implementasi; `capabilities()`.
- `Elevation` tiga OS: UAC (`ShellExecuteExW runas`), macOS (`osascript ... with administrator privileges`), Linux (`pkexec`); validasi `--id` dan `--user-data`; pembatalan menjadi status "dibatalkan".
- Job `noop` dan `elevation-check` (menjalankan aksi `noop` lewat jalur admin) untuk uji manual.
- Tes: T-05, T-07 (kerangka), T-08, settings, paths, parsing CLI.
- Gerbang izin: pasang Ubuntu di WSL + paket build Tauri (webkit2gtk-4.1, dll.).
- Manual Windows: `resik --job noop` tanpa jendela; `--job elevation-check` memunculkan UAC; tolak UAC -> "dibatalkan".
- Manual Linux (WSL): build dan jalankan `--job noop`; `--job elevation-check` dengan pkexec, atau catat tidak tersedia.

## Tahap 2 - CI tiga OS

- Matriks GitHub Actions `windows-latest`, `macos-latest`, `ubuntu-22.04`: `npm test`, `cargo test`, `tauri build`, unggah artefak.
- Smoke test C-02: mode uji yang menulis `capabilities()` lalu keluar, dijalankan di ketiga runner.
- Gerbang izin: buat repo publik dan push. Sebelum itu, README memuat status "dalam pengembangan".
- Selesai bila: ketiga job hijau.

## Tahap 3 - Inti pembersih dan penjaga keamanan

- Daftar target data-driven per OS (desain 6.4), penjaga 7.3 per OS, pengukuran, pembersihan isi folder, subfolder kosong, file terkunci dilewati, target perintah resmi dengan argumen tetap.
- Tes: T-01 per OS, T-02 (junction di Windows, symlink di macOS/Linux), T-03, T-04.
- Manual Linux: tes integrasi di folder uji WSL.

## Tahap 4 - Analisis disk

- Jalan paralel, tidak menyeberang mount, tidak mengikuti symlink, aturan target default per OS (desain 6.3), file besar dengan label, node_modules, progres, pembatalan, `last-scan.json`.
- Tes: T-06 per OS.
- Manual: benchmark C: di laptop Fahrudin (di bawah 2 menit); analisis `/` di WSL.

## Tahap 5 - Kerangka UI, Ringkasan, dan anggaran RAM

- Token, tema ikut sistem, font sistem per OS, `--ctl`, fokus; navigasi kiri; pintasan Ctrl/Cmd; i18n ID/EN; komponen dasar dan semua keadaan layar (termasuk "tidak tersedia di OS ini"); Donasi.
- Ringkasan: `monitor`, event yang berhenti saat jendela tersembunyi, grafik SVG, kesehatan SSD per OS, kartu pembersih dan status virus.
- Ukur RAM build release di Windows dan Linux; putuskan bersama Fahrudin soal akselerasi GPU WebView2 dan angka anggaran final; catat di desain.
- Manual: M-02, M-03; screenshot dan pengukuran tata letak di Windows dan WSLg.

## Tahap 6 - Proses dan aplikasi startup

- Tabel proses, kelompok, cari, akhiri dengan konfirmasi, daftar terkunci per OS, jalur "Coba sebagai admin".
- Startup: Windows (saklar `StartupApproved`), Linux (saklar `Hidden=true` di salinan pengguna), macOS (daftar + tombol ke Login Items).
- Tes: daftar terkunci per OS; baca/tulis `StartupApproved` pada kunci uji (Windows); salinan `.desktop` dengan `Hidden=true` (Linux).
- Manual: M-04; nonaktifkan satu app startup di Windows dan satu di WSL.

## Tahap 7 - Halaman Analisis Disk

- UI sesuai desain 6.3, termasuk analisis lengkap sebagai admin (Windows/Linux) dan panduan Full Disk Access (macOS). Tidak ada tombol hapus.
- Manual: M-01 lengkap; analisis di WSL.

## Tahap 8 - Halaman Pembersih

- UI sesuai desain 6.4, target per OS, pilih semua tanpa Trash/Recycle Bin, konfirmasi, hasil, log, target admin lewat `--elevated`.
- Manual: M-05, M-08; L-02.

## Tahap 9 - Pindai Virus

- `VirusScanner`: Defender (WMI + `MpCmdRun.exe`) di Windows; `clamav` (deteksi `clamscan`/`clamdscan`, `freshclam`, pindai folder, batal, riwayat di log Resik) di macOS/Linux; panduan pasang bila ClamAV tidak ada.
- Gerbang izin: memasang ClamAV di WSL untuk uji.
- Manual: M-06 (EICAR di Windows); L-03.

## Tahap 10 - Optimasi

- Windows: TRIM, DISM, hibernasi, restore point. Linux: fstrim, status `fstrim.timer`, info swap. macOS: informasi TRIM dan snapshot lokal.
- Manual: setiap aksi Windows sekali; fstrim di WSL (atau catat tidak berlaku di WSL).

## Tahap 11 - Jadwal dan notifikasi

- `Scheduler`: Task Scheduler, LaunchAgent, systemd user timer; `--job clean` dan `--job scan`; notifikasi tanpa webview; tombol "Hapus jadwal dan data Resik".
- Manual: M-07; L-04.

## Tahap 12 - Paket dan CI rilis

- Windows: NSIS per-pengguna, bootstrapper WebView2, uninstaller menghapus tugas `\Resik\*`.
- macOS: `.dmg` universal, ad-hoc signed, tanpa notarisasi.
- Linux: AppImage, `.deb`, `.rpm` dari `ubuntu-22.04`.
- Workflow rilis: build tiga OS, SHA256, unggah artefak ke draft release.
- Manual: M-09; L-01; M-10 (gerbang izin untuk unggah ke VirusTotal).

## Tahap 13 - Audit dan rilis 1.0.0

- Audit UI dengan daftar periksa UX (tata letak, kontras, fokus, gerak); perbaiki temuan; ukur ulang tata letak (desain 9.6).
- README dua bahasa: fitur per OS, cara pasang dan buka per OS (SmartScreen, Gatekeeper, AppImage), uninstall, "Code signing policy", privasi, label macOS "belum diuji manual".
- Jalankan ulang M-01..M-10 dan L-01..L-05; C-01, C-02 di CI.
- Gerbang izin: terbitkan GitHub Release 1.0.0, kirim ke portal analisis Microsoft, PR manifest winget.
- Setelah ada pengguna: daftar SignPath Foundation dan cari penguji macOS (di luar plan ini).

## Titik berhenti untuk review

Setelah setiap tahap, laporan memuat: yang selesai, hasil tes per OS (jumlah lulus), yang belum bisa dites otomatis, dan langkah verifikasi manual. Tahap berikutnya dimulai setelah Fahrudin bilang lanjut.
