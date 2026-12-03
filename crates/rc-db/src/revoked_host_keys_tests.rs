use super::*;

fn key(fingerprint: &str) -> NewRevokedHostKey {
    NewRevokedHostKey {
        algorithm: "ssh-ed25519".to_owned(),
        public_key: format!("blob-{fingerprint}"),
        fingerprint_sha256: format!("SHA256:{fingerprint}"),
        hosts: "box.example".to_owned(),
        source: "/home/me/.ssh/known_hosts".to_owned(),
    }
}

#[tokio::test]
async fn revoked_keys_are_stored_once_found_by_fingerprint_and_removed() {
    let db = Db::open_in_memory().await.expect("open");
    assert_eq!(db.add_revoked_host_keys(&[]).await.expect("none"), 0);
    let added = db
        .add_revoked_host_keys(&[key("AAA"), key("BBB"), key("AAA")])
        .await
        .expect("add");
    assert_eq!(added, 2, "the same key twice is one row");
    assert_eq!(
        db.add_revoked_host_keys(&[key("BBB")])
            .await
            .expect("again"),
        0
    );

    let all = db.revoked_host_keys().await.expect("list");
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].hosts, "box.example");
    assert!(!all[0].added_at.is_empty());
    let found = db
        .revoked_host_key("SHA256:AAA")
        .await
        .expect("read")
        .expect("revoked");
    assert_eq!(found.public_key, "blob-AAA");
    assert_eq!(db.revoked_host_key("SHA256:CCC").await.expect("read"), None);

    let removed = db
        .remove_revoked_host_key(found.id)
        .await
        .expect("remove")
        .expect("a row");
    assert_eq!(removed, found);
    assert_eq!(
        db.remove_revoked_host_key(found.id).await.expect("gone"),
        None
    );
    assert_eq!(db.revoked_host_key("SHA256:AAA").await.expect("read"), None);
}

#[tokio::test]
async fn a_row_without_a_sha256_fingerprint_is_refused() {
    let db = Db::open_in_memory().await.expect("open");
    let mut bad = key("AAA");
    bad.fingerprint_sha256 = "MD5:aa".to_owned();
    assert!(db.add_revoked_host_keys(&[bad, key("BBB")]).await.is_err());
    assert!(
        db.revoked_host_keys().await.expect("list").is_empty(),
        "one transaction"
    );
}

/// A folder written by a build that kept the revoked keys in the database: they move into
/// `revoked_host_keys.json` once, and the unique fingerprint still means one row per key.
#[tokio::test]
async fn revoked_keys_cross_over_from_an_older_builds_database_once() {
    let dir = std::env::temp_dir().join(format!("rc-db-revoked-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let database = dir.join("ecommander.db");

    let db = Db::open_an_older_folder(&database).await.expect("open");
    sqlx::query(
        "INSERT INTO revoked_host_keys (id, algorithm, public_key, fingerprint_sha256, hosts, \
         source) VALUES (4, 'ssh-rsa', 'BLOB', 'SHA256:OLD', 'box.example', '/home/me/.ssh/known_hosts')",
    )
    .execute(&mut *db.writer().await)
    .await
    .expect("seed");
    drop(db);

    let db = Db::open(&database).await.expect("reopen");
    let held = db
        .revoked_host_key("SHA256:OLD")
        .await
        .expect("read")
        .expect("the row is adopted");
    assert_eq!(held.id, 4);
    assert_eq!(
        db.add_revoked_host_keys(&[key("OLD"), key("NEW")])
            .await
            .expect("add"),
        1,
        "the key revoked already keeps its row"
    );
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}
