# Resik

Bahasa Indonesia | [English](README.en.md)

Aplikasi gratis dan open source untuk Windows, macOS, dan Linux. Resik menunjukkan apa yang membebani komputer dan apa yang memenuhi disk, membersihkan cache dengan aman, dan memindai virus dengan mesin yang sudah ada di sistem.

![Halaman Ringkasan Resik dengan data contoh](docs/images/ringkasan.png)

*Data contoh.*

## Fitur

| | Windows | macOS | Linux |
|---|---|---|---|
| Pantau CPU, RAM, dan disk | Ada | Ada | Ada |
| Lihat dan akhiri proses | Ada | Ada | Ada |
| Atur aplikasi startup | Ada | Hanya daftar | Ada |
| Analisis isi disk, pindahkan ke Recycle Bin atau Trash | Ada | Ada | Ada |
| Pulihkan atau hapus permanen satu item di Recycle Bin atau Trash | Ada | Belum | Ada |
| Bersihkan cache | Ada | Ada | Ada |
| Pindai virus | Microsoft Defender | ClamAV, bila terpasang | ClamAV, bila terpasang |
| Optimasi | TRIM, hibernasi, komponen Windows lama | Hanya informasi | TRIM |
| Jadwal bersih dan pindai | Ada | Ada | Ada, dengan systemd |

## Yang tidak pernah dilakukan Resik

- Menghapus dokumen, foto, unduhan, atau berkas lain milikmu atas pilihannya sendiri. Pembersih hanya bekerja pada daftar cache yang tetap.
- Menghapus permanen dari Analisis Disk. Yang kamu pilih di sana hanya dipindahkan ke Recycle Bin atau Trash setelah kamu konfirmasi, dan bisa dikembalikan. Hapus permanen hanya ada di halaman Pembersih, untuk satu item yang kamu pilih di dalam Recycle Bin atau Trash dan kamu konfirmasi. Folder sistem dan folder seperti Documents atau AppData tidak bisa dipindahkan.
- Menghapus riwayat, bookmark, login, atau kata sandi browser.
- Mengosongkan Recycle Bin atau Trash tanpa kamu centang sendiri.
- Berjalan terus di latar belakang. Jadwal dijalankan oleh penjadwal sistem, lalu selesai.
- Memakai hak admin diam-diam. Izin diminta per aksi, dan jadwal tidak pernah memakainya.
- Memasang antivirus. Di macOS dan Linux, Resik hanya memakai ClamAV yang sudah kamu pasang.

## Pasang

Unduh dari halaman [Releases](https://github.com/fahroediin/resik/releases). Paketnya belum ditandatangani, jadi sistem akan memberi peringatan saat pertama dibuka. Cocokkan dulu hash berkasmu dengan `SHA256SUMS.txt` di halaman yang sama.

### Windows 10 (1809) ke atas, x64

1. Jalankan `Resik_*_x64-setup.exe`. Hak admin tidak diperlukan.
2. Bila muncul "Windows protected your PC", pilih **More info**, lalu **Run anyway**.

Cek hash di PowerShell:

```powershell
Get-FileHash .\Resik_*_x64-setup.exe
```

### macOS 12 ke atas, Apple Silicon dan Intel

Versi macOS dibangun dan dites otomatis, tetapi **belum diuji manual** di Mac sungguhan. Laporan dari pengguna Mac sangat membantu.

1. Buka berkas `.dmg` dan seret Resik ke Applications.
2. Buka Resik sekali. macOS akan menolaknya.
3. Buka System Settings > Privacy & Security, lalu pilih **Open Anyway**.

### Linux x64

Butuh WebKitGTK 4.1: Ubuntu 22.04, Debian 12, Fedora 38, atau yang lebih baru.

Ubuntu, Debian, dan Mint:

```sh
sudo apt install ./Resik_*_amd64.deb
```

Fedora:

```sh
sudo dnf install ./Resik-*.x86_64.rpm
```

Distro lain:

```sh
chmod +x Resik_*_amd64.AppImage
./Resik_*_amd64.AppImage
```

## Copot

- **Windows:** lewat Settings > Apps. Jadwal Resik ikut dicabut. Centang pilihan hapus data bila pengaturan dan log juga ingin dihapus.
- **macOS dan Linux:** buka Pengaturan di Resik, pilih **Hapus jadwal dan data**, lalu hapus aplikasinya.

## Privasi

Resik tidak mengirim data apa pun. Pengaturan dan log tersimpan di komputermu saja, dan log dihapus setelah 30 hari. Pembaruan definisi virus dilakukan oleh Microsoft Defender atau ClamAV, bukan oleh Resik.

## Code signing policy

Rilis saat ini belum ditandatangani. Semua paket dibangun oleh [GitHub Actions](.github/workflows/release.yml) dari kode di repo ini, dan setiap rilis disetujui manual. Penulis, peninjau, dan pemberi persetujuan rilis: [Fahrudin](https://github.com/fahroediin).

## Pengembangan

Kebutuhan: Rust stable dan Node.js 22. Selain itu, Visual Studio Build Tools di Windows, Xcode Command Line Tools di macOS, dan paket di [ci.yml](.github/workflows/ci.yml) untuk Linux.

```sh
npm install
npm run tauri dev
```

Tes:

```sh
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

Dokumen desain ada di [docs](docs).

## Lisensi

[MIT](LICENSE), Fahrudin.
