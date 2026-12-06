use std::{ffi::OsStr, path::Path};

use super::*;
use crate::{
    Command, VfsPath,
    test_support::{headless_with_db, open, tree},
};

#[tokio::test]
async fn default_terminal_uses_the_active_panel_folder_and_leaves_panels_unchanged() {
    let left = tree(&[("cursor.txt", "")]);
    let right = tree(&[("folder's \u{130} $HOME; echo/", "")]);
    let engine = open(left.path(), right.path()).await;
    let expected = right.path().join("folder's \u{130} $HOME; echo");
    engine
        .dispatch(Command::Navigate {
            panel: Some(PanelId::Right),
            path: expected.to_string_lossy().into_owned(),
        })
        .await
        .unwrap();
    engine
        .dispatch(Command::SwitchActivePanel {
            panel: Some(PanelId::Right),
        })
        .await
        .unwrap();
    let folder = expected.clone();
    engine
        .external_terminal_using(None, move |app, cwd| {
            assert_eq!(app, Path::new(DEFAULT_EXTERNAL_TERMINAL));
            assert_eq!(cwd, folder);
            Ok(())
        })
        .await
        .unwrap();
    assert_eq!(
        engine.snapshot(Some(PanelId::Right)).path,
        VfsPath::local(expected)
    );
    assert_eq!(
        engine.snapshot(Some(PanelId::Left)).path,
        VfsPath::local(left.path())
    );
    engine
        .external_terminal_using(Some(PanelId::Left), move |_, cwd| {
            assert_eq!(cwd, left.path());
            Ok(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn settings_changes_apply_on_the_next_launch_and_empty_restores_system_terminal() {
    let root = tree(&[]);
    let engine = headless_with_db(root.path()).await;
    for stored in [
        "/Applications/My Terminal's.app",
        "",
        "/Applications/Another.app",
    ] {
        engine
            .set_protected_setting(EXTERNAL_TERMINAL_KEY, &serde_json::json!(stored))
            .await
            .unwrap();
        let expected = if stored.is_empty() {
            DEFAULT_EXTERNAL_TERMINAL
        } else {
            stored
        };
        engine
            .external_terminal_using(None, move |app, _| {
                assert_eq!(app, Path::new(expected));
                Ok(())
            })
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn launch_failures_and_nonlocal_folders_do_not_open_an_unrelated_local_folder() {
    let root = tree(&[]);
    let engine = open(root.path(), root.path()).await;
    let error = engine
        .external_terminal_using(None, |_, _| Err(std::io::Error::other("refused")))
        .await
        .unwrap_err();
    assert!(matches!(error, EngineError::ExternalTerminalFailed { .. }));
    // A backend identity must be checked even if its path also exists locally.
    for backend in [
        BackendId::Sftp { connection_id: 1 },
        BackendId::Archive {
            outer: Box::new(VfsPath::local(root.path().join("test.zip"))),
            format: rc_vfs::ArchiveFormat::Zip,
        },
    ] {
        engine.state().panel_mut(PanelId::Left).path.backend = backend;
        assert!(matches!(
            engine
                .external_terminal_using(None, |_, _| panic!("must not launch"))
                .await
                .unwrap_err(),
            EngineError::ExternalTerminalLocalOnly
        ));
    }
}

#[test]
fn launch_services_receives_literal_paths_without_shell_interpolation() {
    let app = Path::new("/Applications/Terminal's \u{130}.app");
    let folder = Path::new("/tmp/a folder; $(echo unsafe)");
    let command = launch_command(app, folder);
    assert_eq!(command.get_program(), OsStr::new("/usr/bin/open"));
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        [
            OsStr::new("-a"),
            app.as_os_str(),
            OsStr::new("--"),
            folder.as_os_str()
        ]
    );
    assert_eq!(command.get_current_dir(), Some(folder));
}
