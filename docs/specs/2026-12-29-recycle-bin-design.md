# Isi Recycle Bin: Pulihkan dan Hapus Permanen - Desain

Penulis: Fahrudin
Tanggal: 2026-12-29
Versi tujuan: 1.1.0 (bersama "Pindahkan ke Recycle Bin")
Status: disetujui 2026-12-29
Lanjutan dari: `2026-12-21-move-to-trash-design.md`

## 1. Maksud

Item yang dipindahkan dari Analisis Disk masih memakan ruang sampai Recycle Bin dikosongkan. Sekarang Resik hanya menyediakan "kosongkan semua" di Pembersih. Fitur ini menampilkan isi Recycle Bin di dalam Resik, supaya pengguna menghapus permanen satu item saja atau memulihkannya, tanpa membuka File Explorer.

Hapus permanen hanya berlaku untuk item yang sudah ada di Recycle Bin. Dari Analisis Disk tetap dua langkah: pindahkan dulu, lalu hapus permanen. Dengan begitu salah pilih masih punya satu kesempatan untuk dipulihkan.

## 2. Tujuan dan batas

Tujuan:
- Melihat isi Recycle Bin dengan ukuran dan lokasi asalnya.
- Menghapus permanen satu item, atau memulihkannya ke tempat asal.

Bukan tujuan:
- Hapus permanen langsung dari Analisis Disk.
- Memilih banyak item. Untuk semuanya, "kosongkan" di Pembersih tetap dipakai.
- Hapus permanen terjadwal. Jadwal tidak pernah menyentuh Recycle Bin.
- Penghapusan aman (menimpa isi berkas).

Anti-tujuan (gagal walau berfungsi):
- Berkas di luar Recycle Bin terhapus permanen.
- Item lain ikut terhapus.
- Pemulihan menimpa berkas yang sudah ada di tempat asal.

## 3. User Story

| ID | User Story |
|---|---|
| US-T3 | Sebagai pengguna yang disknya hampir penuh, saya ingin menghapus permanen item tertentu di Recycle Bin, agar ruang disk kembali saat itu juga tanpa kehilangan item lain. |
| US-T4 | Sebagai pengguna, saya ingin memulihkan item yang salah saya buang, agar berkas itu kembali ke tempat asalnya. |

## 4. Acceptance Criteria

Teks dalam tanda kutip adalah teks di layar dalam bahasa Inggris. Di Linux, "Recycle Bin" menjadi "Trash".

| AC | US | Skenario | GIVEN | WHEN | THEN |
|---|---|---|---|---|---|
| AC-T14 | US-T3 | Melihat isi Recycle Bin | Recycle Bin berisi beberapa item | Pengguna memilih tab "Recycle Bin" di halaman Cleaner | Daftar menampilkan nama, lokasi asal, tanggal dibuang, dan ukuran tiap item, dari yang terbesar |
| AC-T15 | US-T3 | Membuka isi Recycle Bin setelah memindahkan item | Pesan berhasil dipindahkan tampil di Disk Analysis | Pengguna menekan "Open Recycle Bin" di pesan itu | Tab "Recycle Bin" tampil dengan item tersebut terpilih |
| AC-T16 | US-T3 | Konfirmasi hapus permanen | Satu item dipilih di tab "Recycle Bin" | Pengguna menekan "Delete permanently" | Dialog "Delete old.iso permanently?" tampil dengan ukuran, lokasi asal, dan teks "It cannot be restored after this." |
| AC-T17 | US-T3 | Item terhapus dan ruang kembali | Dialog hapus permanen tampil | Pengguna menekan "Delete permanently" di dialog | Item hilang dari daftar, item lain tetap ada, dan pesan "old.iso was deleted permanently." tampil |
| AC-T18 | US-T3 | Membatalkan hapus permanen | Dialog hapus permanen tampil | Pengguna menekan "Cancel" atau Esc | Item tetap ada di Recycle Bin |
| AC-T19 | US-T3 | Folder hanya terhapus sebagian | Sebuah folder di Recycle Bin berisi berkas yang dikunci aplikasi lain | Pengguna menekan "Delete permanently" di dialog | Pesan "Some files could not be deleted because they are in use." tampil dan daftar menunjukkan yang masih tersisa |
| AC-T20 | US-T3 | Item sudah tidak ada | Item yang dipilih sudah dihapus lewat File Explorer | Pengguna menekan "Delete permanently" di dialog | Pesan "It is no longer in the Recycle Bin." tampil dan daftar diperbarui |
| AC-T21 | US-T3 | Recycle Bin kosong | Recycle Bin tidak berisi apa pun | Pengguna memilih tab "Recycle Bin" | Teks "The Recycle Bin is empty" tampil tanpa tombol aksi |
| AC-T22 | US-T4 | Memulihkan item | Satu item dipilih dan tempat asalnya masih kosong | Pengguna menekan "Restore" | Item kembali ke lokasi asalnya, hilang dari daftar, dan pesan "old.iso was restored to C:\Users\budi\Downloads." tampil |
| AC-T23 | US-T4 | Tempat asal sudah terisi | Di lokasi asal sudah ada berkas dengan nama yang sama | Pengguna menekan "Restore" | Pesan "There is already an item with this name in the original folder. Nothing was replaced." tampil dan item tetap di Recycle Bin |
| AC-T24 | US-T4 | Folder asal sudah tidak ada | Folder tempat item itu berasal sudah dihapus | Pengguna menekan "Restore" | Pesan "The original folder no longer exists. Nothing was restored." tampil dan item tetap di Recycle Bin |

## 5. Pendekatan

1. **Tab "Recycle Bin" di halaman Pembersih (dipilih).** Recycle Bin sudah menjadi bagian Pembersih, dan tab ini bisa dibuka tanpa menjalankan analisis.
2. Tab keempat di Analisis Disk. Ditolak: tab di sana baru ada setelah analisis yang memakan 1-3 menit.
3. Tombol "Hapus permanen" langsung di Analisis Disk. Ditolak: satu salah klik tidak bisa diperbaiki.

## 6. Rancangan teknis

- Windows dan Linux: crate `trash` yang sudah dipakai menyediakan daftar, hapus permanen, dan pulihkan (`trash::os_limited`).
- macOS: crate itu tidak menyediakan daftar isi Trash, dan membaca `~/.Trash` butuh Full Disk Access. Tab ini tidak tampil di macOS; pesan berhasil dipindahkan tidak punya tombol "Open Trash". "Kosongkan Trash" di Pembersih tetap ada.
- UI hanya mengirim id item. Sisi Rust membaca ulang daftar Recycle Bin dan menolak id yang tidak ada di sana, jadi path bebas tidak pernah bisa dihapus.
- Crate hanya memberi jumlah isi untuk folder, bukan ukurannya. Ukuran folder dihitung sendiri di latar belakang; sampai selesai kolomnya menampilkan "...".
- Sebelum memulihkan, Resik memeriksa bahwa folder asal ada dan nama itu belum dipakai. Crate memeriksa sekali lagi tepat sebelum memindahkan; di antara pemeriksaan itu dan pemindahannya masih ada celah sangat singkat yang tidak bisa ditutup dari Resik.
- Setelah menghapus, daftar dibaca ulang. Pesan berhasil hanya tampil bila item memang sudah tidak ada.
- Di Linux berkas yang sedang dibuka tetap bisa dihapus, jadi kegagalan di sana biasanya soal izin. Pesannya "Not all of it could be deleted." disertai alasan dari sistem, bukan pesan AC-T19.
- Log harian mencatat `kind: "bin"`, aksi, lokasi asal, ukuran, dan hasil.
- README dua bahasa, "Yang tidak pernah dilakukan Resik", diubah: hapus permanen hanya untuk item yang dipilih pengguna di Recycle Bin dan dikonfirmasi.

## 7. Uji

Otomatis:
- Id yang tidak ada di Recycle Bin ditolak, termasuk path berkas biasa.
- CI Windows dan Linux: dua item uji dibuang, satu dihapus permanen, satunya masih ada lalu dipulihkan dengan isi yang sama.
- CI Windows: folder berisi satu berkas terkunci tetap terdaftar di Recycle Bin setelah hapus permanen gagal sebagian.
- Pemulihan ke tempat yang sudah terisi tidak menimpa berkas di sana.

Manual (Fahrudin): AC-T14 sampai AC-T18 dan AC-T22 memakai berkas uji di jendela asli.
