//! The data copy portable mode makes (RC-100-95) keeps everything: the connections, the trusted
//! host keys - which live in `known_hosts.json` now, not in the database - and the encrypted
//! secrets, readable with the master password they were stored under and with nothing else.
//!
//! This is the test that says a move to a stick carries the whole of a person's data, not only the
//! database file: the tables that crossed over to JSON are copied beside it.

use std::time::Duration;

use rc_db::{
    DB_FILE, Db, KnownHostSource, NewKnownHost, SECRETS_TABLE, SecretKind,
    connections::ConnectionDraft,
};
use rc_vault::{
    ExposeSecret as _, FieldRef, KdfParams, MasterPassword, SecretString, Vault, VaultError,
    VaultOptions,
};

/// Parameters that derive in milliseconds; a vault always reopens with its stored ones.
fn options() -> VaultOptions {
    VaultOptions {
        kdf: KdfParams {
            m_cost_kib: 64,
            t_cost: 1,
            p_cost: 1,
        },
        failure_delay: Duration::ZERO,
        ..VaultOptions::default()
    }
}

fn password(text: &str) -> MasterPassword {
    MasterPassword::new(text.to_owned())
}

#[tokio::test]
async fn a_data_copy_keeps_connections_host_keys_and_secrets() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join(DB_FILE);
    let db = Db::open(&path).await.expect("open");
    let connection = db
        .create_connection(None, &ConnectionDraft::new("build box", "build.example"))
        .await
        .expect("connection");
    db.add_known_host(&NewKnownHost {
        host: "build.example".to_owned(),
        port: 22,
        algorithm: "ssh-ed25519".to_owned(),
        public_key: "AAAAC3NzaC1lZDI1NTE5AAAAIExample".to_owned(),
        fingerprint_sha256: "SHA256:example".to_owned(),
        source: KnownHostSource::User,
    })
    .await
    .expect("host key");
    let vault = Vault::open_with(db.clone(), options())
        .await
        .expect("vault");
    vault
        .create(&password("correct horse"))
        .await
        .expect("create");
    // The connection's password in its real secret column (`connections.password_enc`, 0006),
    // bound to its row.
    let row = connection.id.0.to_string();
    let field = FieldRef::new(SECRETS_TABLE, SecretKind::Password.column(), &row);
    let sealed = vault
        .encrypt_str(&field, &SecretString::from("s3cret".to_owned()))
        .expect("encrypt");
    db.set_connection_secret(connection.id, SecretKind::Password, Some(&sealed))
        .await
        .expect("store");

    let copy = db
        .copy_data_to(&dir.path().join("data"))
        .await
        .expect("copy");
    assert!(
        copy.database.is_file() && dir.path().join("data").join("known_hosts.json").is_file(),
        "the database and the JSON tables both move: {copy:?}"
    );

    // Later, in the folder the program was using: the connection is gone.
    db.delete_connection(connection.id).await.expect("delete");
    drop(vault);
    db.close().await;

    // The portable copy opens on its own, with what it carried.
    let moved = dir.path().join("data").join(DB_FILE);
    let db = Db::open(&moved).await.expect("open the copy");
    let kept = db.connection(connection.id).await.expect("connection back");
    assert_eq!(kept.name, "build box");
    let keys = db.known_hosts().await.expect("host keys");
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0].fingerprint_sha256, "SHA256:example");

    let vault = Vault::open_with(db.clone(), options())
        .await
        .expect("vault");
    let sealed = db
        .connection_secret(connection.id, SecretKind::Password)
        .await
        .expect("read")
        .expect("stored with the copied connection");
    assert!(
        matches!(
            vault.decrypt_string(&field, &sealed),
            Err(VaultError::Locked)
        ),
        "a copied vault starts locked"
    );
    assert!(matches!(
        vault.unlock(&password("wrong")).await,
        Err(VaultError::WrongPassword)
    ));
    vault
        .unlock(&password("correct horse"))
        .await
        .expect("unlock");
    let secret = vault.decrypt_string(&field, &sealed).expect("decrypt");
    assert_eq!(secret.expose_secret(), "s3cret");
    db.close().await;
}

/// A folder that already holds a database is never written over: a half-copied portable folder is
/// worse than a refused switch.
#[tokio::test]
async fn a_copy_never_overwrites_what_is_there() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = Db::open(dir.path().join(DB_FILE)).await.expect("open");
    let target = dir.path().join("data");
    std::fs::create_dir_all(&target).expect("folder");
    std::fs::write(target.join(DB_FILE), "keep").expect("existing");
    let refused = db.copy_data_to(&target).await.expect_err("refused");
    assert_eq!(
        std::fs::read_to_string(target.join(DB_FILE)).expect("read"),
        "keep",
        "{refused}"
    );
    db.close().await;
}
