use super::*;
#[test]
fn authorization_script_keeps_paths_literal_and_off_argv() {
    let script = script(
        Path::new("/Applications/e'Commander $(no).app/bin"),
        Path::new("/tmp/a\nb/socket"),
    )
    .unwrap();
    assert!(script.contains("'\\\\''"));
    assert!(script.contains("$(no)"));
    assert!(script.contains("--privileged-file-helper"));
    assert!(!script.contains("/tmp/a\nb"));
    assert!(script.contains("badm"));
}
#[test]
fn cancelled_request_does_not_start_authorization() {
    let active = std::sync::atomic::AtomicBool::new(false);
    let error = request(
        Request::Sync {
            path: "/does-not-exist".into(),
        },
        &active,
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Interrupted);
}

#[test]
fn inherited_nonblocking_socket_waits_for_delete_reply_and_keeps_session_usable() {
    use nix::unistd::{getgid, getuid};
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("protected-file");
    std::fs::write(&path, b"delete once").unwrap();
    let (mut client, server) = UnixStream::pair().unwrap();
    // Reproduce Darwin's accepted-socket state, without binding a listener in the sandbox.
    client.set_nonblocking(true).unwrap();
    configure(&client).unwrap();
    let helper = std::thread::spawn(move || {
        // The GUI may read before the helper starts executing the received operation.
        std::thread::sleep(Duration::from_millis(50));
        super::super::worker::serve(server, getuid(), getgid()).unwrap();
    });
    let deletion = Request::Remove {
        path: path.clone(),
        directory: false,
        recursive: false,
    };
    assert!(exchange(&mut client, &deletion).unwrap().unwrap().is_none());
    assert!(
        !path.exists(),
        "success must be acknowledged after deletion"
    );
    // An operation error must retain its real errno and must not consume the next reply.
    let error = exchange(&mut client, &deletion).unwrap().unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    let folder = directory.path().join("next-operation");
    assert!(
        exchange(
            &mut client,
            &Request::Mkdir {
                path: folder.clone(),
                recursive: false
            }
        )
        .unwrap()
        .unwrap()
        .is_none()
    );
    assert!(folder.is_dir());
    drop(client);
    helper.join().expect("helper loop must exit cleanly on EOF");
}
