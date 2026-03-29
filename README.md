# FamilyBook

FamilyBook is a native desktop app for genealogy and family tree management, built with Rust and [GPUI](https://gpui.rs/). It is designed to be fast, reliable, and able to sync directly with FamilySearch.

## Key Features

- **Local database:** Fast offline access powered by SQLite.
- **FamilySearch sync:** Download, view, and sync your family tree directly from FamilySearch using OAuth.
- **Modern native UI:** Fully native interface built on GPUI with GPU acceleration.
- **Cross-platform:** Native builds for Windows, macOS, and Linux.
- **Built-in views:** Explore vital records, historical context, DNA data, duplicate management, and media details in one place.

## Downloads

All builds are published on GitHub Releases:
[https://github.com/wilfredor/familybook/releases](https://github.com/wilfredor/familybook/releases)

### Quick Download (Latest Release)

#### Windows

- Installer (`.msi`): [familybook-installer-windows-x86_64.msi](https://github.com/wilfredor/familybook/releases/latest/download/familybook-installer-windows-x86_64.msi)
- Portable (`.zip`): [familybook-windows-x86_64.zip](https://github.com/wilfredor/familybook/releases/latest/download/familybook-windows-x86_64.zip)

#### macOS (Apple Silicon / M1/M2/M3)

- Installer (`.dmg`): [familybook-installer-macos-arm64.dmg](https://github.com/wilfredor/familybook/releases/latest/download/familybook-installer-macos-arm64.dmg)
- App bundle (`.tar.gz`): [familybook-macos-arm64.tar.gz](https://github.com/wilfredor/familybook/releases/latest/download/familybook-macos-arm64.tar.gz)

#### macOS (Intel)

- Installer (`.dmg`): [familybook-installer-macos-x86_64.dmg](https://github.com/wilfredor/familybook/releases/latest/download/familybook-installer-macos-x86_64.dmg)
- App bundle (`.tar.gz`): [familybook-macos-x86_64.tar.gz](https://github.com/wilfredor/familybook/releases/latest/download/familybook-macos-x86_64.tar.gz)

#### Linux (x86_64)

- Debian installer (`.deb`): [familybook-installer-linux-x86_64.deb](https://github.com/wilfredor/familybook/releases/latest/download/familybook-installer-linux-x86_64.deb)
- Binary (`.tar.gz`): [familybook-linux-x86_64.tar.gz](https://github.com/wilfredor/familybook/releases/latest/download/familybook-linux-x86_64.tar.gz)

#### Checksums

- Verification file: [SHA256SUMS.txt](https://github.com/wilfredor/familybook/releases/latest/download/SHA256SUMS.txt)

### Snapshot Note

The links above point to `latest`.
If you are using a specific pre-release snapshot, download it directly from the Releases page:
[https://github.com/wilfredor/familybook/releases](https://github.com/wilfredor/familybook/releases)

## Integrity Verification

After downloading an artifact, verify its checksum with `SHA256SUMS.txt`.

macOS / Linux:

```bash
shasum -a 256 -c SHA256SUMS.txt
```

Windows (PowerShell):

```powershell
Get-FileHash .\familybook-installer-windows-x86_64.msi -Algorithm SHA256
```

Compare the displayed hash with the corresponding value in `SHA256SUMS.txt`.
