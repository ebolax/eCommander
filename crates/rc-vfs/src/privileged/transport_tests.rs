use super::*;
#[test]
fn descriptor_preserves_contents_and_is_close_on_exec() {
    use std::io::{Seek, SeekFrom};
    let (sender, receiver) = UnixStream::pair().unwrap();
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(b"protected contents").unwrap();
    file.seek(SeekFrom::Start(0)).unwrap();
    send_file(&sender, &file).unwrap();
    let mut received = receive_file(&receiver).unwrap();
    let mut text = String::new();
    received.read_to_string(&mut text).unwrap();
    assert_eq!(text, "protected contents");
    use nix::fcntl::{FcntlArg, FdFlag, fcntl};
    assert_ne!(
        fcntl(&received, FcntlArg::F_GETFD).unwrap() & FdFlag::FD_CLOEXEC.bits(),
        0
    );
}
#[test]
fn rejects_oversized_frames_and_missing_descriptors() {
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    sender
        .write_all(&((LIMIT + 1) as u32).to_be_bytes())
        .unwrap();
    assert!(read::<String>(&mut receiver).is_err());
    sender.write_all(&[1]).unwrap();
    assert!(receive_file(&receiver).is_err());
}
#[test]
fn paths_round_trip_as_data() {
    let (mut sender, mut receiver) = UnixStream::pair().unwrap();
    let request = super::super::Request::Remove {
        path: "/tmp/'\"$(touch nope)\n.txt".into(),
        directory: false,
        recursive: false,
    };
    write(&mut sender, &request).unwrap();
    let decoded: super::super::Request = read(&mut receiver).unwrap();
    assert_eq!(
        serde_json::to_value(request).unwrap(),
        serde_json::to_value(decoded).unwrap()
    );
}

#[test]
fn connected_socket_identifies_peer_process_and_user() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("socket");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let client = UnixStream::connect(&path).unwrap();
    let (server, _) = listener.accept().unwrap();
    for socket in [&client, &server] {
        let (uid, _, pid) = peer(socket).unwrap();
        assert_eq!(uid, nix::unistd::getuid().as_raw());
        assert_eq!(pid, std::process::id() as i32);
    }
}
