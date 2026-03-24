#![cfg_attr(not(test), deny(clippy::expect_used, clippy::unwrap_used))]

use std::path::{Path, PathBuf};

use anyhow::Result;
use clap::Parser;

mod gui;
mod tree_export;

#[derive(Debug, Parser)]
#[command(name = "familybook")]
#[command(about = "FamilyBook – Native desktop app")]
struct Cli {
    #[arg(long, default_value = "output/familybook.sqlite")]
    db_path: PathBuf,

    #[arg(long, default_value = "output/familybook_assets")]
    assets_path: PathBuf,
}

fn main() -> Result<()> {
    // Inicializar logger. Por defecto solo muestra warn+error.
    // Para ver más detalle: RUST_LOG=familybook=debug cargo run
    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Warn)
        .parse_default_env()
        .init();

    let cli = Cli::parse();

    match prepare_database(&cli.db_path) {
        Ok(()) => gui::run(cli.db_path, cli.assets_path),
        Err(err) => {
            eprintln!("failed to initialize database: {err}");
            gui::run_with_error(cli.db_path, cli.assets_path, err.to_string())
        }
    }
}

fn prepare_database(db_path: &Path) -> Result<()> {
    let mut conn = familybook::db::open_connection(db_path)?;
    familybook::db::ensure_schema(&mut conn)?;
    Ok(())
}
