Perbaikan untuk Linux dengan ClamAV. Di Windows dan macOS tidak ada perubahan dari 1.0.1. / A fix for Linux with ClamAV. Nothing changes on Windows and macOS since 1.0.1.

- **Pindai Virus (Linux):** tombol perbarui definisi ClamAV kini bekerja walau layanan `clamav-freshclam` berjalan, seperti bawaan Ubuntu. Sebelumnya selalu gagal. / **Virus Scan (Linux):** updating the ClamAV definitions now works while the `clamav-freshclam` service is running, as it does by default on Ubuntu. Before, it always failed.

| OS | Berkas / File |
|---|---|
| Windows 10/11 | `Resik_1.0.2_x64-setup.exe` |
| macOS 12+ (belum diuji manual / not tested by hand) | `Resik_1.0.2_universal.dmg` |
| Linux | `.AppImage`, `.deb`, `.rpm` |

Paket ini belum ditandatangani, jadi Windows SmartScreen dan macOS Gatekeeper akan memberi peringatan. Cocokkan berkasmu dengan `SHA256SUMS.txt`. / These packages are not signed yet, so Windows SmartScreen and macOS Gatekeeper show a warning. Compare your file with `SHA256SUMS.txt`.
