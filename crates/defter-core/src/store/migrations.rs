//! Embedded migrations and the migration runner.
//!
//! The migration SQL files under `docs/contracts/migrations/` are normative;
//! this module embeds them verbatim with `include_str!`, so the text the
//! binary applies is byte-identical to the frozen contract files by
//! construction. A migration is applied exactly once, inside a single
//! transaction, and its number + SHA-256 + applied timestamp are recorded
//! in `schema_version` (contract `03-sqlite-schema.md` §2).
//!
//! Startup rule (frozen): if `user_version` differs from the newest applied
//! migration, or the stored SHA-256 of any applied migration differs from
//! the embedded text, startup FAILS with `StoreError::MigrationMismatch`.
//! Downgrades are not supported.

use sha2::{Digest, Sha256};

use crate::store::StoreError;

/// One embedded migration: its number, its file name, and its SQL text.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    /// Migration number, e.g. `1`.
    pub version: i64,
    /// File name, e.g. `"0001_initial"`.
    pub name: &'static str,
    /// The SQL text, embedded verbatim from the contract file.
    pub sql: &'static str,
}

/// Migration 0001 — the frozen v1 schema (contract `03-sqlite-schema.md`).
pub const MIGRATION_0001: Migration = Migration {
    version: 1,
    name: "0001_initial",
    sql: include_str!("../../../../docs/contracts/migrations/0001_initial.sql"),
};

/// Migration 0002 — slice 1.4 additions (compactions, seed state,
/// maintenance state). Additive only; v1 tables are untouched.
pub const MIGRATION_0002: Migration = Migration {
    version: 2,
    name: "0002_sessions_memory",
    sql: include_str!("../../../../docs/contracts/migrations/0002_sessions_memory.sql"),
};

/// All migrations, in application order.
pub const MIGRATIONS: &[Migration] = &[MIGRATION_0001, MIGRATION_0002];

/// SHA-256 of `sql`, hex-encoded (lowercase).
pub fn sha256_hex(sql: &str) -> String {
    let digest = Sha256::digest(sql.as_bytes());
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Apply every migration that has not been applied yet, in order, and
/// verify the SHA-256 of every migration already recorded.
///
/// `conn` must already have the connection pragmas set by the caller.
/// Each migration runs inside its own transaction.
pub fn apply_migrations(conn: &mut rusqlite::Connection) -> Result<(), StoreError> {
    // Read the already-applied versions, if the table exists at all.
    let applied: Vec<(i64, String)> = {
        let table_exists: bool = conn.query_row(
            "SELECT COUNT(*) > 0 FROM sqlite_master \
             WHERE type = 'table' AND name = 'schema_version'",
            [],
            |row| row.get(0),
        )?;
        if table_exists {
            let mut stmt =
                conn.prepare("SELECT version, sha256 FROM schema_version ORDER BY version")?;
            let rows = stmt.query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            out
        } else {
            Vec::new()
        }
    };

    for migration in MIGRATIONS {
        let expected_sha = sha256_hex(migration.sql);
        match applied
            .iter()
            .find(|(version, _)| *version == migration.version)
        {
            Some((_, recorded_sha)) => {
                if *recorded_sha != expected_sha {
                    return Err(StoreError::MigrationMismatch(format!(
                        "migration {} ({}) recorded sha256 {} != embedded sha256 {}; \
                         the schema history has diverged — restore from backup, \
                         never auto-rewrite",
                        migration.version, migration.name, recorded_sha, expected_sha
                    )));
                }
                // Already applied and verified; nothing to do.
            }
            None => {
                let now = crate::store::now_rfc3339();
                let tx = conn.transaction()?;
                tx.execute_batch(migration.sql)?;
                tx.execute(
                    "INSERT INTO schema_version (version, name, sha256, applied_at) \
                     VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![migration.version, migration.name, expected_sha, now],
                )?;
                tx.commit()?;
            }
        }
    }

    // user_version must mirror the newest applied migration.
    let newest = MIGRATIONS
        .last()
        .map(|migration| migration.version)
        .unwrap_or(0);
    let user_version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if user_version != newest {
        return Err(StoreError::MigrationMismatch(format!(
            "PRAGMA user_version is {user_version}, expected {newest} after applying \
             all migrations — the database was not migrated by this binary"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_migration_text_matches_the_contract_files() {
        // The include_str! paths resolve against this file, so this test
        // guards the wiring (a moved file fails to compile) and the
        // version/name bookkeeping.
        assert_eq!(MIGRATION_0001.version, 1);
        assert_eq!(MIGRATION_0001.name, "0001_initial");
        assert!(MIGRATION_0001.sql.contains("CREATE TABLE sessions"));
        assert!(
            MIGRATION_0001
                .sql
                .contains("CREATE VIRTUAL TABLE messages USING fts5")
        );
        assert!(MIGRATION_0001.sql.contains("CREATE TABLE memories"));
        assert_eq!(MIGRATION_0002.version, 2);
        assert_eq!(MIGRATION_0002.name, "0002_sessions_memory");
        assert!(
            MIGRATION_0002
                .sql
                .contains("CREATE TABLE IF NOT EXISTS compactions")
        );
        assert!(
            MIGRATION_0002
                .sql
                .contains("CREATE TABLE IF NOT EXISTS seed_state")
        );
        assert!(
            MIGRATION_0002
                .sql
                .contains("CREATE TABLE IF NOT EXISTS maintenance_state")
        );
        // v2 must not touch any v1 table.
        assert!(!MIGRATION_0002.sql.contains("ALTER TABLE"));
        assert!(!MIGRATION_0002.sql.contains("DROP TABLE"));
    }

    #[test]
    fn sha256_hex_is_stable_and_well_formed() {
        let first = sha256_hex(MIGRATION_0001.sql);
        let second = sha256_hex(MIGRATION_0001.sql);
        assert_eq!(first, second);
        assert_eq!(first.len(), 64);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, sha256_hex(MIGRATION_0002.sql));
    }

    #[test]
    fn migrations_apply_to_a_fresh_in_memory_db() {
        let mut conn = rusqlite::Connection::open_in_memory().expect("in-memory db");
        apply_migrations(&mut conn).expect("migrations apply");
        let version: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))
            .expect("schema_version readable");
        assert_eq!(version, 2);
        let user_version: i64 = conn
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("user_version readable");
        assert_eq!(user_version, 2);
    }

    #[test]
    fn migrations_are_idempotent() {
        let mut conn = rusqlite::Connection::open_in_memory().expect("in-memory db");
        apply_migrations(&mut conn).expect("first apply");
        apply_migrations(&mut conn).expect("second apply is a no-op");
        let version: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))
            .expect("schema_version readable");
        assert_eq!(version, 2);
    }

    #[test]
    fn tampered_migration_history_is_rejected() {
        let mut conn = rusqlite::Connection::open_in_memory().expect("in-memory db");
        apply_migrations(&mut conn).expect("migrations apply");
        conn.execute(
            "UPDATE schema_version SET sha256 = 'deadbeef' WHERE version = 1",
            [],
        )
        .expect("tamper");
        let err = apply_migrations(&mut conn).expect_err("tampered history must fail");
        assert!(matches!(err, StoreError::MigrationMismatch(_)));
    }
}
