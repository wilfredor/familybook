# FamilyBook

Desktop genealogy app. Rust + GPUI + SQLite. Runs offline, data stored in a single `.fbook` file.

macOS, Windows, Linux.

## Features

- Family tree editor with multiple layouts (standard, fan, landscape, clinical pedigree)
- FamilySearch two-way sync (optional)
- DNA match import: relationship calculation, cluster analysis, conflict detection, common ancestor hypotheses, chromosome/haplogroup/SNP views
- Interactive world map with auto-geocoded birth/death locations
- Media gallery: photos and documents per person
- Anniversary tracker
- PDF/HTML export

## Stack

- **[Rust](https://www.rust-lang.org/)**
- **[GPUI](https://gpui.rs)** — GPU-accelerated UI framework from [Zed](https://zed.dev)
- **SQLite** — single local DB inside `.fbook` package
- **[FamilySearch API](https://www.familysearch.org/developers/)**

## Build

Requires [Rust](https://rustup.rs/) stable 1.76+ and a C compiler.

**macOS**
```bash
brew install sqlite
git clone https://github.com/wilfredor/familybook
cd familybook
cargo build --release
```

**Ubuntu / Debian**
```bash
sudo apt install libsqlite3-dev pkg-config cmake
git clone https://github.com/wilfredor/familybook
cd familybook
cargo build --release
```

**Windows**
```powershell
git clone https://github.com/wilfredor/familybook
cd familybook
cargo build --release
```

Binary at `target/release/familybook`.
