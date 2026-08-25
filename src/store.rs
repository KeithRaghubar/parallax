//! SQLite-backed run store.
//!
//! Frame series are stored as one zstd-compressed blob per run rather than a
//! row per frame: a 60s run at 165Hz is ~10k frames, and a per-frame table
//! would be large and slow to aggregate for no benefit, since the series is
//! always read whole.

use anyhow::Result;
use std::path::Path;

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS env (
    id              INTEGER PRIMARY KEY,
    kernel          TEXT NOT NULL,
    mesa            TEXT NOT NULL,
    gpu             TEXT NOT NULL,
    driver          TEXT NOT NULL,
    governor        TEXT NOT NULL,
    mode            TEXT NOT NULL,
    refresh_hz      REAL NOT NULL,
    vrr             INTEGER NOT NULL,
    fingerprint     TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS run (
    id              INTEGER PRIMARY KEY,
    label           TEXT NOT NULL,
    scenario        TEXT NOT NULL,
    started_at      TEXT NOT NULL,
    duration_secs   INTEGER NOT NULL,
    env_id          INTEGER NOT NULL REFERENCES env(id),
    notes           TEXT
);

CREATE TABLE IF NOT EXISTS package_state (
    run_id          INTEGER NOT NULL REFERENCES run(id),
    pkgname         TEXT NOT NULL,
    pkgver          TEXT NOT NULL,
    origin          TEXT NOT NULL,
    rustc           TEXT,
    cc              TEXT,
    linker          TEXT,
    PRIMARY KEY (run_id, pkgname)
);

CREATE TABLE IF NOT EXISTS frames (
    run_id          INTEGER PRIMARY KEY REFERENCES run(id),
    series_blob     BLOB NOT NULL,
    n_frames        INTEGER NOT NULL,
    discarded       INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS startup (
    run_id          INTEGER NOT NULL REFERENCES run(id),
    app             TEXT NOT NULL,
    exec_to_map_ms  REAL NOT NULL,
    iteration       INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS run_label_idx ON run(label);
"#;

pub struct Store {
    pub conn: rusqlite::Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = rusqlite::Connection::open(path)?;
        conn.execute_batch(SCHEMA)?;
        Ok(Store { conn })
    }
}
