# Pindahkan ke Recycle Bin dari Analisis Disk - Desain

Penulis: Fahrudin
Tanggal: 2026-12-21
Versi tujuan: 1.1.0

## 1. Maksud

Analisis Disk menunjukkan apa yang memenuhi disk, tetapi pengguna harus membuka file manager untuk membuang berkas yang ia temukan. Fitur ini menambah satu aksi di halaman itu: memindahkan folder atau berkas pilihan pengguna ke Recycle Bin (Windows) atau Trash (macOS, Linux).

Ini tidak melanggar anti-tujuan desain 1.0.0 ("menghapus satu saja file milik pengguna"), karena:

- Resik tidak memilih apa pun sendiri. Pengguna yang memilih satu baris dan mengonfirmasinya.
- Tidak ada yang terhapus permanen. Semua bisa dipulihkan dari Recycle Bin atau Trash.
- Folder sistem dan folder induk penting dikunci oleh pagar tersendiri.

## 2. Tujuan dan batas

Tujuan:
- Membuang satu folder atau berkas besar langsung dari hasil analisis, lalu melihat hasil analisis menyusut tanpa analisis ulang.
- Pengguna tahu bahwa ruang baru kembali setelah Recycle Bin dikosongkan, karena Recycle Bin ada di disk yang sama. Halaman Pembersih sudah punya target Recycle Bin untuk itu.

Bukan tujuan:
- Hapus permanen, mengosongkan Recycle Bin dari halaman ini, atau memilih banyak baris sekaligus.
- Memindahkan sebagai admin. Berkas yang butuh izin admin tetap dibuang lewat file manager.

Anti-tujuan (gagal walau berfungsi):
- Satu berkas hilang tanpa bisa dipulihkan, termasuk di disk tanpa Recycle Bin (disk jaringan, flashdisk).
- Folder sistem, folder aplikasi terpasang, folder profil pengguna, atau folder Resik sendiri ikut terpindah.

## 3. User Story

| ID | User Story |
|---|---|
| US-T1 | Sebagai pengguna yang disknya hampir penuh, saya ingin membuang folder atau berkas besar yang saya temukan di hasil analisis ke Recycle Bin, agar ruang disk kembali tanpa mencarinya lagi di file manager. |
| US-T2 | Sebagai pengguna, saya ingin dicegah membuang folder sistem dan folder induk penting, agar komputer dan aplikasi tetap berjalan walau saya salah pilih. |

## 4. Acceptance Criteria

Teks dalam tanda kutip adalah teks di layar dalam bahasa Inggris; versi Indonesia mengikuti berkas terjemahan. Di macOS dan Linux, "Recycle Bin" menjadi "Trash" (Indonesia: "Tong Sampah").

| AC | US | Skenario | GIVEN | WHEN | THEN |
|---|---|---|---|---|---|
| AC-T1 | US-T1 | Memindahkan folder pilihan setelah konfirmasi | Hasil analisis tampil dan satu folder di dalam Downloads dipilih | Pengguna menekan "Move to Recycle Bin" | Dialog "Move old to the Recycle Bin?" tampil dengan ukuran dan lokasi folder, serta keterangan bahwa ia bisa dikembalikan dan ruang disk kembali setelah Recycle Bin dikosongkan |
| AC-T2 | US-T1 | Konfirmasi memindahkan dan hasil menyusut | Dialog konfirmasi untuk folder itu tampil | Pengguna menekan "Move" | Folder ada di Recycle Bin, barisnya hilang dari hasil, ukuran semua induknya berkurang sebesar ukuran folder itu, dan pesan "old is in the Recycle Bin. The disk space comes back once the Recycle Bin is emptied." tampil |
| AC-T3 | US-T1 | Membatalkan konfirmasi | Dialog konfirmasi tampil | Pengguna menekan "Cancel" atau Esc | Folder tetap di tempatnya dan hasil analisis tidak berubah |
| AC-T4 | US-T1 | Berkas besar dan node_modules | Tab "Large files" atau "node_modules" terbuka dan satu baris dipilih | Pengguna memindahkan baris itu | Yang dipindah adalah berkas itu, atau folder node_modules proyek itu (bukan folder proyeknya), lalu barisnya hilang dari tab tersebut |
| AC-T5 | US-T1 | Baris yang tidak bisa dipindah | Baris paling atas (disk) atau baris "Other files and small folders" dipilih | Pengguna melihat tombol | Tombol "Move to Recycle Bin" nonaktif |
| AC-T6 | US-T1 | Disk tanpa Recycle Bin | Folder yang dipilih ada di disk tanpa Recycle Bin | Pengguna menekan "Move" di dialog | Pesan "Could not move it to the Recycle Bin. Nothing was deleted." tampil dan folder tetap di tempatnya |
| AC-T7 | US-T1 | Berkas sedang dipakai atau butuh izin admin | Berkas yang dipilih terkunci oleh aplikasi lain atau milik admin | Pengguna menekan "Move" di dialog | Pesan yang sama dengan AC-T6 tampil, diikuti alasan dari sistem, dan berkas tetap di tempatnya |
| AC-T8 | US-T1 | Sudah tidak ada | Folder yang dipilih sudah dihapus di luar Resik setelah analisis | Pengguna menekan "Move to Recycle Bin", atau "Move" di dialog | Pesan "It is no longer there." tampil dan barisnya hilang dari hasil |
| AC-T9 | US-T2 | Folder sistem ditolak | Folder Windows, Program Files, ProgramData, atau isi di dalamnya dipilih | Pengguna menekan "Move to Recycle Bin" | Pesan "Resik does not move system folders. Use your file manager if you are sure." tampil dan tidak ada dialog konfirmasi |
| AC-T10 | US-T2 | Folder profil dan folder utama ditolak | Folder Users, folder profil, Documents, Downloads, AppData, atau AppData\Local dipilih (bukan isinya) | Pengguna menekan "Move to Recycle Bin" | Pesan "This folder holds other folders you need. Move what is inside it instead." tampil |
| AC-T11 | US-T2 | Pintasan ke tempat lain ditolak | Folder yang dipilih adalah symlink, junction, atau mount point | Pengguna menekan "Move to Recycle Bin" | Pesan "This is a link to another place. Open it in your file manager instead." tampil |
| AC-T12 | US-T2 | Peringatan data aplikasi | Folder di dalam AppData (macOS: ~/Library, Linux: ~/.config atau ~/.local/share) dipilih | Pengguna menekan "Move to Recycle Bin" | Dialog konfirmasi juga menampilkan "Apps keep their settings and data here. Without it, an app may start over or stop working." |
| AC-T13 | US-T2 | Folder Resik sendiri ditolak | Folder program atau folder data Resik dipilih | Pengguna menekan "Move to Recycle Bin" | Pesan "Resik needs this folder. Uninstall Resik to remove it." tampil |

## 5. Pendekatan

Pilihan yang dipertimbangkan:

1. **Recycle Bin lewat crate `trash` 5.4 (dipilih).** Di Windows memakai `ITransferSource::RecycleItem`, yang hanya memindahkan dan gagal bila tidak bisa memindahkan, tidak pernah menghapus permanen. Di Linux mengikuti spesifikasi Trash freedesktop dengan `rename`, di macOS `NSFileManager`/Finder. Catatan: deskripsi crate menyebut "unmaintained"; kodenya kecil dan sudah dibaca untuk tiga OS.
2. Memanggil API tiap OS sendiri. Lebih banyak kode tanpa keuntungan nyata.
3. Hapus permanen dengan pagar Pembersih. Ditolak: melanggar anti-tujuan.

## 6. Rancangan teknis

- Modul `src-tauri/src/trash.rs` dengan pagar `TrashGuard`, terpisah dari pagar Pembersih (7.3), karena aturannya kebalikan: berkas pengguna justru boleh, sedangkan Pembersih melarangnya.
- Pagar menolak, berurutan:
  1. path tidak absolut, berisi `.` atau `..`, atau akar disk;
  2. pohon sistem, di atau di dalamnya: Windows `SystemRoot`, Program Files (ketiga ejaan), `ProgramData`, dan di akar disk mana pun `$Recycle.Bin`, `System Volume Information`, `Recovery`, `pagefile.sys`, `hiberfil.sys`, `swapfile.sys`; macOS dan Linux semua tempat di luar home pengguna dan di luar disk tambahan (`/Volumes/<disk>`, `/media`, `/mnt`, `/run/media`);
  3. folder Resik: folder program (folder `resik.exe`) dan folder data, di atau di dalamnya;
  4. folder induk, hanya folder itu dan induknya: home, folder profil (anak langsung `C:\Users`, `/Users`, `/home`), folder pengguna (Documents, Desktop, Downloads, Pictures, Videos/Movies, Music, OneDrive, Dropbox, lokasi aslinya dari OS), folder data aplikasi (`AppData`, `AppData\Local`, `Roaming`, `LocalLow`, `~/Library`, `~/Library/Application Support`, `~/.config`, `~/.local`, `~/.local/share`, `~/.cache`), dan akar disk tambahan;
  5. symlink, junction, atau mount point.
- Pagar memeriksa path tertulis dan lokasi aslinya (`canonicalize`), seperti pagar Pembersih.
- Perintah `trash_check(path)` hanya memeriksa; `move_to_trash(path)` memeriksa ulang lalu memindahkan. Tidak ada aksi `--elevated`.
- Setiap pemindahan dicatat di log harian (`kind: "trash"`, path, ukuran, hasil).
- `last-scan.json` diperbarui: ukuran terhitung dan folder teratas dikurangi, berkas besar di dalam path dihapus dari daftar.
- UI menghapus baris dari hasil di memori dan mengurangi ukuran induknya (`src/lib/tree.ts`).

## 7. Uji

Otomatis:
- Pagar: setiap jenis path di 6 ditolak dan path di dalam Downloads, Documents, proyek, AppData\Local\X diterima, untuk aturan ketiga OS di setiap runner.
- Pemindahan sungguhan di folder sementara: berkas dan folder hilang dari tempatnya; symlink ditolak dan tujuannya utuh.
- `tree.ts`: baris hilang, induk berkurang, berkas besar dan node_modules di dalamnya ikut hilang.
- CI Windows: berkas uji di disk sistem benar-benar ada di Recycle Bin.

Manual (Fahrudin):
- AC-T1 sampai AC-T3 dan AC-T12 di jendela asli, lalu pulihkan berkas dari Recycle Bin.
