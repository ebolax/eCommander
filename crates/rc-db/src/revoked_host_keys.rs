//! The SSH host keys marked `@revoked`: `revoked_host_keys.json` beside the database, the rows
//! the `revoked_host_keys` table held (migration 0024, RC-080-67).
//!
//! Like `known_hosts.rs`, this layer stores and never decides: refusing a revoked key before
//! any trust question is `rc-remote`'s check. A key is revoked whatever the host; a person
//! removes a row in the settings, nothing else does. The old table's unique fingerprint is kept
//! as a lookup here, since a JSON file has no index, and [`adopt`] copies the rows out of an
//! older build's database.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row as _;

use crate::{Db, DbError, JsonStore, Result, timestamp};

/// The table's file.
const TABLE: &str = "revoked_host_keys";

/// One revoked key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevokedHostKey {
    pub id: i64,
    /// The key type as SSH names it (`ssh-ed25519`, ...).
    pub algorithm: String,
    /// The key's wire blob in base64, as `known_hosts` spells it.
    pub public_key: String,
    /// `SHA256:<base64>` as `ssh-keygen -lf` prints it.
    pub fingerprint_sha256: String,
    /// The `@revoked` line's name field as written: shown, never matched.
    pub hosts: String,
    /// The file the line came from.
    pub source: String,
    /// When it was stored (UTC, ISO 8601).
    pub added_at: String,
}

/// A revoked key to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRevokedHostKey {
    pub algorithm: String,
    pub public_key: String,
    pub fingerprint_sha256: String,
    pub hosts: String,
    pub source: String,
}

impl Db {
    /// Every revoked key, by key type and fingerprint.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn revoked_host_keys(&self) -> Result<Vec<RevokedHostKey>> {
        let mut held = self.revoked()?;
        held.sort_by(|a, b| {
            (&a.algorithm, &a.fingerprint_sha256)
                .cmp(&(&b.algorithm, &b.fingerprint_sha256))
                .then(a.id.cmp(&b.id))
        });
        Ok(held)
    }

    /// The revoked key with this fingerprint, if it is one.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn revoked_host_key(&self, fingerprint: &str) -> Result<Option<RevokedHostKey>> {
        Ok(self
            .revoked()?
            .into_iter()
            .find(|held| held.fingerprint_sha256 == fingerprint))
    }

    /// Stores revoked keys in one write of the file; a key revoked already keeps its row. Answers
    /// how many rows are new.
    ///
    /// # Errors
    ///
    /// A key the table refuses, or the write fails; nothing is stored then.
    pub async fn add_revoked_host_keys(&self, keys: &[NewRevokedHostKey]) -> Result<usize> {
        if keys.is_empty() {
            return Ok(0);
        }
        // Refused before anything is written, as the old one transaction wrote nothing on a
        // failure.
        for key in keys {
            check(key)?;
        }
        let mut held = self.revoked()?;
        let mut added = 0;
        for key in keys {
            if held
                .iter()
                .any(|existing| existing.fingerprint_sha256 == key.fingerprint_sha256)
            {
                continue;
            }
            held.push(RevokedHostKey {
                // 0 names nothing: the write gives it the id after the last row it holds.
                id: 0,
                algorithm: key.algorithm.clone(),
                public_key: key.public_key.clone(),
                fingerprint_sha256: key.fingerprint_sha256.clone(),
                hosts: key.hosts.clone(),
                source: key.source.clone(),
                added_at: timestamp::now_iso8601(),
            });
            added += 1;
        }
        if added > 0 {
            let rows = held.iter().map(row_value).collect();
            self.json_store().replace_all(TABLE, rows)?;
        }
        Ok(added)
    }

    /// Removes the revoked key `id` - a person's decision; answers the row it removed, `None`
    /// when there was none.
    ///
    /// # Errors
    ///
    /// The write fails.
    pub async fn remove_revoked_host_key(&self, id: i64) -> Result<Option<RevokedHostKey>> {
        let Some(current) = self.revoked()?.into_iter().find(|held| held.id == id) else {
            return Ok(None);
        };
        self.json_store().remove(TABLE, &Value::from(id))?;
        Ok(Some(current))
    }

    /// The rows as the file holds them, by id.
    fn revoked(&self) -> Result<Vec<RevokedHostKey>> {
        let mut held: Vec<RevokedHostKey> = self
            .json_store()
            .read_all(TABLE)?
            .into_iter()
            .filter_map(|row| serde_json::from_value(row).ok())
            .collect();
        held.sort_by_key(|held| held.id);
        Ok(held)
    }
}

/// The checks the old columns carried: a key type and a key that are there, and a fingerprint in
/// the one form `ssh-keygen` prints - a row in another form could never match a presented key, so
/// revoking it would say nothing.
fn check(key: &NewRevokedHostKey) -> Result<()> {
    for (field, value) in [
        ("algorithm", &key.algorithm),
        ("public_key", &key.public_key),
    ] {
        if value.is_empty() {
            return Err(DbError::BadRow {
                table: TABLE,
                field,
                value: value.clone(),
            });
        }
    }
    if !key.fingerprint_sha256.starts_with("SHA256:") {
        return Err(DbError::BadRow {
            table: TABLE,
            field: "fingerprint_sha256",
            value: key.fingerprint_sha256.clone(),
        });
    }
    Ok(())
}

/// A row as the file's value.
fn row_value(held: &RevokedHostKey) -> Value {
    serde_json::to_value(held).unwrap_or(Value::Null)
}

/// Copies the revoked keys out of an older build's database, when their file is not there.
pub(crate) async fn adopt(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABLE) {
        let rows = sqlx::query(
            "SELECT id, algorithm, public_key, fingerprint_sha256, hosts, source, added_at \
             FROM revoked_host_keys ORDER BY id",
        )
        .fetch_all(&mut *writer)
        .await?;
        let held: Vec<Value> = rows
            .iter()
            .filter_map(|row| {
                let key = RevokedHostKey {
                    id: row.try_get("id").ok()?,
                    algorithm: row.try_get("algorithm").ok()?,
                    public_key: row.try_get("public_key").ok()?,
                    fingerprint_sha256: row.try_get("fingerprint_sha256").ok()?,
                    hosts: row.try_get("hosts").ok()?,
                    source: row.try_get("source").ok()?,
                    added_at: row.try_get("added_at").ok()?,
                };
                serde_json::to_value(key).ok()
            })
            .collect();
        store.adopt(TABLE, held)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "revoked_host_keys_tests.rs"]
mod tests;
