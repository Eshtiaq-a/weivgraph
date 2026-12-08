//! One SQLite file is the workspace. The schema has no `workspaces` table.
//! `PRAGMA foreign_keys = ON` is set on every connection. The runner applies
//! `migrations/0001_init.sql` and then inserts version `1` into `schema_migrations`.

pub(crate) mod ids;
pub(crate) mod jsonutil;
mod migrate;
pub(crate) mod model;
pub(crate) mod repo;
pub(crate) mod time;

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::error::AppError;
use crate::limits;

pub struct Workspace {
    conn: Connection,
}

impl Workspace {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| AppError::io(format!("create database directory: {err}")))?;
            }
        }
        let mut conn = Connection::open(path).map_err(map_db)?;
        prepare(&mut conn)?;
        Ok(Self { conn })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn open_in_memory() -> Result<Self, AppError> {
        let mut conn = Connection::open_in_memory().map_err(map_db)?;
        prepare(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    pub fn connection_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }
}

pub fn workspace_database_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join(limits::DATABASE_FILE_NAME)
}

fn prepare(conn: &mut Connection) -> Result<(), AppError> {
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(map_db)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))
        .map_err(map_db)?;
    migrate::migrate(conn)?;
    let foreign_keys: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .map_err(map_db)?;
    if foreign_keys != 1 {
        return Err(AppError::database("foreign keys are not enabled"));
    }
    let info = repo::workspace::info(conn)?;
    if info.schema_version != migrate::SCHEMA_VERSION {
        return Err(AppError::database(
            "schema migration did not record version 1",
        ));
    }
    Ok(())
}

pub(crate) fn map_db(err: rusqlite::Error) -> AppError {
    if let rusqlite::Error::SqliteFailure(code, _) = &err {
        let extended = code.extended_code;
        if extended == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE
            || extended == rusqlite::ffi::SQLITE_CONSTRAINT_PRIMARYKEY
        {
            return AppError::conflict("unique constraint failed");
        }
        if extended == rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY {
            return AppError::invariant("foreign key constraint failed");
        }
        if extended == rusqlite::ffi::SQLITE_CONSTRAINT_CHECK {
            return AppError::validation("check constraint failed");
        }
    }
    let mut message = err.to_string();
    if limits::char_len(&message) > 500 {
        message = message.chars().take(500).collect();
    }
    AppError::database(message)
}

#[cfg(test)]
mod tests;
