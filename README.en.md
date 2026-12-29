# Resik

[Bahasa Indonesia](README.md) | English

A free, open source app for Windows, macOS and Linux. Resik shows what slows the computer down and what fills the disk, cleans caches safely, and scans for viruses with the engine your system already has. The name is Javanese for "clean".

![The Resik overview page with sample data](docs/images/overview.png)

*Sample data.*

## Features

| | Windows | macOS | Linux |
|---|---|---|---|
| Watch CPU, RAM and disks | Yes | Yes | Yes |
| List and end processes | Yes | Yes | Yes |
| Manage startup apps | Yes | List only | Yes |
| See what fills the disk, move it to the Recycle Bin or Trash | Yes | Yes | Yes |
| Restore or permanently delete one item in the Recycle Bin or Trash | Yes | Not yet | Yes |
| Clean caches | Yes | Yes | Yes |
| Scan for viruses | Microsoft Defender | ClamAV, if installed | ClamAV, if installed |
| Optimize | TRIM, hibernation, old Windows components | Information only | TRIM |
| Scheduled cleaning and scans | Yes | Yes | Yes, with systemd |

## What Resik never does

- Delete your documents, photos, downloads or other files on its own. The cleaner only works on a fixed list of caches.
- Delete for good from Disk Analysis. What you pick there only goes to the Recycle Bin or Trash after you confirm, and you can restore it. Permanent deletion is only on the Cleaner page, for one item you pick inside the Recycle Bin or Trash and confirm. System folders and folders such as Documents or AppData cannot be moved.
- Delete browser history, bookmarks, logins or passwords.
- Empty the Recycle Bin or Trash unless you tick it yourself.
- Keep running in the background. The system's scheduler starts a planned job, and the job ends.
- Use admin rights quietly. It asks for each action, and schedules never use them.
- Install an antivirus. On macOS and Linux, Resik only uses ClamAV if you installed it.

## Install

Download from [Releases](https://github.com/fahroediin/resik/releases). The packages are not signed yet, so your system warns you the first time. Compare the hash of your file with `SHA256SUMS.txt` on the same page first.

### Windows 10 (1809) or later, x64

1. Run `Resik_*_x64-setup.exe`. It needs no admin rights.
2. If "Windows protected your PC" appears, choose **More info**, then **Run anyway**.

Check the hash in PowerShell:

```powershell
Get-FileHash .\Resik_*_x64-setup.exe
```

### macOS 12 or later, Apple Silicon and Intel

The macOS version is built and tested automatically, but **not tested by hand** on a real Mac. Reports from Mac users are very welcome.

1. Open the `.dmg` and drag Resik to Applications.
2. Open Resik once. macOS refuses it.
3. Open System Settings > Privacy & Security and choose **Open Anyway**.

### Linux x64

Needs WebKitGTK 4.1: Ubuntu 22.04, Debian 12, Fedora 38, or later.

Ubuntu, Debian and Mint:

```sh
sudo apt install ./Resik_*_amd64.deb
```

Fedora:

```sh
sudo dnf install ./Resik-*.x86_64.rpm
```

Other distributions:

```sh
chmod +x Resik_*_amd64.AppImage
./Resik_*_amd64.AppImage
```

## Uninstall

- **Windows:** in Settings > Apps. Resik's schedules go with it. Tick the option to delete the data if you want the settings and logs gone too.
- **macOS and Linux:** open Settings in Resik, choose **Remove schedules and data**, then delete the app.

## Privacy

Resik sends no data anywhere. Settings and logs stay on your computer, and logs are deleted after 30 days. Microsoft Defender or ClamAV updates the virus definitions, not Resik.

## Code signing policy

Releases are not signed yet. [GitHub Actions](.github/workflows/release.yml) builds every package from the code in this repository, and each release is approved by hand. Author, reviewer and release approver: [Fahrudin](https://github.com/fahroediin).

## Development

You need Rust stable and Node.js 22, plus Visual Studio Build Tools on Windows, Xcode Command Line Tools on macOS, and the packages in [ci.yml](.github/workflows/ci.yml) on Linux.

```sh
npm install
npm run tauri dev
```

Tests:

```sh
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

The design documents, in Indonesian, are in [docs](docs).

## License

[MIT](LICENSE), Fahrudin.
