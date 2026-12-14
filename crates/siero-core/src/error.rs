use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("file error: {0}")]
    Io(#[from] std::io::Error),

    #[error("data pack uses schema {found}, this version of SIERO expects {expected}")]
    PackSchemaMismatch { found: u32, expected: u32 },
}

pub type Result<T> = std::result::Result<T, Error>;
