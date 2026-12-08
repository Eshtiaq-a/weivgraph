use rusqlite::Connection;

use crate::db::time::now_timestamp;
use crate::error::AppError;

use super::map_db;

/// Contract migration. The SQL file creates the tables and does not insert a row.
const MIGRATION_SQL: &str = include_str!("../../migrations/0001_init.sql");
pub const SCHEMA_VERSION: i64 = 1;

pub fn migrate(conn: &mut Connection) -> Result<(), AppError> {
    match current_version(conn)? {
        Some(version) if version == SCHEMA_VERSION => Ok(()),
        Some(version) => Err(AppError::unsupported(format!(
            "unsupported schema version {version}"
        ))),
        None => apply(conn),
    }
}

fn current_version(conn: &Connection) -> Result<Option<i64>, AppError> {
    if !table_exists(conn, "schema_migrations")? {
        return Ok(None);
    }
    let version: Option<i64> = conn
        .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .map_err(map_db)?;
    match version {
        Some(version) => Ok(Some(version)),
        None => Err(AppError::database(
            "schema_migrations has no applied version",
        )),
    }
}

fn table_exists(conn: &Connection, name: &str) -> Result<bool, AppError> {
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [name],
            |row| row.get(0),
        )
        .map_err(map_db)?;
    Ok(count > 0)
}

fn apply(conn: &mut Connection) -> Result<(), AppError> {
    let tx = conn.transaction().map_err(map_db)?;
    tx.execute_batch(MIGRATION_SQL).map_err(map_db)?;
    tx.execute(
        "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
        rusqlite::params![SCHEMA_VERSION, now_timestamp()],
    )
    .map_err(map_db)?;
    tx.commit().map_err(map_db)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sql_file_does_not_insert_the_migration_row() {
        let sql = MIGRATION_SQL.to_ascii_lowercase();
        assert!(
            !sql.contains("insert into schema_migrations"),
            "the runner inserts version 1 after the file applies"
        );
    }
}
