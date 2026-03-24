use anyhow::Result;
use rusqlite::Connection;

pub fn export_gedcom(conn: &Connection) -> Result<Vec<u8>> {
    crate::db::export::export_gedcom(conn)
}
