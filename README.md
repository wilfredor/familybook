# FamilyBook

FamilyBook is a native desktop genealogy app built with Rust and [GPUI](https://gpui.rs). It provides fast offline access to your family tree with direct FamilySearch sync, DNA analysis tools, and a fully GPU-accelerated UI.

## Key Features

- **Local-first database:** All data stored in SQLite — works completely offline.
- **FamilySearch sync:** OAuth-authenticated two-way sync with FamilySearch.
- **DNA analysis:** Import raw DNA files, explore chromosome matches, SNP annotations, kinship probabilities, and haplogroups.
- **Modern native UI:** GPU-accelerated interface built on GPUI (the same framework powering [Zed](https://zed.dev)).
- **Cross-platform:** Tested on macOS (Apple Silicon + Intel), Windows 10/11, and Linux (x86_64).

## Architecture

```
src/
├── db/           — SQLite layer (rusqlite, migrations, connection pool)
├── dna/          — DNA algorithms (kinship, scoring, clustering, haplotypes)
├── gui/          — GPUI views, update dispatcher, app wiring
├── sync/         — FamilySearch API client, queue, retry logic
└── fbook/        — Book export (PDF/HTML generation)
```

**Key crates:** `gpui`, `rusqlite`, `tokio`, `reqwest`, `deadpool-sqlite`, `tracing`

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

## Building from Source

**Prerequisites:** Rust stable (≥ 1.76), system C compiler, SQLite dev headers.

```bash
# macOS (Homebrew)
brew install sqlite

# Ubuntu / Debian
sudo apt install libsqlite3-dev

# Clone and build
git clone https://github.com/wilfredor/familybook
cd familybook
cargo build --release
```

The binary is at `target/release/familybook`.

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
