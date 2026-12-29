# Copot Aplikasi - Desain

Penulis: Fahrudin
Tanggal: 2026-12-29
Versi tujuan: 1.2.0, Windows
Status: disetujui 2026-12-29

## 1. Maksud

Aplikasi yang tidak lagi dipakai sering menjadi penyebab disk penuh, dan foldernya sengaja ditolak oleh "Pindahkan ke Recycle Bin" karena menghapus folder program secara langsung meninggalkan aplikasi yang rusak. Fitur ini memberi jalan yang benar: Resik menjalankan uninstaller resmi aplikasi, memeriksa hasilnya, lalu menunjukkan folder yang mungkin tertinggal.

## 2. Tujuan dan batas

Tujuan:
- Menemukan aplikasi yang memakan banyak ruang dan mencopotnya satu per satu.
- Menunjukkan sisa folder tanpa memutuskan sendiri mana yang dibuang.

Bukan tujuan:
- Membersihkan registry, mencopot paksa, mencopot banyak aplikasi sekaligus, atau mencopot secara terjadwal.
- macOS dan Linux di versi ini. Halamannya tidak tampil di sana.

Anti-tujuan (gagal walau berfungsi):
- Komponen yang dipakai aplikasi lain ikut tercopot.
- Resik menyatakan aplikasi tercopot padahal belum.
- Folder dibuang hanya karena namanya mirip.

## 3. User Story

| ID | User Story |
|---|---|
| US-U1 | Sebagai pengguna yang disknya hampir penuh, saya ingin mengetahui aplikasi mana yang paling banyak memakan ruang, agar saya memutuskan mana yang tidak perlu lagi. |
| US-U2 | Sebagai pengguna, saya ingin mencopot aplikasi yang tidak saya pakai, agar ruang disk kembali tanpa merusak aplikasi lain. |
| US-U3 | Sebagai pengguna, saya ingin membuang folder yang ditinggalkan aplikasi yang sudah dicopot, agar ruangnya tidak terus terpakai. |

## 4. Acceptance Criteria

Teks dalam tanda kutip adalah teks di layar dalam bahasa Inggris.

| AC | US | Skenario | GIVEN | WHEN | THEN |
|---|---|---|---|---|---|
| AC-U1 | US-U1 | Melihat aplikasi terpasang | Komputer memiliki aplikasi desktop dan Microsoft Store | Pengguna memilih menu "Apps" | Daftar menampilkan nama, penerbit, versi, tanggal pasang, dan ukuran, dari yang terbesar |
| AC-U2 | US-U1 | Ukuran tidak diketahui | Sebuah aplikasi tidak mencatat ukurannya | Pengguna memilih menu "Apps" | Kolom ukuran aplikasi itu menampilkan "Unknown" dan barisnya berada di bawah aplikasi yang ukurannya diketahui |
| AC-U3 | US-U1 | Mencari aplikasi | Daftar aplikasi tampil | Pengguna mengetik sebagian nama atau penerbit di kotak pencarian | Hanya aplikasi yang cocok yang tampil |
| AC-U4 | US-U2 | Konfirmasi sebelum mencopot | Satu aplikasi desktop dipilih | Pengguna menekan "Uninstall" | Dialog "Uninstall Contoh App?" tampil dengan penerbit, versi, dan teks "Its own uninstaller will open. Save your work in the app first." |
| AC-U5 | US-U2 | Membatalkan sebelum uninstaller terbuka | Dialog konfirmasi tampil | Pengguna menekan "Cancel" atau Esc | Uninstaller tidak terbuka dan aplikasi tetap ada di daftar |
| AC-U6 | US-U2 | Aplikasi berhasil dicopot | Uninstaller aplikasi terbuka dari Resik | Pengguna menyelesaikan uninstaller itu | Aplikasi hilang dari daftar dan pesan "Contoh App was uninstalled." tampil |
| AC-U7 | US-U2 | Uninstaller ditutup sebelum selesai | Uninstaller aplikasi terbuka dari Resik | Pengguna menutup uninstaller itu tanpa mencopot | Aplikasi tetap di daftar dan pesan "Contoh App is still installed." tampil dengan tombol "Check again" |
| AC-U8 | US-U2 | Izin admin ditolak | Uninstaller aplikasi meminta izin admin | Pengguna memilih "No" di dialog Windows | Aplikasi tetap di daftar dan pesan "Contoh App is still installed." tampil |
| AC-U9 | US-U2 | Uninstaller tidak ditemukan | Berkas uninstaller aplikasi sudah hilang | Pengguna menekan "Uninstall" di dialog | Pesan "The uninstaller of Contoh App is missing. Try installing the app again, then uninstall it." tampil |
| AC-U10 | US-U2 | Aplikasi Microsoft Store | Satu aplikasi Store dipilih | Pengguna menekan "Uninstall" | Dialog menampilkan "Its settings and data on this computer will be deleted too." |
| AC-U11 | US-U2 | Komponen bersama dikunci | Daftar memuat runtime seperti Visual C++, .NET, atau WebView2 | Pengguna memilih baris komponen itu | Tombol "Uninstall" nonaktif dan teks "Other apps need this" tampil |
| AC-U12 | US-U3 | Sisa folder ditemukan | Aplikasi baru saja dicopot dan foldernya masih ada di AppData | Pengguna menekan "Look for leftovers" | Daftar folder tampil dengan lokasi dan ukuran, tanpa ada yang tercentang, bersama teks "These folders match by name. They may hold your data." |
| AC-U13 | US-U3 | Membuang sisa folder | Satu folder sisa dicentang | Pengguna menekan "Move to Recycle Bin", lalu "Move" di dialog | Folder itu ada di Recycle Bin dan yang tidak dicentang tetap di tempatnya |
| AC-U14 | US-U3 | Tidak ada sisa folder | Aplikasi yang dicopot tidak meninggalkan folder | Pengguna menekan "Look for leftovers" | Teks "No leftover folders found" tampil |
| AC-U15 | US-U3 | Folder yang juga cocok dengan aplikasi lain | Penerbit yang sama masih punya aplikasi lain yang terpasang | Pengguna menekan "Look for leftovers" | Folder dengan nama penerbit itu tidak ada di daftar sisa |

## 5. Pendekatan

1. **Menjalankan uninstaller resmi, lalu memeriksa sendiri (dipilih).** Paling aman karena pembuat aplikasi yang tahu apa yang harus dibuang.
2. Membuka halaman Installed apps di Windows Settings. Paling ringan, tetapi tidak menambah apa-apa: tidak ada pemeriksaan hasil dan sisa folder.
3. Memakai `winget uninstall`. Tidak tersedia di semua komputer, dan aplikasi yang tidak dikenali winget tetap butuh cara 1.

## 6. Rancangan teknis

Pemeriksaan di satu laptop Windows 11 pada 2026-12-29 (365 entri uninstall di registry, 98 tampil setelah komponen sistem disaring) menjadi dasar beberapa keputusan: 32 tanpa ukuran, 48 tanpa tanggal, 51 tanpa lokasi pasang, dan 29 berupa paket MSI.

- **Daftar desktop:** kunci registry Uninstall di HKLM (64-bit dan 32-bit) dan HKCU. Entri `SystemComponent`, turunan pembaruan, dan tanpa nama tidak ditampilkan. Entri `NoRemove` dikunci.
- **Daftar Store:** API paket Windows untuk pengguna ini, tanpa framework, paket sistem, dan paket yang tidak boleh dicopot.
- **Ukuran:** dari catatan aplikasi, ditandai perkiraan. Bila tidak ada tetapi lokasi pasangnya tercatat, ukurannya dihitung di latar belakang.
- **Dikunci:** runtime dan driver berdasarkan daftar tetap (Visual C++ Redistributable, .NET, WebView2, driver perangkat). WebView2 juga dibutuhkan Resik sendiri. Resik tidak ditampilkan di daftar.
- **Menjalankan:** UI hanya mengirim id entri. Sisi Rust membaca ulang perintahnya dari registry dan menjalankannya langsung, tanpa lewat `cmd`, dan tanpa hak admin; bila perlu, uninstaller itu sendiri yang memunculkan izin Windows. Untuk MSI, `msiexec /x {kode produk}` dipakai karena perintah yang tercatat sering `/I`, yang membuka menu ubah atau perbaiki. Mode senyap tidak dipakai.
- **Selesai atau belum:** banyak uninstaller menyalin dirinya ke folder sementara lalu langsung keluar, sehingga kode keluar tidak bisa dipercaya. Resik memantau apakah entri registry aplikasi masih ada. Bila masih ada setelah proses uninstaller berakhir, tampil "is still installed" dengan "Check again".
- **Sisa folder:** hanya folder tingkat pertama di AppData\Local, Roaming, dan LocalLow, atau satu tingkat di dalam folder penerbitnya, yang namanya sama persis dengan nama aplikasi (tanpa nomor versi). Folder yang juga cocok dengan aplikasi terpasang lain tidak ditampilkan. Pemindahan memakai `TrashGuard` yang sudah ada. Sisa di Program Files dan ProgramData tidak dibuang karena pagar itu menolaknya.
- **Log harian:** `kind: "uninstall"`, nama, versi, dan hasil.

## 7. Uji

Otomatis:
- Memecah perintah uninstall: dengan tanda kutip, tanpa tanda kutip dengan spasi di path, MSI `/I` menjadi `/x`, dan perintah kosong.
- Penyaringan entri dan kunci komponen bersama memakai contoh registry.
- Pencocokan sisa folder, termasuk nama yang hanya mirip dan folder penerbit bersama.
- CI Windows: pasang satu aplikasi uji, copot lewat Resik, dan pastikan entrinya hilang.

Manual (Fahrudin): AC-U1, AC-U4 sampai AC-U8, AC-U12, dan AC-U13 dengan aplikasi yang memang ingin dicopot.

## 8. Risiko

- Daftar runtime dan driver yang dikunci tidak akan lengkap. Yang tidak dikenali tetap bisa dicopot, sama seperti di Windows Settings.
- Beberapa uninstaller membuka browser atau menawarkan hal lain. Itu perilaku aplikasinya dan tidak dicegah Resik.
