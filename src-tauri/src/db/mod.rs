use rusqlite::Connection;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::error::{AppError, AppResult};
use crate::models::{CheckpointResult, DatabaseOptimizationResult, DatabaseStorageStats};
use crate::services::encryption;

pub struct DbManager {
    conn: Mutex<Option<Connection>>,
    pub db_path: PathBuf,
    pub encrypted_db_path: PathBuf,
}

impl DbManager {
    pub fn new(app_data_dir: &PathBuf) -> AppResult<Self> {
        fs::create_dir_all(app_data_dir)?;
        let db_path = app_data_dir.join("bookmark_manager.sqlite");
        let encrypted_db_path = app_data_dir.join("bookmark_manager.sqlite.enc");

        let manager = Self {
            conn: Mutex::new(None),
            db_path,
            encrypted_db_path,
        };

        if manager.encrypted_db_path.exists() && !manager.db_path.exists() {
            // Encrypted vault detected; await master password unlock
            return Ok(manager);
        }

        manager.open_database()?;
        Ok(manager)
    }

    pub fn open_database(&self) -> AppResult<()> {
        let mut guard = self
            .conn
            .lock()
            .map_err(|_| AppError::Message("db mutex poisoned".into()))?;
        if guard.is_some() {
            return Ok(());
        }

        let conn = Connection::open(&self.db_path)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        Self::run_migrations(&conn)?;
        *guard = Some(conn);
        Ok(())
    }

    pub fn is_database_open(&self) -> bool {
        self.conn.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    pub fn is_encrypted_at_rest(&self) -> bool {
        self.encrypted_db_path.exists()
    }

    pub fn with_db<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&Connection) -> AppResult<T>,
    {
        let guard = self
            .conn
            .lock()
            .map_err(|_| AppError::Message("db mutex poisoned".into()))?;
        let conn = guard.as_ref().ok_or_else(|| {
            AppError::Message(
                "Database is locked or not initialized. Master password authentication required."
                    .into(),
            )
        })?;
        f(conn)
    }

    pub fn close(&self) {
        if let Ok(mut guard) = self.conn.lock() {
            if let Some(conn) = guard.take() {
                let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
                drop(conn);
            }
        }
    }

    pub fn unlock_and_open(&self, key: &[u8; 32]) -> AppResult<()> {
        if self.is_database_open() {
            return Ok(());
        }
        if !self.encrypted_db_path.exists() {
            if self.db_path.exists() {
                return self.open_database();
            }
            return Err(AppError::Message(
                "Neither encrypted nor plain database exists".into(),
            ));
        }

        encryption::decrypt_file(&self.encrypted_db_path, &self.db_path, key)?;
        self.open_database()
    }

    pub fn lock_and_encrypt(&self, key: &[u8; 32]) -> AppResult<()> {
        {
            let mut guard = self
                .conn
                .lock()
                .map_err(|_| AppError::Message("db mutex poisoned".into()))?;
            if let Some(conn) = guard.take() {
                let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
                drop(conn);
            }
        }

        if self.db_path.exists() {
            encryption::encrypt_file(&self.db_path, &self.encrypted_db_path, key)?;
            encryption::secure_shred_file(&self.db_path);
            let wal = PathBuf::from(format!("{}-wal", self.db_path.display()));
            let shm = PathBuf::from(format!("{}-shm", self.db_path.display()));
            encryption::secure_shred_file(&wal);
            encryption::secure_shred_file(&shm);
        }
        Ok(())
    }

    pub fn remove_encryption_at_rest(&self) {
        if self.encrypted_db_path.exists() {
            let _ = fs::remove_file(&self.encrypted_db_path);
        }
    }

    pub fn checkpoint_wal(&self) -> AppResult<CheckpointResult> {
        self.with_db(|conn| {
            let mut stmt = conn.prepare("PRAGMA wal_checkpoint(TRUNCATE)")?;
            let mut rows = stmt.query([])?;
            if let Some(row) = rows.next()? {
                Ok(CheckpointResult {
                    busy: row.get(0)?,
                    log: row.get(1)?,
                    checkpointed: row.get(2)?,
                })
            } else {
                Ok(CheckpointResult {
                    busy: 0,
                    log: 0,
                    checkpointed: 0,
                })
            }
        })
    }

    pub fn get_storage_stats(&self) -> AppResult<DatabaseStorageStats> {
        let db_size_bytes = fs::metadata(&self.db_path).map(|m| m.len()).unwrap_or(0);
        let wal_size_bytes = fs::metadata(format!("{}-wal", self.db_path.display()))
            .map(|m| m.len())
            .unwrap_or(0);
        let shm_size_bytes = fs::metadata(format!("{}-shm", self.db_path.display()))
            .map(|m| m.len())
            .unwrap_or(0);
        let total_size_bytes = db_size_bytes + wal_size_bytes + shm_size_bytes;

        let (page_count, page_size, freelist_count, journal_mode) = self.with_db(|conn| {
            let pc: i64 = conn.query_row("PRAGMA page_count", [], |r| r.get(0))?;
            let ps: i64 = conn.query_row("PRAGMA page_size", [], |r| r.get(0))?;
            let fc: i64 = conn.query_row("PRAGMA freelist_count", [], |r| r.get(0))?;
            let jm: String = conn.query_row("PRAGMA journal_mode", [], |r| r.get(0))?;
            Ok((pc, ps, fc, jm))
        })?;

        let freelist_size_bytes = (freelist_count.max(0) as u64) * (page_size.max(0) as u64);

        Ok(DatabaseStorageStats {
            db_size_bytes,
            wal_size_bytes,
            shm_size_bytes,
            total_size_bytes,
            page_count,
            page_size,
            freelist_count,
            freelist_size_bytes,
            journal_mode,
        })
    }

    pub fn optimize_database(&self) -> AppResult<DatabaseOptimizationResult> {
        let before = self.get_storage_stats()?.total_size_bytes;
        let checkpoint_result = self.checkpoint_wal()?;
        self.with_db(|conn| {
            conn.execute_batch("VACUUM; ANALYZE;")?;
            Ok(())
        })?;
        let _ = self.checkpoint_wal();
        let after = self.get_storage_stats()?.total_size_bytes;
        let reclaimed_bytes = before.saturating_sub(after);

        Ok(DatabaseOptimizationResult {
            before_size_bytes: before,
            after_size_bytes: after,
            reclaimed_bytes,
            checkpoint_result,
            timestamp: chrono::Utc::now().to_rfc3339(),
        })
    }

    fn run_migrations(conn: &Connection) -> AppResult<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                applied_at DATETIME DEFAULT CURRENT_TIMESTAMP
            );",
        )?;

        let current_version: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);

        let migrations: &[(i64, &str)] = &[
            (1, MIGRATION_1),
            (2, MIGRATION_2),
            (3, MIGRATION_3),
            (4, MIGRATION_4),
            (5, MIGRATION_5),
            (6, MIGRATION_6),
            (7, MIGRATION_7),
            (8, MIGRATION_8),
        ];

        for &(version, sql) in migrations {
            if version > current_version {
                let tx = conn.unchecked_transaction()?;
                tx.execute_batch(sql)?;
                tx.execute(
                    "INSERT INTO schema_migrations (version) VALUES (?1)",
                    [version],
                )?;
                tx.commit()?;
            }
        }
        Ok(())
    }
}

const MIGRATION_1: &str = r#"
CREATE TABLE application_settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE domains (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  domain TEXT NOT NULL UNIQUE,
  favicon_path TEXT,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE bookmarks (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  url TEXT NOT NULL UNIQUE,
  title TEXT,
  description TEXT,
  domain_id INTEGER,
  thumbnail_path TEXT,
  preview_path TEXT,
  is_favorite INTEGER DEFAULT 0,
  is_important INTEGER DEFAULT 0,
  notes TEXT,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  FOREIGN KEY(domain_id) REFERENCES domains(id) ON DELETE SET NULL
);

CREATE TABLE tags (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE bookmark_tags (
  bookmark_id INTEGER,
  tag_id INTEGER,
  PRIMARY KEY(bookmark_id, tag_id),
  FOREIGN KEY(bookmark_id) REFERENCES bookmarks(id) ON DELETE CASCADE,
  FOREIGN KEY(tag_id) REFERENCES tags(id) ON DELETE CASCADE
);

CREATE TABLE collections (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT NOT NULL UNIQUE COLLATE NOCASE,
  description TEXT,
  created_at DATETIME DEFAULT CURRENT_TIMESTAMP,
  updated_at DATETIME DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE bookmark_collections (
  bookmark_id INTEGER,
  collection_id INTEGER,
  PRIMARY KEY(bookmark_id, collection_id),
  FOREIGN KEY(bookmark_id) REFERENCES bookmarks(id) ON DELETE CASCADE,
  FOREIGN KEY(collection_id) REFERENCES collections(id) ON DELETE CASCADE
);

CREATE INDEX idx_bookmarks_url ON bookmarks(url);
CREATE INDEX idx_bookmarks_domain_id ON bookmarks(domain_id);
CREATE INDEX idx_domains_domain ON domains(domain);
"#;

const MIGRATION_2: &str = r#"
CREATE VIRTUAL TABLE bookmarks_fts USING fts5(
  title, url, description, notes,
  content='bookmarks', content_rowid='id'
);

CREATE TRIGGER bookmarks_ai AFTER INSERT ON bookmarks BEGIN
  INSERT INTO bookmarks_fts(rowid, title, url, description, notes)
  VALUES (new.id, new.title, new.url, new.description, new.notes);
END;

CREATE TRIGGER bookmarks_ad AFTER DELETE ON bookmarks BEGIN
  INSERT INTO bookmarks_fts(bookmarks_fts, rowid, title, url, description, notes)
  VALUES ('delete', old.id, old.title, old.url, old.description, old.notes);
END;

CREATE TRIGGER bookmarks_au AFTER UPDATE ON bookmarks BEGIN
  INSERT INTO bookmarks_fts(bookmarks_fts, rowid, title, url, description, notes)
  VALUES ('delete', old.id, old.title, old.url, old.description, old.notes);
  INSERT INTO bookmarks_fts(rowid, title, url, description, notes)
  VALUES (new.id, new.title, new.url, new.description, new.notes);
END;

INSERT INTO bookmarks_fts(rowid, title, url, description, notes)
SELECT id, title, url, description, notes FROM bookmarks;
"#;

const MIGRATION_3: &str = r#"
ALTER TABLE domains ADD COLUMN display_name TEXT;
"#;

const MIGRATION_4: &str = r#"
ALTER TABLE bookmarks ADD COLUMN deleted_at DATETIME DEFAULT NULL;
CREATE INDEX idx_bookmarks_deleted_at ON bookmarks(deleted_at);
"#;

const MIGRATION_5: &str = r#"
ALTER TABLE collections ADD COLUMN deleted_at DATETIME DEFAULT NULL;
ALTER TABLE collections ADD COLUMN deleted_with_bookmarks INTEGER DEFAULT 0;
CREATE INDEX idx_collections_deleted_at ON collections(deleted_at);
"#;

const MIGRATION_6: &str = r#"
ALTER TABLE bookmarks ADD COLUMN hide_mode INTEGER DEFAULT 0;
CREATE INDEX idx_bookmarks_hide_mode ON bookmarks(hide_mode);
"#;

const MIGRATION_7: &str = r#"
DROP TRIGGER IF EXISTS bookmarks_ai;
DROP TRIGGER IF EXISTS bookmarks_au;
DROP TRIGGER IF EXISTS bookmarks_ad;
DROP TABLE IF EXISTS bookmarks_fts;

CREATE VIRTUAL TABLE bookmarks_fts USING fts5(
  title, url, description, notes, tags, domain
);

CREATE TRIGGER bookmarks_fts_ai AFTER INSERT ON bookmarks BEGIN
  INSERT INTO bookmarks_fts(rowid, title, url, description, notes, tags, domain)
  VALUES (
    new.id, new.title, new.url, new.description, new.notes,
    (SELECT GROUP_CONCAT(t.name, ' ') FROM bookmark_tags bt JOIN tags t ON bt.tag_id = t.id WHERE bt.bookmark_id = new.id),
    (SELECT d.domain || ' ' || COALESCE(d.display_name, '') FROM domains d WHERE d.id = new.domain_id)
  );
END;

CREATE TRIGGER bookmarks_fts_au AFTER UPDATE ON bookmarks BEGIN
  DELETE FROM bookmarks_fts WHERE rowid = old.id;
  INSERT INTO bookmarks_fts(rowid, title, url, description, notes, tags, domain)
  VALUES (
    new.id, new.title, new.url, new.description, new.notes,
    (SELECT GROUP_CONCAT(t.name, ' ') FROM bookmark_tags bt JOIN tags t ON bt.tag_id = t.id WHERE bt.bookmark_id = new.id),
    (SELECT d.domain || ' ' || COALESCE(d.display_name, '') FROM domains d WHERE d.id = new.domain_id)
  );
END;

CREATE TRIGGER bookmarks_fts_ad AFTER DELETE ON bookmarks BEGIN
  DELETE FROM bookmarks_fts WHERE rowid = old.id;
END;

CREATE TRIGGER bookmark_tags_fts_ai AFTER INSERT ON bookmark_tags BEGIN
  DELETE FROM bookmarks_fts WHERE rowid = new.bookmark_id;
  INSERT INTO bookmarks_fts(rowid, title, url, description, notes, tags, domain)
  SELECT
    b.id, b.title, b.url, b.description, b.notes,
    (SELECT GROUP_CONCAT(t.name, ' ') FROM bookmark_tags bt JOIN tags t ON bt.tag_id = t.id WHERE bt.bookmark_id = b.id),
    (SELECT d.domain || ' ' || COALESCE(d.display_name, '') FROM domains d WHERE d.id = b.domain_id)
  FROM bookmarks b WHERE b.id = new.bookmark_id;
END;

CREATE TRIGGER bookmark_tags_fts_ad AFTER DELETE ON bookmark_tags BEGIN
  DELETE FROM bookmarks_fts WHERE rowid = old.bookmark_id;
  INSERT INTO bookmarks_fts(rowid, title, url, description, notes, tags, domain)
  SELECT
    b.id, b.title, b.url, b.description, b.notes,
    (SELECT GROUP_CONCAT(t.name, ' ') FROM bookmark_tags bt JOIN tags t ON bt.tag_id = t.id WHERE bt.bookmark_id = b.id),
    (SELECT d.domain || ' ' || COALESCE(d.display_name, '') FROM domains d WHERE d.id = b.domain_id)
  FROM bookmarks b WHERE b.id = old.bookmark_id;
END;

CREATE TRIGGER tags_fts_au AFTER UPDATE OF name ON tags BEGIN
  DELETE FROM bookmarks_fts WHERE rowid IN (SELECT bookmark_id FROM bookmark_tags WHERE tag_id = new.id);
  INSERT INTO bookmarks_fts(rowid, title, url, description, notes, tags, domain)
  SELECT
    b.id, b.title, b.url, b.description, b.notes,
    (SELECT GROUP_CONCAT(t.name, ' ') FROM bookmark_tags bt JOIN tags t ON bt.tag_id = t.id WHERE bt.bookmark_id = b.id),
    (SELECT d.domain || ' ' || COALESCE(d.display_name, '') FROM domains d WHERE d.id = b.domain_id)
  FROM bookmarks b WHERE b.id IN (SELECT bookmark_id FROM bookmark_tags WHERE tag_id = new.id);
END;

CREATE TRIGGER domains_fts_au AFTER UPDATE ON domains BEGIN
  DELETE FROM bookmarks_fts WHERE rowid IN (SELECT id FROM bookmarks WHERE domain_id = new.id);
  INSERT INTO bookmarks_fts(rowid, title, url, description, notes, tags, domain)
  SELECT
    b.id, b.title, b.url, b.description, b.notes,
    (SELECT GROUP_CONCAT(t.name, ' ') FROM bookmark_tags bt JOIN tags t ON bt.tag_id = t.id WHERE bt.bookmark_id = b.id),
    (SELECT d.domain || ' ' || COALESCE(d.display_name, '') FROM domains d WHERE d.id = b.domain_id)
  FROM bookmarks b WHERE b.domain_id = new.id;
END;

CREATE TRIGGER domains_fts_ad AFTER DELETE ON domains BEGIN
  DELETE FROM bookmarks_fts WHERE rowid IN (SELECT id FROM bookmarks WHERE domain_id = old.id);
  INSERT INTO bookmarks_fts(rowid, title, url, description, notes, tags, domain)
  SELECT
    b.id, b.title, b.url, b.description, b.notes,
    (SELECT GROUP_CONCAT(t.name, ' ') FROM bookmark_tags bt JOIN tags t ON bt.tag_id = t.id WHERE bt.bookmark_id = b.id),
    NULL
  FROM bookmarks b WHERE b.domain_id = old.id;
END;

INSERT INTO bookmarks_fts(rowid, title, url, description, notes, tags, domain)
SELECT
  b.id, b.title, b.url, b.description, b.notes,
  (SELECT GROUP_CONCAT(t.name, ' ') FROM bookmark_tags bt JOIN tags t ON bt.tag_id = t.id WHERE bt.bookmark_id = b.id),
  (SELECT d.domain || ' ' || COALESCE(d.display_name, '') FROM domains d WHERE d.id = b.domain_id)
FROM bookmarks b;
"#;

const MIGRATION_8: &str = r#"
ALTER TABLE bookmarks ADD COLUMN http_status INTEGER DEFAULT NULL;
ALTER TABLE bookmarks ADD COLUMN health_status TEXT DEFAULT NULL;
ALTER TABLE bookmarks ADD COLUMN health_error TEXT DEFAULT NULL;
ALTER TABLE bookmarks ADD COLUMN last_checked_at DATETIME DEFAULT NULL;

CREATE INDEX IF NOT EXISTS idx_bookmarks_health_status ON bookmarks(health_status);
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::encryption;

    #[test]
    fn migrations_and_fts5_work_and_lock_unlock_roundtrip() {
        let dir = std::env::temp_dir().join(format!("lv_db_test_{}", rand::random::<u64>()));
        fs::create_dir_all(&dir).unwrap();

        let mgr = DbManager::new(&dir).unwrap();
        assert!(mgr.is_database_open());

        mgr.with_db(|conn| {
            let ver: i64 = conn.query_row(
                "SELECT MAX(version) FROM schema_migrations",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(ver, 8);

            conn.execute("INSERT INTO domains (domain) VALUES ('rust-lang.org')", [])?;
            let dom_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO bookmarks (url, title, domain_id) VALUES ('https://www.rust-lang.org/', 'Rust Programming', ?1)",
                [dom_id],
            )?;
            let found: i64 = conn.query_row(
                "SELECT COUNT(*) FROM bookmarks_fts WHERE bookmarks_fts MATCH '\"Rust\"*'",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(found, 1);
            Ok(())
        })
        .unwrap();

        let salt = encryption::generate_salt();
        let (key, _) = encryption::derive_master_key("test-pass", &salt).unwrap();
        mgr.lock_and_encrypt(&key).unwrap();
        assert!(!mgr.is_database_open());
        assert!(mgr.is_encrypted_at_rest());
        assert!(!mgr.db_path.exists());

        mgr.unlock_and_open(&key).unwrap();
        assert!(mgr.is_database_open());
        mgr.with_db(|conn| {
            let title: String = conn.query_row(
                "SELECT title FROM bookmarks WHERE url = 'https://www.rust-lang.org/'",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(title, "Rust Programming");
            Ok(())
        })
        .unwrap();

        mgr.close();
        let _ = fs::remove_dir_all(&dir);
    }
}
