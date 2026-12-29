# Resik 1.0.0 - Dokumen Desain

Penulis: Fahrudin
Tanggal: 18-12-2026
Revisi: 2 (tiga OS: Windows, macOS, Linux)
Status: draf, menunggu persetujuan

## 1. Maksud dan alasan

SSD laptop pembuat aplikasi ini penuh (428 GB dari 475 GB) tanpa tahu penyebabnya. Aplikasi pembersih yang ada (CCleaner dan sejenisnya) berat, menyimpan proses di latar belakang, menawarkan fitur berisiko seperti registry cleaner, dan sebagian menyelipkan iklan atau upsell.

Resik adalah aplikasi desktop gratis dan open source untuk komunitas, berjalan di Windows, macOS, dan Linux. Resik menjawab tiga pertanyaan pengguna:

1. Apa yang sedang membebani komputer saya sekarang? (proses, RAM, CPU, disk)
2. Apa yang memenuhi disk saya, dan mana yang aman dibuang?
3. Apakah komputer saya bersih dari virus?

Resik tidak membuat mesin antivirus sendiri. Pemindaian memakai mesin yang sudah ada di sistem: Microsoft Defender di Windows, dan ClamAV di macOS atau Linux bila pengguna sudah memasangnya.

Versi ini adalah rilis pertama, **1.0.0**, untuk ketiga OS sekaligus. Tidak ada sebutan "v2" atau "upgrade" di mana pun. Skrip PowerShell `resik.ps1` hanyalah prototipe internal di luar repo ini; logika pengamannya menjadi acuan, skripnya tidak dirilis.

## 2. Pengguna

- Pengguna Windows 10/11 biasa di komunitas Indonesia yang laptopnya penuh atau lambat. Tidak paham terminal.
- Pengguna macOS yang disk-nya penuh oleh cache, Xcode, atau Docker.
- Pengguna Linux desktop (Ubuntu, Fedora, Debian, Mint) yang ingin satu aplikasi grafis untuk monitor dan bersih-bersih.
- Developer di ketiga OS yang disk-nya dipenuhi node_modules, Docker, cache npm/pip/Gradle.

## 3. Tujuan, bukan tujuan, anti-tujuan

**Tujuan**
- Pengguna menemukan penyebab disk penuh dalam satu kali analisis, di bawah 2 menit untuk sekitar 400 GB data.
- Pembersihan sekali klik untuk cache dan file sementara, dengan ukuran terlihat sebelum menghapus.
- Bersih dan pindai virus otomatis terjadwal tanpa aplikasi harus terbuka.
- Satu kode untuk tiga OS; bagian khusus OS terkumpul di satu lapisan platform.
- Ringan: lihat bagian 5.

**Bukan tujuan 1.0.0**
- Mesin antivirus sendiri atau perlindungan real-time sendiri.
- Memasang ClamAV atau perangkat lain secara otomatis.
- Registry cleaner, "RAM booster", updater driver, defrag manual, pembersih "sistem" macOS (`/System`, `/private/var` di luar cache pengguna).
- Mengubah layanan sistem, telemetry, atau pengaturan privasi.
- Microsoft Store, Mac App Store, Flathub, Snap, Homebrew.
- Notarisasi macOS dan code signing berbayar (diputuskan Fahrudin: rilis tanpa notarisasi).
- Windows ARM, Linux ARM.

**Anti-tujuan (gagal walau berfungsi)**
- Menghapus satu saja file milik pengguna: dokumen, unduhan, proyek, foto, file di balik symlink/junction. Sejak 1.1.0, Analisis Disk boleh memindahkan item yang dipilih dan dikonfirmasi pengguna ke Recycle Bin atau Trash, tidak pernah menghapus permanen (lihat `2026-12-21-move-to-trash-design.md`). Hapus permanen hanya untuk satu item yang sudah ada di Recycle Bin atau Trash, dipilih dan dikonfirmasi pengguna (lihat `2026-12-29-recycle-bin-design.md`).
- Proses Resik tetap berjalan di latar belakang saat jendela ditutup.
- Antivirus menandai Resik sebagai malware karena pola yang mencurigakan.
- Menjanjikan pemindaian virus di OS yang tidak punya mesinnya.
- Tampilan yang terlihat seperti template AI (lihat bagian 9.2).
- Iklan, upsell, atau pengumpulan data pengguna.

## 4. Pendekatan

### 4.1 Teknologi

| Pendekatan | Untung | Rugi | Keputusan |
|---|---|---|---|
| Tauri 2 (Rust + webview sistem) | Satu kode untuk tiga OS, installer kecil, akses API OS lewat Rust | Butuh toolchain Rust; webview menambah RAM saat jendela terbuka; perilaku webview sedikit beda per OS | **Dipilih Fahrudin** |
| C# WinForms/WPF | RAM paling kecil | Hanya Windows | Tidak dipakai |
| Electron | Paling mudah | 150-300 MB RAM | Ditolak |
| Skrip PowerShell | Sudah jadi | Hanya Windows, tampilan konsol, lambat | Prototipe saja |

### 4.2 Cakupan OS

| Opsi | Untung | Rugi | Keputusan |
|---|---|---|---|
| A. Windows dulu, struktur siap lintas platform | Cepat, risiko kecil | Pengguna macOS/Linux menunggu | Tidak dipilih |
| B. Tiga OS di 1.0.0 | Satu rilis untuk semua komunitas | Kerja sekitar 1,5-2x; macOS tanpa uji manual | **Dipilih Fahrudin** |

## 5. Batasan

- OS yang didukung:
  - Windows 10 1809+ dan Windows 11, x64. WebView2 dipasang bootstrapper bila belum ada.
  - macOS 12 Monterey+, universal (Apple Silicon dan Intel).
  - Linux x64 dengan WebKitGTK 4.1: Ubuntu 22.04+, Debian 12+, Fedora 38+, Linux Mint 21+. Desktop GNOME dan KDE.
- Anggaran RAM (proses Resik + proses webview miliknya, memori private):
  - Windows, jendela terbuka di halaman Ringkasan: target 130 MB. Hasil ukur build release 19 Desember 2026 (13 sampel selama 2 menit, jendela tampil): 144-152 MB dengan akselerasi GPU WebView2, 108-114 MB dengan `--disable-gpu`; pemakaian CPU keduanya setara dan rendah. Proses Resik sendiri 9-10 MB, sisanya WebView2. Keputusan Fahrudin 19 Desember 2026: akselerasi GPU dimatikan di Windows (`additionalBrowserArgs`), anggaran tetap 130 MB.
  - Linux: target sama, belum tercapai. Hasil ukur 19 Desember 2026 di WSLg (build release, tanpa GPU): 286 MB bawaan, 154 MB dengan `WEBKIT_DISABLE_DMABUF_RENDERER=1`, pemakaian CPU juga lebih rendah. Resik memasang setelan itu sendiri, kecuali pengguna sudah mengisinya. Sekitar 70 MB dari sisanya adalah proses Resik (GTK), 75 MB WebKit. Belum diukur di Linux ber-GPU.
  - macOS: belum diukur karena tidak ada Mac.
  - Jendela diminimalkan: pembaruan data berhenti, CPU mendekati 0%.
  - Mode tugas terjadwal (tanpa jendela): paling banyak 20 MB, tidak membuat webview.
  - Jendela ditutup: tidak ada proses Resik yang tersisa.
- Ukuran installer paling besar 15 MB per OS (AppImage boleh sampai 90 MB karena membawa pustaka).
- Tidak ada akses jaringan dari Resik sendiri, kecuali membuka tautan di browser atas klik pengguna. Pembaruan definisi virus dilakukan oleh Defender atau `freshclam`.
- Aplikasi berjalan sebagai pengguna biasa. Hak admin diminta per aksi (bagian 7.2).
- Lisensi MIT. Semua dependensi berlisensi kompatibel.
- Repo publik di GitHub; build rilis hanya dari GitHub Actions.
- Pengujian:
  - Windows: uji manual oleh Fahrudin.
  - Linux: uji manual di Ubuntu WSL (WSLg); uji otomatis di CI Ubuntu.
  - macOS: hanya uji otomatis di CI (build + tes Rust). Rilis macOS diberi label "belum diuji manual" sampai ada penguji dari komunitas.

## 6. Fitur 1.0.0

Navigasi kiri, enam halaman. Urutan menu = urutan prioritas pengguna. Tabel di 6.8 merangkum perbedaan per OS.

### 6.1 Ringkasan
- CPU, RAM, dan pemakaian disk sistem, masing-masing angka besar + grafik garis 60 detik terakhir (diperbarui tiap 2 detik).
- Semua disk lokal (sisa ruang, persen, peringatan bila di atas 85%).
- Kesehatan SSD bila OS menyediakannya (lihat 6.8); bila tidak, baris ini tidak tampil.
- Lama menyala sejak restart; saran restart bila lebih dari 7 hari.
- Kartu "Ruang yang bisa dibersihkan aman: X GB" dengan tombol ke Pembersih (angka dari pengukuran terakhir).
- Status perlindungan virus singkat sesuai OS (6.5).

### 6.2 Proses (task manager)
- Tabel: Nama, PID, CPU %, RAM, Disk (baca+tulis per detik). Urutkan per kolom; default RAM menurun.
- Saklar "Kelompokkan per aplikasi" (default aktif).
- Kotak cari (Ctrl+F; Cmd+F di macOS).
- "Akhiri proses" dengan dialog konfirmasi yang menyebut nama dan jumlah proses.
- Proses terkunci (tombol nonaktif, alasan di tooltip):
  - Windows: System, Idle, Registry, smss, csrss, wininit, winlogon, services, lsass, svchost, MsMpEng, fontdrvhost, dwm.
  - macOS: kernel_task, launchd, WindowServer, loginwindow, Dock, Finder, SystemUIServer, coreaudiod, mds, mds_stores.
  - Linux: PID 1, kthreadd dan thread kernel (PID induk 2), Xorg/Xwayland, gnome-shell, plasmashell, kwin_wayland, kwin_x11, systemd-*, dbus-daemon, pipewire, pulseaudio.
  - Semua OS: proses Resik sendiri dan proses webview miliknya. Pengecualian macOS: proses WebKit dijalankan oleh launchd, bukan oleh Resik, jadi tidak bisa dikenali sebagai miliknya.
- Proses dikenali lewat PID dan waktu mulai, lalu diperiksa ulang tepat sebelum diakhiri, agar PID yang dipakai ulang tidak mengenai proses lain. Windows: langsung ditutup paksa. macOS dan Linux: diminta berhenti dulu (SIGTERM), ditutup paksa (SIGKILL) bila masih ada setelah 3 detik.
- Angka RAM: memori privat di Windows (sama seperti Task Manager) dan Linux; memori resident di macOS. Disk di Linux hanya terbaca untuk proses milik pengguna sendiri.
- Daftar proses hanya dibaca saat halaman ini terbuka dan jendela terlihat.
- Gagal karena hak akses: pesan + tombol "Coba sebagai admin".
- Tab "Aplikasi startup" (6.8).

### 6.3 Analisis Disk
- Tombol "Analisis" dengan pilihan disk. Target default:
  - Windows: drive sistem (C:).
  - macOS: volume data (`/System/Volumes/Data`), ditampilkan dengan path pengguna biasa (`/Users/...`), agar tidak terhitung dua kali lewat firmlink.
  - Linux: `/`, tetap di satu filesystem (tidak menyeberang ke mount lain; `/proc`, `/sys`, `/dev`, `/run` otomatis terlewati).
- Progres: jumlah folder, ukuran terhitung, waktu berjalan, tombol Batalkan.
- Hasil: pohon folder dengan ukuran dan batang persentase; file di atas 1 GB dengan label penjelasan (hiberfil, pagefile, swapfile, vhdx, Docker.raw, iso, dmg, ipsw, dump, snap); total node_modules per proyek; ruang terpakai yang tidak terhitung dengan penjelasan per OS (restore point Windows, snapshot APFS/Time Machine lokal, folder tanpa izin).
- Akses penuh:
  - Windows: tombol "Analisis lengkap sebagai Administrator".
  - macOS: folder yang dilindungi (Desktop, Documents, Downloads, Mail, dan lainnya) memicu izin privasi macOS. Bila hasil tidak lengkap, tampilkan panduan memberi Full Disk Access ke Resik dengan tombol "Buka pengaturan Privasi".
  - Linux: tombol "Analisis lengkap sebagai admin" (pkexec).
- Aksi per baris: "Buka di file manager", "Salin path", dan sejak 1.1.0 "Pindahkan ke Recycle Bin/Trash" dengan pagar dan konfirmasi sendiri (lihat `2026-12-21-move-to-trash-design.md`). **Tidak ada hapus permanen di halaman ini.**
- Ringkasan hasil terakhir disimpan untuk halaman Ringkasan.

### 6.4 Pembersih
- Daftar target dengan kotak centang, ukuran, keterangan satu kalimat, dan status (siap / butuh admin / tutup aplikasi X dulu). Hanya target yang ada di OS tersebut yang ditampilkan.
- Target (umur file minimum dalam kurung bila ada):
  - Windows: Temp pengguna (2 hari), Temp Windows (2 hari, Admin), unduhan Windows Update (10 hari, Admin), cache Delivery Optimization (perintah resmi, Admin), laporan error dan crash dump, MEMORY.DMP (Admin), thumbnail cache Explorer.
  - macOS: `~/Library/Caches` per aplikasi (bukan seluruh folder sekaligus; daftar subfolder yang diketahui aman), log pengguna `~/Library/Logs` (7 hari), laporan crash `~/Library/Logs/DiagnosticReports`, Xcode DerivedData dan simulator yang tidak tersedia (`xcrun simctl delete unavailable`), Trash.
  - Linux: `~/.cache/thumbnails`, cache aplikasi di `~/.cache` (daftar subfolder yang diketahui aman), Trash (`~/.local/share/Trash`), cache paket apt/dnf (perintah resmi `apt-get clean` / `dnf clean packages`, admin), journal systemd lebih dari 2 minggu (`journalctl --vacuum-time=2weeks`, admin).
  - Browser di ketiga OS (hanya folder cache; tidak menyentuh login, riwayat, bookmark, password, data situs): Chrome, Edge, Brave, Firefox, Opera; Safari hanya di macOS (folder cache Safari). Dilewati bila browser masih berjalan.
  - Aplikasi di ketiga OS bila ada: Discord, Microsoft Teams, VS Code, Spotify, Steam (shader cache), Zoom, Slack.
  - Developer di ketiga OS: npm, pip, Yarn, pnpm (`pnpm store prune`), Gradle caches, NuGet http-cache, Homebrew (`brew cleanup`, macOS dan Linux bila ada).
  - Recycle Bin / Trash: tidak pernah ikut "pilih semua".
- Tombol "Bersihkan (X GB)" membuka dialog konfirmasi berisi daftar yang dipilih dan totalnya.
- Pilihan disimpan di pengaturan, kecuali Recycle Bin / Trash. Pilihan awal: semua yang tidak butuh admin, di luar kelompok Developer.
- Selama berjalan: jumlah file, ukuran, waktu, dan tombol Hentikan. Target admin didahulukan; bila izinnya dibatalkan, target lain tetap dibersihkan.
- Hasil: per target, ukuran dibebaskan dan jumlah file yang dilewati karena sedang dipakai.
- Setiap pembersihan ditulis ke log (7.4).

### 6.5 Pindai Virus
- **Windows (Microsoft Defender)**: status (aktif/pasif/mati), real-time, tanggal definisi, scan terakhir. Aksi: perbarui definisi, quick scan, pindai folder, full scan, offline scan. Riwayat ancaman dari Defender; untuk yang belum ditangani, tombol "Buka Windows Security". Bila Defender pasif karena antivirus lain, tombol pindai nonaktif dengan penjelasan.
- **macOS**: penjelasan singkat bahwa macOS punya XProtect yang bekerja otomatis dan tidak bisa dipicu aplikasi lain. Bila ClamAV terpasang (`clamscan` atau `clamdscan` ada di PATH, termasuk lewat Homebrew): perbarui definisi (`freshclam`), pindai folder (default Downloads), pindai folder pengguna. Bila tidak terpasang: panduan memasang (`brew install clamav` + langkah awal), tanpa memasang otomatis.
- **Linux**: bila ClamAV terpasang: sama seperti macOS. Bila tidak: panduan memasang sesuai distro (`sudo apt install clamav` / `sudo dnf install clamav clamav-update`), tanpa memasang otomatis.
- Selama pindai: indikator berjalan, waktu berjalan, tombol Batalkan; aplikasi tetap bisa dipakai.
- Hak akses di Windows: pindai cepat, folder, penuh, dan pembaruan definisi berjalan tanpa Administrator. Hanya offline scan yang memakai `--elevated`, dengan dialog konfirmasi karena PC langsung dimulai ulang.
- Pembatalan: Resik menghentikan proses pemindai miliknya sendiri (`MpCmdRun.exe` atau `clamscan`). `MpCmdRun.exe -Scan -Cancel` tidak dipakai karena butuh Administrator; layanan Defender berhenti memindai sekitar 10 detik setelah prosesnya berakhir.
- Defender tidak memberi persentase atau jumlah file, jadi yang tampil hanya waktu berjalan. ClamAV menampilkan jumlah file.
- Linux: `freshclam` memakai izin admin. Bila layanan `clamav-freshclam` aktif, tombol perbarui diganti keterangan bahwa sistem memperbarui definisi sendiri.
- Riwayat ClamAV disimpan di log Resik sendiri (waktu, folder, jumlah file, temuan). Resik tidak menghapus atau mengkarantina file temuan ClamAV; menampilkan path dan tombol "Buka di file manager".

### 6.6 Optimasi
- Windows: TRIM SSD, bersihkan komponen Windows lama (DISM StartComponentCleanup), file hibernasi (perkecil/matikan), info restore point + tombol buka System Protection. Semua Admin.
- Windows, hak akses: status TRIM dan file hibernasi terbaca tanpa Administrator; restore point hanya bisa dibaca Administrator, jadi diperiksa lewat tombol.
- Windows, aksi tetap: `defrag.exe <disk sistem> /L`, `Dism.exe /StartComponentCleanup` tanpa `/ResetBase`, dan `powercfg.exe /hibernate`. Hibernasi selalu bisa dikembalikan ke penuh. Aksi ini tidak bisa dibatalkan di tengah jalan, dan persentase hanya tampil untuk DISM.
- macOS: hanya informasi: status TRIM, jumlah dan tanggal snapshot APFS lokal Time Machine (`tmutil listlocalsnapshots /`, yang tidak memberi ukuran) dengan penjelasan bahwa macOS menghapusnya sendiri saat ruang dibutuhkan. Tidak ada aksi pengubah sistem.
- Linux: TRIM (`fstrim --all`, admin), status `fstrim.timer`, info swap.

### 6.7 Jadwal dan Pengaturan (kaki navigasi)
- Bersih otomatis: mati (default) / mingguan / bulanan, hari dan jam; memakai target yang dicentang di Pembersih, tanpa Trash/Recycle Bin dan tanpa target yang butuh admin.
- Pindai otomatis: mati (default) / harian / mingguan, jam. Di macOS/Linux hanya tersedia bila ClamAV terpasang, memindai folder Downloads.
- Notifikasi sistem setelah tugas terjadwal. Ancaman ditemukan selalu dinotifikasi.
- Bahasa: Indonesia (default bila sistem berbahasa Indonesia) / English.
- Tema: ikut sistem (default) / terang / gelap.
- Tautan: folder log, halaman GitHub, kebijakan privasi, lisensi.
- Tombol Donasi (Saweria, kirim email via Gmail, salin email; ikon tangan-hati; email dirakit di JS).

### 6.8 Perbedaan per OS

| Kemampuan | Windows | macOS | Linux |
|---|---|---|---|
| Izin admin per aksi | UAC (`ShellExecuteEx runas`) | Dialog admin macOS (`osascript ... with administrator privileges`) | `pkexec` (polkit); bila tidak ada agen polkit, pesan tidak tersedia |
| Jadwal | Task Scheduler, folder `\Resik\` | LaunchAgent di `~/Library/LaunchAgents` | systemd user timer di `~/.config/systemd/user`; bila tidak ada systemd user, jadwal tidak tersedia dengan penjelasan |
| Aplikasi startup | Run HKCU/HKLM + folder Startup, saklar lewat `StartupApproved`; item untuk semua pengguna butuh admin | Hanya daftar LaunchAgents pengguna/sistem + tombol buka System Settings > General > Login Items (tanpa saklar) | `~/.config/autostart/*.desktop` dan `/etc/xdg/autostart`, saklar lewat `Hidden=true` di salinan milik pengguna (spesifikasi XDG) |
| Kesehatan SSD | Storage reliability counter (detail Admin) | `system_profiler SPNVMeDataType` (status SMART) | `smartctl` bila terpasang; bila tidak, baris tidak tampil |
| Pindai virus | Defender | ClamAV bila terpasang | ClamAV bila terpasang |
| Notifikasi | Toast Windows | Pusat Notifikasi | Notifikasi desktop (D-Bus) |
| Lokasi pengaturan | `%APPDATA%\Resik` | `~/Library/Application Support/io.github.fahroediin.resik` | `~/.config/resik` |
| Lokasi log dan data | `%LOCALAPPDATA%\Resik` | `~/Library/Application Support/io.github.fahroediin.resik` | `~/.local/share/resik` |

## 7. Rancangan teknis

### 7.1 Susunan
- `src-tauri/` (Rust): satu binary `resik` dengan tiga mode:
  - mode jendela (default): Tauri + webview;
  - `resik --job <nama>`: tugas terjadwal, tanpa webview;
  - `resik --elevated <aksi> --id <uuid>`: dijalankan dengan hak admin untuk satu aksi, tanpa webview.
- Modul inti (lintas platform): `cli`, `paths`, `settings`, `log`, `monitor` (sysinfo), `processes`, `disk_scan`, `cleaner` (daftar target per OS + penjaga), `clamav`, `jobs`.
- Lapisan platform `platform/` dengan satu trait per kemampuan dan implementasi `windows.rs`, `macos.rs`, `linux.rs` di balik `#[cfg(target_os = ...)]`: `Elevation`, `Scheduler`, `Startup`, `DiskHealth`, `VirusScanner` (Defender di Windows, ClamAV di macOS/Linux), `Optimizer`, `Notifier`, `FileManager` (buka/tampilkan path).
- `src/` (UI): React + Vite + TypeScript, CSS dengan token, ikon Lucide (ISC), grafik SVG buatan sendiri. UI membaca daftar kemampuan dari Rust (`capabilities()`) dan menyembunyikan atau menjelaskan fitur yang tidak ada di OS tersebut; UI tidak menebak OS sendiri.
- Komunikasi UI-Rust lewat perintah Tauri; data periodik lewat event 2 detik yang berhenti saat jendela tersembunyi atau diminimalkan.

### 7.2 Hak admin per aksi
- Aksi yang butuh admin menjalankan `resik --elevated <aksi> --id <uuid>` lewat mekanisme OS (6.8). Instans yang ditinggikan menulis hasil lalu keluar.
- Masukan dan keluaran lewat file `<uuid>.in.json` dan `<uuid>.out.json` di folder `ipc` milik Resik (di folder data pengguna). Path dihitung oleh Resik dari `--id`; tidak ada argumen path dari luar. `--id` harus UUID valid. Folder `ipc` ditolak bila berupa symlink/junction. Ini mencegah Resik yang sedang berjalan sebagai admin disuruh menulis ke path sembarang.
- Aksi admin yang lama (analisis lengkap) memakai dua file tambahan di folder yang sama: `<uuid>.progress` ditulis proses admin berisi jumlah folder dan byte, `<uuid>.cancel` dibuat jendela saat pengguna membatalkan atau menutup aplikasi. Proses biasa tidak bisa menghentikan proses admin, jadi proses admin yang memeriksa file itu dan berhenti sendiri. File progres dibuka sekali sebagai file baru, sehingga tidak bisa ditukar dengan symlink di tengah jalan.
- Semua OS mengirim `--user-data <path>` (folder data Resik milik pengguna pemanggil), karena proses yang ditinggikan bisa berjalan dengan profil lain (Windows: admin lain yang mengetik sandi; macOS/Linux: root). Validasi bentuk path per OS: Windows `<drive>:\Users\<nama>\AppData\Local\Resik`, macOS `/Users/<nama>/Library/Application Support/io.github.fahroediin.resik`, Linux di dalam `/home/<nama>/` dengan komponen terakhir `resik`; tanpa `..`. Folder ipc ada di dalamnya.
- Di macOS dan Linux, proses yang ditinggikan berjalan sebagai root. Validasi tambahan: tidak melewati symlink, folder dimiliki pengguna pemilik home tersebut, dan file `<uuid>.in.json` sudah ada serta dimiliki pengguna yang sama. Di Linux, UID itu juga harus sama dengan `PKEXEC_UID`; di macOS (`osascript` tidak memberi UID pemanggil) kepemilikan file menjadi buktinya. File hasil diberi pemilik pengguna tersebut.
- Pengguna membatalkan dialog: hasil "Dibatalkan, butuh izin admin" tanpa error lain.
- Daftar aksi yang boleh dijalankan lewat `--elevated` adalah allowlist tetap di kode; argumen lain ditolak.

### 7.3 Penjaga keamanan pembersih (wajib, diuji otomatis di tiga OS)
- Hanya path dari daftar target (setelah ekspansi variabel lingkungan atau `~`) yang boleh dihapus isinya.
- Path ditolak bila sama dengan atau merupakan induk dari daftar folder terlarang:
  - semua OS: root filesystem, home pengguna, folder Documents/Desktop/Downloads/Pictures/Videos/Music (lokasi sebenarnya dari OS, termasuk XDG user dirs di Linux), OneDrive/iCloud Drive/Dropbox;
  - Windows: Windows, System32, Program Files (x86 juga), ProgramData, AppData/Roaming, AppData/Local;
  - macOS: `/System`, `/Library`, `/Applications`, `/usr`, `/bin`, `/sbin`, `/private`, `~/Library` (induk), `~/Library/Caches` (induk; hanya subfolder tertentu yang boleh);
  - Linux: `/usr`, `/etc`, `/bin`, `/sbin`, `/lib*`, `/boot`, `/var` (induk), `~/.cache` (induk; hanya subfolder tertentu), `~/.config`, `~/.local/share` (induk).
- Path harus berkedalaman minimal 3 komponen.
- Symlink, junction, dan mount point tidak pernah diikuti dan tidak dihapus.
- Folder target sendiri tidak dihapus, hanya isinya; subfolder dihapus hanya bila sudah kosong.
- File yang terkunci atau tanpa izin dilewati dan dihitung.
- Path juga diperiksa di lokasi sebenarnya (setelah semua tautan di tengah jalan diurai), bukan hanya dari tulisannya. Folder terlarang juga dicatat dengan lokasi sebenarnya, karena satu folder bisa punya dua ejaan (tautan, atau nama pendek 8.3 di Windows).
- Windows: file dihapus lewat handle yang lokasi aslinya sudah dipastikan ada di dalam folder target, karena `C:\Windows\Temp` bisa ditulisi semua pengguna dan foldernya bisa ditukar dengan junction di antara pemeriksaan dan penghapusan. macOS dan Linux: target admin hanya berupa perintah resmi.
- Proses admin hanya menerima id target yang memang butuh admin. Folder sistem ditanyakan ke Windows, dan perintah admin hanya diambil dari folder sistem, bukan dari variabel lingkungan atau PATH.
- Aplikasi yang harus ditutup diperiksa lagi tepat sebelum targetnya dibersihkan.
- Target berupa perintah resmi (DISM, Delivery Optimization, apt, dnf, journalctl, brew, pnpm, simctl) dijalankan dengan argumen tetap, tidak dirakit dari masukan pengguna.

### 7.4 Penyimpanan
- Pengaturan: `settings.json` di lokasi pengaturan (6.8). Ditulis atomik (file sementara lalu ganti nama). File rusak disimpan sebagai `.bak`, pengaturan kembali ke default.
- Log pembersihan, pindai, dan tugas terjadwal: folder `logs` di lokasi data, JSON Lines per hari, rotasi 30 hari; rotasi hanya menghapus file bernama `resik-YYYY-MM-DD.jsonl`.
- Ringkasan analisis terakhir: `last-scan.json` di lokasi data.
- Uninstall: Windows lewat uninstaller, yang memanggil `resik --job remove-schedules` (atau `remove-data` bila pengguna memilih menghapus data); pembaruan versi tidak menyentuh jadwal; macOS/Linux: halaman Pengaturan punya tombol "Hapus jadwal dan data Resik" yang dijalankan sebelum menghapus aplikasi, dan README menjelaskan langkahnya.

### 7.5 Tugas terjadwal
- Tugas terjadwal tidak pernah punya hak admin, di OS mana pun. Resik terpasang di folder yang bisa ditulis pengguna, jadi tugas ber-hak admin akan memberi hak itu tanpa dialog izin kepada program apa pun yang mengganti berkasnya. Target admin dibersihkan lewat tombol di Pembersih.
- Windows: `schtasks /Create /XML` di folder `\Resik\` (`Clean`, `Scan`), hak terbatas, hanya saat pengguna masuk, juga saat memakai baterai, menyusul bila terlewat, paling lama 4 jam.
- macOS: LaunchAgent `io.github.fahroediin.resik.clean.plist` / `.scan.plist` dengan `StartCalendarInterval`, dimuat lewat `launchctl bootstrap gui/<uid>`. Hanya target tanpa admin.
- Linux: `resik-clean.service` + `.timer` dan `resik-scan.*` di systemd user, diaktifkan lewat `systemctl --user enable --now`. Hanya target tanpa admin.
- Notifikasi dari mode tanpa jendela memakai mekanisme notifikasi OS tanpa membuat webview: toast WinRT (nama aplikasi dicatat di `HKCU\Software\Classes\AppUserModelId`), `osascript` di macOS, D-Bus di Linux.
- Jadwal yang hilang dari penjadwal OS, dimatikan di sana, atau menunjuk ke salinan Resik lain ditandai di halaman Jadwal dengan tombol "Pasang lagi". Tugas yang tertinggal padahal jadwalnya mati tidak mengerjakan apa pun dan menghapus dirinya.
- macOS: jadwal tidak tersedia selama aplikasi dibuka dari `.dmg` atau lokasi sementara; pengguna diminta memindahkannya ke Applications.
- Hapus jadwal dan data: hanya berkas bernama milik Resik; berkas lain di folder itu dan folder yang belum kosong dibiarkan.

## 8. Rilis dan distribusi

- Versi 1.0.0, semver, untuk ketiga OS sekaligus. Repo publik GitHub (usulan `fahroediin/resik`), lisensi MIT.
- GitHub Actions dengan matriks `windows-latest`, `macos-latest`, `ubuntu-22.04` (glibc lebih lama agar binary Linux jalan di distro lebih tua): tes Rust + tes UI + `tauri build` + SHA256.
- Artefak rilis:
  - Windows: installer NSIS per-pengguna.
  - macOS: `.dmg` universal, ditandatangani ad-hoc (bukan Developer ID), **tanpa notarisasi**. Label "belum diuji manual" di catatan rilis.
  - Linux: AppImage, `.deb`, `.rpm`.
- Panduan di README dan catatan rilis:
  - Windows: "Windows protected your PC > More info > Run anyway".
  - macOS: buka app sekali, lalu System Settings > Privacy & Security > "Open Anyway"; alternatif untuk pengguna terminal: `xattr -dr com.apple.quarantine /Applications/Resik.app`.
  - Linux: `chmod +x` untuk AppImage; cara pasang `.deb` / `.rpm`.
- `release.yml`: tag `vX.Y.Z` membuat draft release; dijalankan manual hanya membangun paket. Setiap paket dicoba di mesin CI: Windows dipasang, dijalankan, dan dicopot; `.deb` dipasang dan dicopot; AppImage dan aplikasi dari `.dmg` dijalankan.
- winget: template manifest di `.github/winget/`, diisi versi dan SHA256 oleh `release.yml`, lalu dikirim ke `microsoft/winget-pkgs` setelah rilis.
- Setiap rilis Windows dikirim ke portal Microsoft "Submit a file for malware analysis".
- Setelah rilis punya pengguna: daftar SignPath Foundation untuk Windows. Persiapan sejak 1.0.0: halaman "Code signing policy", kalimat privasi "Resik tidak mengirim data apa pun", peran tim, MFA di GitHub, metadata nama produk dan versi di binary.
- README dua bahasa: apa yang dilakukan, apa yang tidak pernah dilakukan, fitur per OS (tabel 6.8), cara pasang dan uninstall per OS.

## 9. Tampilan

Sumber: tabel prioritas UX/UI umum (aksesibilitas, interaksi, tipografi, warna), aturan tampilan pembuat, dan konvensi tiap OS. Sebelum rilis, UI diaudit dengan daftar periksa UX.

### 9.1 Arah
Alat kerja yang tenang dan padat data, bukan halaman pemasaran. Satu tampilan untuk tiga OS (bukan meniru Fluent, Aqua, atau GNOME), dengan bingkai jendela bawaan OS dan font sistem masing-masing. Satu warna aksen (hijau kebiruan, "bersih"), sisanya netral. Angka adalah isi utama.

Sketsa layar Ringkasan (lebar minimum 960 x 640):

```
+--------------+-----------------------------------------------------------+
| RESIK        |  Ringkasan                                   Admin: tidak  |
|              |                                                           |
| > Ringkasan  |  CPU            RAM                  Disk sistem          |
|   Proses     |  23%            13,2 / 15,7 GB       91% terpakai         |
|   Analisis   |  [grafik 60 dtk][grafik 60 dtk]      sisa 47 GB  [batang] |
|   Pembersih  |                                                           |
|   Pindai     |  +--------------------------+ +--------------------------+|
|   Optimasi   |  | Bisa dibersihkan aman    | | Defender: aktif          ||
|              |  | 4,5 GB   [Buka Pembersih]| | definisi 0 hari, quick   ||
|              |  +--------------------------+ | scan kemarin [Pindai]    ||
|              |                               +--------------------------+|
| Jadwal       |  SSD 512 GB  Sehat  aus 3%  41 C                          |
| Pengaturan   |  Menyala 5 hari 22 jam                                    |
| (hati) Donasi|                                                           |
+--------------+-----------------------------------------------------------+
```

### 9.2 Larangan dan penggantinya

| Dilarang | Gantinya |
|---|---|
| Gradien ungu-biru, gradien apa pun di latar | Warna rata dari token |
| Glassmorphism, blur latar, efek vibrancy macOS | Permukaan solid, border 1px |
| Emoji, ikon sparkle | Ikon garis Lucide 16px, selalu dengan label teks atau aria-label + tooltip |
| Grid tiga kartu identik, kartu statistik dengan panah naik | Angka besar dengan grafik kecil; kartu hanya bila ada aksi |
| Shadow besar, radius besar | Radius 4px (kontrol) dan 6px (panel); shadow hanya di dialog |
| Font Inter atau font web | Font sistem: Segoe UI Variable (Windows), SF Pro lewat `-apple-system` (macOS), `system-ui` (Linux: Cantarell/Ubuntu/Noto) |
| Animasi membal, animasi di setiap elemen | Fade/geser 120-160ms ease-out hanya untuk dialog, toast, panel; mati bila prefers-reduced-motion |
| Warna sebagai satu-satunya penanda | Warna + ikon + teks ("Sehat", "Butuh admin") |
| Spinner tanpa keterangan | Progres dengan angka (folder, GB, waktu) dan tombol Batalkan |
| Teks/alamat mentah sebagai aksi | Tombol berlabel singkat dengan ikon |
| Fitur yang tidak ada di OS ditampilkan lalu gagal saat diklik | Disembunyikan, atau ditampilkan sebagai penjelasan dengan langkah alternatif |

### 9.3 Token

Kontras dihitung dengan rumus WCAG 2.x.

| Token | Terang | Gelap | Kontras |
|---|---|---|---|
| `--bg` | #F6F7F8 | #14171B | - |
| `--surface` | #FFFFFF | #1C2026 | - |
| `--text` | #1B1F24 | #E7E9EC | 16,6 : 1 / 13,5 : 1 di surface |
| `--text-muted` | #5A6370 | #A3ABB6 | 6,1 : 1 / 7,1 : 1 |
| `--accent` | #0F6E64 | #3FC1AE | 6,1 : 1 / 7,4 : 1 |
| `--on-accent` | #FFFFFF | #0B1F1C | 6,1 : 1 / 7,7 : 1 |
| `--ok` | #15803D | #4ADE80 | 5,0 : 1 / 9,4 : 1 |
| `--warn` | #B45309 | #F0A04B | 5,0 : 1 / 7,7 : 1 |
| `--danger` | #B42318 | #F07167 | 6,6 : 1 / 5,7 : 1 |
| `--border` (pemisah) | #C9CED6 | #2E333B | dekoratif |
| `--border-strong` (batas kontrol) | #808893 | #6B7480 | 3,6 : 1 / 3,5 : 1 (syarat 3 : 1 komponen UI) |

- Ukuran teks: 13px tabel, 14px isi, 12px keterangan (minimum), 20px judul halaman, 28px angka besar. Angka memakai `font-variant-numeric: tabular-nums`.
- Spasi: kelipatan 4px (4, 8, 12, 16, 24, 32).
- Tinggi kontrol: satu token `--ctl: 32px` untuk tombol, input, dropdown, saklar dalam satu baris. Aplikasi ini dipakai dengan mouse/trackpad; aturan 44px untuk layar sentuh sengaja tidak diterapkan. Baris tabel 32px.
- Fokus: cincin 2px `--accent` dengan offset 2px, tidak pernah dihilangkan.

### 9.4 Keadaan layar
Setiap halaman punya keadaan: memuat, kosong (contoh: "Belum ada analisis. Analisis butuh 1-2 menit."), error dengan langkah selanjutnya, butuh admin, aplikasi lain harus ditutup, dan "tidak tersedia di OS ini" dengan penjelasan. Teks UI mengikuti aturan tulisan (stop-slop): kalimat pendek, kata kerja jelas, tanpa basa-basi.

### 9.5 Papan ketik dan aksesibilitas
- Seluruh aplikasi bisa dipakai dengan Tab/Shift+Tab, Enter, Spasi, Esc (tutup dialog), panah di tabel dan pohon.
- Pintasan memakai Ctrl di Windows/Linux dan Cmd di macOS: 1..6 pindah halaman, F cari proses, R segarkan. Delete (Windows/Linux) atau Cmd+Backspace (macOS) akhiri proses dengan konfirmasi.
- Pohon dan tabel memakai role ARIA yang benar; angka yang berubah tidak dibacakan terus-menerus oleh pembaca layar.

### 9.6 Verifikasi tampilan
Sebelum melapor selesai: ukur dengan `getBoundingClientRect` bahwa kontrol dalam satu baris sama tinggi dan tidak ada teks yang meluber, di bahasa Indonesia dan English, tema terang dan gelap, ukuran jendela minimum, skala 125% dan 150% (Windows), di Windows dan Linux (WSLg). macOS: screenshot dari CI bila memungkinkan; selebihnya bergantung penguji komunitas.

## 10. Uji penerimaan

Otomatis (Rust, berjalan di CI ketiga OS):
- T-01 Penjaga keamanan menolak setiap path terlarang di 7.3 dan induknya, per OS.
- T-02 Symlink/junction di dalam folder target yang menunjuk ke folder lain: isi folder tujuan tetap utuh setelah pembersihan.
- T-03 Filter umur: file lebih baru dari batas tidak terhapus.
- T-04 File terkunci atau tanpa izin dilewati dan dihitung, pembersihan tetap selesai.
- T-05 `--elevated` dengan aksi di luar allowlist, `--id` bukan UUID, atau folder data di luar home pengguna ditolak.
- T-06 Analisis disk menghasilkan total yang sama (selisih di bawah 1%) dengan penjumlahan langsung pada pohon folder uji; tidak menyeberang mount dan tidak menghitung symlink.
- T-07 `capabilities()` melaporkan fitur yang benar per OS (contoh: Defender hanya Windows).
- T-08 Rotasi log hanya menghapus file bernama `resik-YYYY-MM-DD.jsonl` yang lebih tua dari 30 hari.

Manual Windows (Fahrudin):
- M-01 Analisis drive sistem berisi sekitar 400 GB selesai di bawah 2 menit dan menunjukkan file besar yang sama dengan hasil prototipe.
- M-02 RAM sesuai anggaran di bagian 5.
- M-03 Setelah jendela ditutup, tidak ada proses Resik atau WebView2 miliknya.
- M-04 Akhiri proses lewat konfirmasi; proses terkunci tidak bisa diakhiri.
- M-05 Pembersih membebaskan ruang dan log tercatat; browser yang terbuka dilewati.
- M-06 Quick scan berjalan tanpa jendela Windows Security terbuka; file uji EICAR terdeteksi dan muncul di riwayat.
- M-07 Jadwal quick scan berjalan saat Resik tertutup dan menampilkan notifikasi.
- M-08 UAC ditolak: pesan "Dibatalkan" tanpa error lain.
- M-09 Pasang di akun tanpa Admin; uninstall menghapus tugas terjadwal.
- M-10 Installer tidak ditandai Defender dan VirusTotal (paling banyak 2 deteksi heuristik umum, dicatat di catatan rilis).

Manual Linux (Ubuntu WSL):
- L-01 AppImage dan `.deb` terpasang dan terbuka; Ringkasan, Proses, Analisis berfungsi.
- L-02 Pembersih membersihkan `~/.cache/thumbnails` dan Trash; file di folder lain utuh.
- L-03 Dengan ClamAV terpasang di WSL: pindai folder uji berisi EICAR terdeteksi; tanpa ClamAV: panduan memasang tampil.
- L-04 Jadwal systemd user dibuat dan dihapus dengan benar (WSL dengan systemd aktif).
- L-05 pkexec: bila agen polkit tidak ada di WSL, pesan "tidak tersedia" tampil tanpa crash. Uji pkexec nyata dicatat sebagai "belum diuji" bila tidak bisa di WSL.

macOS (CI saja):
- C-01 Build universal `.dmg` sukses, tes Rust lulus di `macos-latest`.
- C-02 App dibuka di runner CI dalam mode uji otomatis yang menulis `capabilities()` dan menutup diri (smoke test).
- Selebihnya: "belum diuji manual" di catatan rilis.

## 11. Keputusan

**Dari Fahrudin**
- Tauri 2 (Rust).
- Tiga OS di 1.0.0.
- Distribusi: GitHub Releases + winget; tanpa code signing di rilis pertama; SignPath setelah ada pengguna.
- macOS tanpa notarisasi; tidak ada Mac untuk uji manual.
- Linux diuji di Ubuntu WSL (pemasangan ditanyakan saat tahapnya).

**Usulan teknis (disetujui bersama desain)**
- React + Vite + TypeScript untuk UI.
- `--elevated` memakai `--id <uuid>`, bukan `--in/--out` path, demi keamanan.
- macOS: tidak menghapus apa pun di `/Library` atau `/System`; startup hanya daftar + tombol ke System Settings, karena Login Items modern tidak punya API publik untuk mengubahnya.
- Linux: target build `ubuntu-22.04` untuk kompatibilitas glibc; AppImage, `.deb`, `.rpm`.
- ClamAV tidak pernah dipasang otomatis; Resik hanya memakai bila sudah ada.
- Installer Windows per-pengguna; jadwal otomatis default mati; prototipe PowerShell tidak masuk repo publik.
- Penjaga 7.3 lebih ketat dari teksnya: folder berisi file pengguna (Documents, Desktop, Downloads, Pictures, Videos/Movies, Music, OneDrive, iCloud, Dropbox, dan lokasi aslinya dari Known Folders Windows atau `user-dirs.dirs` Linux) dilarang sampai ke dalamnya, bukan hanya folder itu dan induknya. Di macOS dan Linux, pohon sistem (`/System`, `/Library`, `/usr`, `/etc`, `/lib*`, `/boot`, dan seterusnya) juga dilarang sampai ke dalamnya, karena tidak ada target di sana. Folder sistem Windows tetap hanya dilarang sebagai folder itu dan induknya, karena `C:\Windows\Temp` adalah target.
- Cache Chromium (Chrome, Edge, Brave) diambil per profil: `User Data\*\Cache`, `Code Cache`, `GPUCache`. Trash Linux dibersihkan lewat `files` dan `info`, bukan folder Trash-nya.
- `resik --job measure` mencetak ukuran setiap target di mesin itu tanpa menghapus apa pun, untuk pemeriksaan manual dan laporan bug.
- Analisis disk memakai crate `rayon` untuk jalan paralel, dengan thread dua kali jumlah core (4 sampai 16). Ukuran yang dihitung adalah ruang yang benar-benar terpakai: blok terpakai di macOS dan Linux, ukuran file di Windows, dengan ukuran asli ditanyakan hanya untuk file sparse, terkompresi, atau placeholder cloud.
- Symlink dan junction tidak diikuti, tetapi folder OneDrive tetap dimasuki. Hard link dihitung sekali di macOS dan Linux. Di Windows hard link (terutama WinSxS) terhitung per nama, karena memeriksanya berarti membuka setiap file.
- Di Linux, subvolume btrfs dari disk yang sama ikut dihitung satu kali; mount lain dilewati, termasuk disk yang sama yang dipasang lagi di tempat lain.
- `resik --job analyze` menganalisis disk sistem, mencetak hasilnya, dan menyimpan `last-scan.json`.

## 12. Yang diserahkan ke pembangun

- Crate untuk jalan paralel (jwalk atau rayon), asal T-06 dan M-01 terpenuhi.
- Crate notifikasi tanpa webview (misalnya notify-rust) asal bekerja di tiga OS.
- Struktur komponen React dan nama file.
- Daftar persis subfolder cache per aplikasi per OS, asal mengikuti 7.3 dan hanya folder cache.
