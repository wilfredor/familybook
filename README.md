# FamilyBook

FamilyBook is a desktop app for building and exploring your family tree. It runs entirely on your computer — no subscriptions, no cloud accounts required.

## What it does

**Build your family tree** — Add people, relationships, dates, and places. Navigate between relatives, attach photos, and write notes and sources for each person. The tree can be viewed in several layouts: standard, fan, landscape, and clinical pedigree symbols.

**Sync with FamilySearch** — Connect your FamilySearch account to pull in records, photos, and family data. Changes sync both ways, and you stay in control of what gets updated.

**Explore DNA matches** — Import raw DNA data and see how your matches connect to your tree. FamilyBook calculates likely relationships, groups matches into clusters, detects conflicts between DNA evidence and your tree, and proposes common ancestor hypotheses. Chromosome, haplogroup, and SNP views are included.

**World map** — See where your ancestors were born and died on an interactive map. Locations are geocoded automatically in the background.

**Media gallery** — Attach photos and documents to each person. Set a profile photo and browse all media in a gallery view.

**Anniversaries** — A dedicated view shows upcoming birthdays and anniversaries across your tree.

**Export** — Generate a family book in PDF or HTML format to share with relatives.

## Your data stays yours

Everything is stored in a single `.fbook` file on your computer. There is no required account and no data is sent anywhere without your explicit action. Backups can be exported at any time.

## Platforms

macOS, Windows, and Linux.

## Built with

- **[Rust](https://www.rust-lang.org/)** — the entire application is written in Rust.
- **[GPUI](https://gpui.rs)** — the GPU-accelerated UI framework that powers [Zed](https://zed.dev).
- **SQLite** — all data is stored locally in a single database file inside the `.fbook` package.
- **[FamilySearch API](https://www.familysearch.org/developers/)** — for optional two-way sync.

## Building from source

You need [Rust](https://rustup.rs/) (stable, 1.76 or newer) and a C compiler.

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

The binary is at `target/release/familybook`.
