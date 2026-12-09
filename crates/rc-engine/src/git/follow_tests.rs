use super::*;

#[tokio::test]
async fn removed_program_setting_is_unavailable_and_cannot_override_discovered_git() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::headless(VfsPath::local(dir.path())).await.unwrap();
    let db = rc_db::Db::open_in_memory().await.unwrap();
    // Older settings files may still contain this key. It must never select a program.
    let removed = "panels.git_program";
    db.set(removed, "/old/custom/git").await.unwrap();
    assert!(engine.attach_db(db));
    let discovered = PathBuf::from("/usr/bin/git");
    engine
        .inner
        .git
        .program
        .set(Some(discovered.clone()))
        .unwrap();
    assert_eq!(engine.git_program(), Some(discovered));
    assert!(crate::settings::setting(removed).is_none());
    assert!(engine.get_settings(Some(removed)).await.is_err());
    assert!(
        engine
            .set_protected_setting(removed, &serde_json::json!("/new/custom/git"))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn removed_display_settings_are_unavailable_and_stored_values_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let engine = Engine::headless(VfsPath::local(dir.path())).await.unwrap();
    let db = rc_db::Db::open_in_memory().await.unwrap();
    for key in ["panels.git_ignored", "panels.git_branch"] {
        db.set(key, &true).await.unwrap();
    }
    db.set(GIT_STATUS_KEY, "local").await.unwrap();
    assert!(engine.attach_db(db));
    assert_eq!(engine.git_settings().await.scope, GitScope::Local);
    for key in ["panels.git_ignored", "panels.git_branch"] {
        assert!(crate::settings::setting(key).is_none());
        assert!(engine.get_settings(Some(key)).await.is_err());
        assert!(
            engine
                .set_protected_setting(key, &serde_json::json!(true))
                .await
                .is_err()
        );
    }
}

#[tokio::test]
async fn status_excludes_ignored_files_even_when_branch_output_is_configured() {
    let dir = tempfile::tempdir().unwrap();
    let program = run::search_system().expect("git must be installed for Git status tests");
    for args in [vec!["init", "-q"], vec!["config", "status.branch", "true"]] {
        assert!(
            std::process::Command::new(&program)
                .args(args)
                .current_dir(dir.path())
                .status()
                .unwrap()
                .success()
        );
    }
    std::fs::write(dir.path().join(".gitignore"), "target/\n").unwrap();
    std::fs::write(dir.path().join("new.rs"), "source").unwrap();
    std::fs::create_dir(dir.path().join("target")).unwrap();
    std::fs::write(dir.path().join("target/cache"), "ignored").unwrap();
    let host = Host::Native(program);
    let path = dir.path().to_str().unwrap();
    let call = run::status_call(path, "", &[]);
    let output = host.command(&call).output().await.unwrap();
    assert!(output.status.success());
    assert!(!output.stdout.starts_with(b"# "));
    let status = super::super::parse_porcelain(&output.stdout).unwrap();
    let summary = marks::summarize(&status.items, "", true);
    assert_eq!(
        summary.marks.get("new.rs"),
        Some(&super::super::GitMark::Untracked)
    );
    assert!(!summary.marks.contains_key("target"));
    assert_eq!(status.items.len(), 2);
}
