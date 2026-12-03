//! The SSH host-key trust store: the `known_hosts` table (migration 0004), kept in
//! `known_hosts.json` beside the database because it changes while the program runs.
//!
//! This layer stores and never decides. Whether an offered key is trusted, unknown or changed
//! is `rc-remote`'s verdict (it also has to check hashed names by HMAC); what it asks for here
//! is the rows that may belong to a host ([`Db::known_host_candidates`]). Trusting a first
//! sighting ([`Db::add_known_host`]) never overwrites a stored key: replacing one is its own
//! call ([`Db::replace_known_host`]) that names the key it replaces.
//!
//! The old table's `UNIQUE (host, port, algorithm)` is kept here as a lookup, since a JSON file
//! has no index; [`adopt`] copies the rows out of an older build's database the first time this
//! build reads them.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row as _;

use crate::{Db, DbError, JsonStore, Result, timestamp};

/// The table's file.
const TABLE: &str = "known_hosts";

/// The prefix of a hashed `known_hosts` name.
pub const HASHED_PREFIX: &str = "|1|";

/// Where a stored key came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnownHostSource {
    /// A person confirmed it in the app.
    User,
    /// Read from an OpenSSH `known_hosts` file.
    Import,
}

impl KnownHostSource {
    /// The value of the file's `source` field.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Import => "import",
        }
    }
}

/// One stored host key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownHost {
    pub id: i64,
    /// The host name as typed (lower case), or a hashed name `|1|salt|hash`.
    pub host: String,
    /// The port; 0 for a hashed name, whose port is inside the hash.
    pub port: u16,
    /// The key type as SSH names it (`ssh-ed25519`, `ecdsa-sha2-nistp256`, `ssh-rsa`, ...).
    pub algorithm: String,
    /// The key's wire blob in base64, as `known_hosts` spells it.
    pub public_key: String,
    /// `SHA256:<base64>` as `ssh-keygen -lf` prints it.
    pub fingerprint_sha256: String,
    /// When it was stored (UTC, ISO 8601).
    pub added_at: String,
    /// When a connection last presented it; `None` before the first one.
    pub last_seen_at: Option<String>,
    pub source: KnownHostSource,
}

impl KnownHost {
    /// Whether the host name is hashed (`|1|salt|hash`).
    #[must_use]
    pub fn is_hashed(&self) -> bool {
        self.host.starts_with(HASHED_PREFIX)
    }
}

/// A key to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewKnownHost {
    pub host: String,
    pub port: u16,
    pub algorithm: String,
    pub public_key: String,
    pub fingerprint_sha256: String,
    pub source: KnownHostSource,
}

/// What an import stored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownHostsImport {
    /// New rows.
    pub added: usize,
    /// Entries already stored with exactly this key.
    pub unchanged: usize,
    /// Entries whose host, port and key type are stored with a different key: left as they are,
    /// since an import never replaces a key a person may have confirmed.
    pub conflicts: Vec<NewKnownHost>,
}

impl Db {
    /// Every stored key, by host, port and key type.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn known_hosts(&self) -> Result<Vec<KnownHost>> {
        let mut held = self.hosts()?;
        held.sort_by(|a, b| {
            (&a.host, a.port, &a.algorithm)
                .cmp(&(&b.host, b.port, &b.algorithm))
                .then(a.id.cmp(&b.id))
        });
        Ok(held)
    }

    /// The stored key with this id.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn known_host(&self, id: i64) -> Result<Option<KnownHost>> {
        Ok(self.hosts()?.into_iter().find(|held| held.id == id))
    }

    /// The rows that may belong to `host` on `port`: its plain rows and every hashed one, which
    /// only the caller can match (HMAC-SHA1 over the name). `host` is compared as given; the
    /// caller lower-cases it like the stored names.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn known_host_candidates(&self, host: &str, port: u16) -> Result<Vec<KnownHost>> {
        let mut held: Vec<KnownHost> = self
            .hosts()?
            .into_iter()
            .filter(|held| (held.host == host && held.port == port) || held.is_hashed())
            .collect();
        held.sort_by_key(|held| held.id);
        Ok(held)
    }

    /// Stores a first sighting. `None` when the host, port and key type are stored already -
    /// with this key or another: this call never replaces a key ([`Db::replace_known_host`]
    /// does).
    ///
    /// # Errors
    ///
    /// The write fails.
    pub async fn add_known_host(&self, key: &NewKnownHost) -> Result<Option<KnownHost>> {
        check(key)?;
        let held = self.hosts()?;
        if held.iter().any(|held| same_host(held, key)) {
            return Ok(None);
        }
        Ok(Some(self.store(new_row(key))?))
    }

    /// Replaces the stored key `id` with `key`, but only while `id` still carries
    /// `expected_fingerprint`: a decision made on what a person saw cannot replace a key that
    /// changed since. `None` when it no longer does (or `id` is gone); nothing changes then.
    ///
    /// # Errors
    ///
    /// The write fails; a row removed before a write that failed is not put back.
    pub async fn replace_known_host(
        &self,
        id: i64,
        expected_fingerprint: &str,
        key: &NewKnownHost,
    ) -> Result<Option<KnownHost>> {
        check(key)?;
        let store = self.json_store();
        let Some(current) = self.hosts()?.into_iter().find(|held| held.id == id) else {
            return Ok(None);
        };
        if current.fingerprint_sha256 != expected_fingerprint {
            return Ok(None);
        }
        store.remove(TABLE, &Value::from(id))?;
        // The old table's `ON CONFLICT DO UPDATE` kept the id of the row the new key collided
        // with. The row this call removed is normally that one; a hand-edited file can leave
        // another, and its id stays its own there too.
        let mut held = new_row(key);
        if let Some(colliding) = self.hosts()?.into_iter().find(|held| same_host(held, key)) {
            held["id"] = Value::from(colliding.id);
        }
        Ok(Some(self.store(held)?))
    }

    /// Notes that a connection presented the key `id` just now.
    ///
    /// # Errors
    ///
    /// The write fails.
    pub async fn touch_known_host(&self, id: i64) -> Result<()> {
        let Some(current) = self.hosts()?.into_iter().find(|held| held.id == id) else {
            return Ok(());
        };
        let held = KnownHost {
            last_seen_at: Some(timestamp::now_iso8601()),
            ..current
        };
        self.store(row_value(&held))?;
        Ok(())
    }

    /// Removes the key `id`; answers the row it removed, `None` when there was none.
    ///
    /// # Errors
    ///
    /// The write fails.
    pub async fn remove_known_host(&self, id: i64) -> Result<Option<KnownHost>> {
        let Some(current) = self.hosts()?.into_iter().find(|held| held.id == id) else {
            return Ok(None);
        };
        self.json_store().remove(TABLE, &Value::from(id))?;
        Ok(Some(current))
    }

    /// Stores imported keys in one write of the file. A key already stored is counted, one stored
    /// with another key is reported and left alone.
    ///
    /// # Errors
    ///
    /// The write fails; nothing is stored then.
    pub async fn import_known_hosts(&self, keys: &[NewKnownHost]) -> Result<KnownHostsImport> {
        // Refused before anything is written, as one transaction that failed wrote nothing.
        for key in keys {
            check(key)?;
        }
        let mut summary = KnownHostsImport::default();
        let mut held = self.hosts()?;
        // One write for the whole import: the old code had one transaction for it.
        let store = self.json_store();
        for key in keys {
            if let Some(existing) = held.iter().position(|held| same_host(held, key)) {
                if held[existing].public_key == key.public_key {
                    summary.unchanged += 1;
                } else {
                    summary.conflicts.push(key.clone());
                }
                continue;
            }
            let added = KnownHost {
                // 0 names nothing: the write below gives it the id after the last row it holds.
                id: 0,
                host: key.host.clone(),
                port: key.port,
                algorithm: key.algorithm.clone(),
                public_key: key.public_key.clone(),
                fingerprint_sha256: key.fingerprint_sha256.clone(),
                added_at: timestamp::now_iso8601(),
                last_seen_at: None,
                source: key.source,
            };
            held.push(added);
            summary.added += 1;
        }
        if summary.added > 0 {
            let rows = held.iter().map(row_value).collect();
            store.replace_all(TABLE, rows)?;
        }
        Ok(summary)
    }

    /// The rows as the file holds them, by id.
    fn hosts(&self) -> Result<Vec<KnownHost>> {
        let mut held: Vec<KnownHost> = self
            .json_store()
            .read_all(TABLE)?
            .into_iter()
            .filter_map(|row| serde_json::from_value(row).ok())
            .collect();
        held.sort_by_key(|held| held.id);
        Ok(held)
    }

    /// One row: added when its id is 0, replacing the row of the same id otherwise.
    fn store(&self, held: Value) -> Result<KnownHost> {
        let stored = self.json_store().put(TABLE, held)?;
        serde_json::from_value(stored).map_err(Into::into)
    }
}

/// The checks the old columns carried: a name, a key type and a key that are there, and a
/// fingerprint in the one form `ssh-keygen` prints (`SHA256:...`), so a row written by hand or by
/// a caller that mixed up two digest forms cannot be trusted as a match.
fn check(key: &NewKnownHost) -> Result<()> {
    for (field, value) in [
        ("host", &key.host),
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

/// Whether a stored row and a key to store name the same host, port and key type - what the old
/// table's unique index counted as one row.
fn same_host(held: &KnownHost, key: &NewKnownHost) -> bool {
    held.host == key.host && held.port == key.port && held.algorithm == key.algorithm
}

/// A key to store as a new row, stamped now: the old insert's defaults.
fn new_row(key: &NewKnownHost) -> Value {
    row_value(&KnownHost {
        id: 0,
        host: key.host.clone(),
        port: key.port,
        algorithm: key.algorithm.clone(),
        public_key: key.public_key.clone(),
        fingerprint_sha256: key.fingerprint_sha256.clone(),
        added_at: timestamp::now_iso8601(),
        // A replaced key has not been presented since it was stored.
        last_seen_at: None,
        source: key.source,
    })
}

/// A row as the file's value.
fn row_value(held: &KnownHost) -> Value {
    serde_json::to_value(held).unwrap_or(Value::Null)
}

/// Copies the host keys out of an older build's database, when `known_hosts.json` is not there.
pub(crate) async fn adopt(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABLE) {
        let rows = sqlx::query(
            "SELECT id, host, port, algorithm, public_key, fingerprint_sha256, added_at, \
             last_seen_at, source FROM known_hosts ORDER BY id",
        )
        .fetch_all(&mut *writer)
        .await?;
        let held: Vec<Value> = rows
            .iter()
            .filter_map(|row| {
                let port: i64 = row.try_get("port").ok()?;
                let held = KnownHost {
                    id: row.try_get("id").ok()?,
                    host: row.try_get("host").ok()?,
                    port: u16::try_from(port).unwrap_or(0),
                    algorithm: row.try_get("algorithm").ok()?,
                    public_key: row.try_get("public_key").ok()?,
                    fingerprint_sha256: row.try_get("fingerprint_sha256").ok()?,
                    added_at: row.try_get("added_at").ok()?,
                    last_seen_at: row.try_get("last_seen_at").ok()?,
                    source: if row
                        .try_get::<String, _>("source")
                        .is_ok_and(|source| source == KnownHostSource::User.as_str())
                    {
                        KnownHostSource::User
                    } else {
                        KnownHostSource::Import
                    },
                };
                serde_json::to_value(held).ok()
            })
            .collect();
        store.adopt(TABLE, held)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "known_hosts_tests.rs"]
mod tests;
