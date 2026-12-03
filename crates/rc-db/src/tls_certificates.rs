//! The FTPS certificate trust store: `tls_certificates.json` beside the database, the rows the
//! `tls_certificates` table held (migration 0013, RC-070-02).
//!
//! Like `known_hosts.rs`, this layer stores and never decides: whether a presented certificate
//! is trusted, unknown, changed or expired is `rc-remote`'s verdict. One host and port keeps at
//! most one certificate; trusting ([`Db::add_trusted_certificate`]) never replaces a stored one,
//! so a changed certificate goes in only after a person removed the old row
//! ([`Db::remove_trusted_certificate`]).
//!
//! The old table's `UNIQUE (host, port)` is a lookup here, since a JSON file has no index, and
//! [`adopt`] copies the rows out of an older build's database.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row as _;

use crate::{Db, DbError, JsonStore, Result, timestamp};

/// The table's file.
const TABLE: &str = "tls_certificates";

/// The length of a SHA-256 fingerprint written in hex with a colon between the bytes.
const FINGERPRINT_LEN: usize = 95;

/// One trusted certificate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedCertificate {
    pub id: i64,
    /// The host name as the connection names it (lower case).
    pub host: String,
    pub port: u16,
    /// SHA-256 of the end-entity certificate (DER), `AB:CD:...`.
    pub fingerprint_sha256: String,
    /// The subject's distinguished name, as shown when it was trusted.
    pub subject: String,
    pub issuer: String,
    /// The end of the certificate's validity, Unix seconds.
    pub not_after: i64,
    /// When it was stored (UTC, ISO 8601).
    pub added_at: String,
    /// When a connection last presented it; `None` before the first one.
    pub last_seen_at: Option<String>,
}

/// A certificate to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTrustedCertificate {
    pub host: String,
    pub port: u16,
    pub fingerprint_sha256: String,
    pub subject: String,
    pub issuer: String,
    pub not_after: i64,
}

impl Db {
    /// Every trusted certificate, by host and port.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn trusted_certificates(&self) -> Result<Vec<TrustedCertificate>> {
        let mut held = self.certificates()?;
        held.sort_by(|a, b| (&a.host, a.port, a.id).cmp(&(&b.host, b.port, b.id)));
        Ok(held)
    }

    /// The certificate trusted for `host` on `port`, if any. `host` is compared as given; the
    /// caller lower-cases it like the stored names.
    ///
    /// # Errors
    ///
    /// The file does not read.
    pub async fn trusted_certificate_for(
        &self,
        host: &str,
        port: u16,
    ) -> Result<Option<TrustedCertificate>> {
        Ok(self
            .certificates()?
            .into_iter()
            .find(|held| held.host == host && held.port == port))
    }

    /// Stores a certificate a person trusted. `None` when one is stored for the host and port
    /// already - this one or another: this call never replaces a certificate.
    ///
    /// # Errors
    ///
    /// A certificate the table refuses, or the write fails.
    pub async fn add_trusted_certificate(
        &self,
        certificate: &NewTrustedCertificate,
    ) -> Result<Option<TrustedCertificate>> {
        check(certificate)?;
        if self
            .certificates()?
            .iter()
            .any(|held| held.host == certificate.host && held.port == certificate.port)
        {
            return Ok(None);
        }
        let held = TrustedCertificate {
            // 0 names nothing: the store numbers the row.
            id: 0,
            host: certificate.host.clone(),
            port: certificate.port,
            fingerprint_sha256: certificate.fingerprint_sha256.clone(),
            subject: certificate.subject.clone(),
            issuer: certificate.issuer.clone(),
            not_after: certificate.not_after,
            added_at: timestamp::now_iso8601(),
            last_seen_at: None,
        };
        let stored = self
            .json_store()
            .put(TABLE, row_value(&held))
            .and_then(|row| serde_json::from_value(row).map_err(Into::into))?;
        Ok(Some(stored))
    }

    /// Notes that a connection presented the certificate `id` just now.
    ///
    /// # Errors
    ///
    /// The write fails.
    pub async fn touch_trusted_certificate(&self, id: i64) -> Result<()> {
        let Some(current) = self.certificates()?.into_iter().find(|held| held.id == id) else {
            return Ok(());
        };
        let held = TrustedCertificate {
            last_seen_at: Some(timestamp::now_iso8601()),
            ..current
        };
        self.json_store().put(TABLE, row_value(&held))?;
        Ok(())
    }

    /// Removes the certificate `id`; answers the row it removed, `None` when there was none.
    ///
    /// # Errors
    ///
    /// The write fails.
    pub async fn remove_trusted_certificate(&self, id: i64) -> Result<Option<TrustedCertificate>> {
        let Some(current) = self.certificates()?.into_iter().find(|held| held.id == id) else {
            return Ok(None);
        };
        self.json_store().remove(TABLE, &Value::from(id))?;
        Ok(Some(current))
    }

    /// The rows as the file holds them, by id.
    fn certificates(&self) -> Result<Vec<TrustedCertificate>> {
        let mut held: Vec<TrustedCertificate> = self
            .json_store()
            .read_all(TABLE)?
            .into_iter()
            .filter_map(|row| serde_json::from_value(row).ok())
            .collect();
        held.sort_by_key(|held| held.id);
        Ok(held)
    }
}

/// The checks the old columns carried: a name that is there, a port a connection can use, and a
/// fingerprint of the length a SHA-256 has in the form the app shows - a truncated one would be
/// compared as a match of its own.
fn check(certificate: &NewTrustedCertificate) -> Result<()> {
    for (field, value) in [
        ("host", &certificate.host),
        ("fingerprint_sha256", &certificate.fingerprint_sha256),
    ] {
        if value.is_empty() {
            return Err(DbError::BadRow {
                table: TABLE,
                field,
                value: value.clone(),
            });
        }
    }
    if certificate.port == 0 {
        return Err(DbError::BadRow {
            table: TABLE,
            field: "port",
            value: String::from("0"),
        });
    }
    if certificate.fingerprint_sha256.len() != FINGERPRINT_LEN {
        return Err(DbError::BadRow {
            table: TABLE,
            field: "fingerprint_sha256",
            value: format!(
                "a fingerprint of {} characters",
                certificate.fingerprint_sha256.len()
            ),
        });
    }
    Ok(())
}

/// A row as the file's value.
fn row_value(held: &TrustedCertificate) -> Value {
    serde_json::to_value(held).unwrap_or(Value::Null)
}

/// Copies the certificates out of an older build's database, when their file is not there.
pub(crate) async fn adopt(writer: &mut sqlx::SqliteConnection, store: &JsonStore) -> Result<()> {
    if !store.has_file(TABLE) {
        let rows = sqlx::query(
            "SELECT id, host, port, fingerprint_sha256, subject, issuer, not_after, added_at, \
             last_seen_at FROM tls_certificates ORDER BY id",
        )
        .fetch_all(&mut *writer)
        .await?;
        let held: Vec<Value> = rows
            .iter()
            .filter_map(|row| {
                let port: i64 = row.try_get("port").ok()?;
                let held = TrustedCertificate {
                    id: row.try_get("id").ok()?,
                    host: row.try_get("host").ok()?,
                    port: u16::try_from(port).unwrap_or(0),
                    fingerprint_sha256: row.try_get("fingerprint_sha256").ok()?,
                    subject: row.try_get("subject").ok()?,
                    issuer: row.try_get("issuer").ok()?,
                    not_after: row.try_get("not_after").ok()?,
                    added_at: row.try_get("added_at").ok()?,
                    last_seen_at: row.try_get("last_seen_at").ok()?,
                };
                serde_json::to_value(held).ok()
            })
            .collect();
        store.adopt(TABLE, held)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "tls_certificates_tests.rs"]
mod tests;
