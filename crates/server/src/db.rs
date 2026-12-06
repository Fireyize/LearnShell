//! The SQLite database: one file in the data folder, brought up to date on every start.

use std::path::Path;

use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode},
};

/// The database file inside the data folder.
pub const FILE_NAME: &str = "learnshell.db";

/// Opens the database in `data_dir`, creating the folder and file on first start.
///
/// # Errors
/// If the folder can't be created, the file can't be opened, or a migration fails.
pub async fn open(data_dir: &Path) -> Result<SqlitePool, sqlx::Error> {
    std::fs::create_dir_all(data_dir)?;
    let options = SqliteConnectOptions::new()
        .filename(data_dir.join(FILE_NAME))
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal);
    connect(options).await
}

/// Connects with `options` and applies any pending migrations.
///
/// # Errors
/// If the connection or a migration fails.
pub async fn connect(options: SqliteConnectOptions) -> Result<SqlitePool, sqlx::Error> {
    let pool = SqlitePool::connect_with(options.foreign_keys(true)).await?;
    sqlx::migrate!().run(&pool).await?;
    Ok(pool)
}
