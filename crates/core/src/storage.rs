use std::{
    fs::{self, File, OpenOptions},
    path::Path,
};

use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};

use super::{Config, Session};

pub(super) struct Storage {
    db: Connection,
    // Held until SQLite closes. Another instance must never recover a live timer.
    _lock: File,
}

impl Storage {
    pub fn open(path: &Path) -> Result<(Self, Config)> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut lock_path = path.as_os_str().to_owned();
        lock_path.push(".lock");
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        lock.try_lock()
            .context("Cannot lock local data. Is Clutch already running?")?;
        let mut db = Connection::open(path)?;
        let tx = db.transaction()?;
        let version: u32 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
        ensure!(
            version <= 1,
            "This database needs a newer version of Clutch"
        );
        if version == 0 {
            tx.execute_batch(include_str!("schema.sql"))?;
        }
        let json: Option<String> = tx
            .query_row("SELECT value FROM settings WHERE id = 1", [], |row| {
                row.get(0)
            })
            .optional()?;
        let config: Config = json
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .context("Invalid saved settings")?
            .unwrap_or_default();
        config.validate()?;
        // Interrupted sessions end at their last checkpoint. Time spent away
        // from Clutch never contributes to a recovered record.
        tx.execute(
            "UPDATE sessions SET active = 0, recovered = 1 WHERE active = 1",
            [],
        )?;
        tx.commit()?;
        Ok((Self { db, _lock: lock }, config))
    }

    fn elapsed(db: &Connection, session: &Session, active: bool) -> Result<()> {
        let count = db.execute(
            "UPDATE sessions SET duration_secs = ?1, focus_secs = ?2, active = ?3 WHERE active = 1",
            params![session.duration_secs, session.focus_secs, active],
        )?;
        ensure!(count == 1, "Expected one open session");
        Ok(())
    }

    pub fn checkpoint(&self, session: &Session) -> Result<()> {
        Self::elapsed(&self.db, session, true)
    }

    pub fn save(
        &mut self,
        config: Option<&Config>,
        closing: Option<&Session>,
        starting: Option<&Session>,
    ) -> Result<()> {
        let tx = self.db.transaction()?;
        if let Some(config) = config {
            tx.execute(
                "INSERT INTO settings (id, value) VALUES (1, ?1)
                 ON CONFLICT(id) DO UPDATE SET value = excluded.value",
                [serde_json::to_string(config)?],
            )?;
        }
        if let Some(session) = closing {
            Self::elapsed(&tx, session, false)?;
        }
        if let Some(session) = starting {
            tx.execute(
                "INSERT INTO sessions (game, started_at, manual) VALUES (?1, ?2, ?3)",
                params![session.game, session.started_at, session.manual],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn history(&self) -> Result<Vec<Session>> {
        let mut query = self.db.prepare(
            "SELECT game, started_at, duration_secs, focus_secs, manual, recovered
             FROM sessions WHERE active = 0 ORDER BY id DESC",
        )?;
        let sessions = query.query_map([], |row| {
            Ok(Session {
                game: row.get(0)?,
                started_at: row.get(1)?,
                duration_secs: row.get(2)?,
                focus_secs: row.get(3)?,
                manual: row.get(4)?,
                recovered: row.get(5)?,
            })
        })?;
        Ok(sessions.collect::<rusqlite::Result<_>>()?)
    }

    pub fn clear_history(&self) -> Result<()> {
        self.db
            .execute("DELETE FROM sessions WHERE active = 0", [])?;
        Ok(())
    }
}
