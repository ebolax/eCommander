//! One helper connection per GUI process, serialized independently of ordinary file I/O.
use super::{Request, transport};
use crate::recover::LockOrRecover as _;
use nix::unistd::getuid;
use std::{
    io::{self, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

struct Session {
    socket: UnixStream,
    child: Option<Child>,
    _directory: tempfile::TempDir,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.socket.shutdown(std::net::Shutdown::Both);
        // osascript waits for the helper to exit on EOF. Reap without blocking GUI shutdown.
        if let Some(mut child) = self.child.take() {
            std::thread::spawn(move || {
                if let Err(error) = child.wait() {
                    tracing::warn!(%error, "admin helper wait failed");
                }
            });
        }
    }
}
static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static CONTROL: Mutex<Option<UnixStream>> = Mutex::new(None);
static CLOSING: AtomicBool = AtomicBool::new(false);
pub(super) fn shutdown() {
    CLOSING.store(true, Ordering::Release);
    if let Some(socket) = CONTROL.lock_or_recover("admin.control").take() {
        let _ = socket.shutdown(std::net::Shutdown::Both);
    }
}

pub(super) fn request(
    request: Request,
    active: &std::sync::atomic::AtomicBool,
) -> io::Result<Option<std::fs::File>> {
    let mut slot = SESSION.lock_or_recover("admin.session");
    let check = || {
        if active.load(Ordering::Acquire) && !CLOSING.load(Ordering::Acquire) {
            Ok(())
        } else {
            Err(io::Error::from(io::ErrorKind::Interrupted))
        }
    };
    check()?;
    if slot.is_none() {
        *slot = Some(start()?);
    }
    check()?;
    let socket = &mut slot.as_mut().expect("started helper").socket;
    let response = exchange(socket, &request);
    match response {
        Ok(result) => result,
        Err(error) => {
            // Never replay a request after disconnect: the operation may already have run.
            slot.take();
            Err(error)
        }
    }
}
/// Keep protocol errors separate from operation errors: a refused operation leaves
/// the helper usable, while a broken connection must never replay a mutation.
fn exchange(
    socket: &mut UnixStream,
    request: &Request,
) -> io::Result<io::Result<Option<std::fs::File>>> {
    transport::write(socket, request)?;
    let (errno, descriptor): (i32, bool) = transport::read(socket)?;
    if errno != 0 {
        return Ok(Err(io::Error::from_raw_os_error(errno)));
    }
    Ok(Ok(if descriptor {
        Some(transport::receive_file(socket)?)
    } else {
        None
    }))
}
fn configure(socket: &UnixStream) -> io::Result<()> {
    // Darwin can inherit O_NONBLOCK from the listening socket. A short delay between
    // executing a mutation and receiving its reply is normal, not an I/O failure.
    socket.set_nonblocking(false)?;
    socket.set_read_timeout(None)?;
    socket.set_write_timeout(Some(Duration::from_secs(30)))
}

fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}
fn script(program: &Path, socket: &Path) -> io::Result<String> {
    let program = program
        .to_str()
        .ok_or_else(|| io::Error::other("non-UTF-8 application path"))?;
    let socket = socket
        .to_str()
        .ok_or_else(|| io::Error::other("non-UTF-8 socket path"))?;
    let shell = format!(
        "exec {} --privileged-file-helper {} {} {} </dev/null >/dev/null 2>&1",
        quote(program),
        quote(socket),
        std::process::id(),
        getuid().as_raw()
    );
    let literal = shell
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    Ok(format!(
        "use scripting additions\nwith timeout of 2147483647 seconds\ntry\n\u{00ab}event sysoexec\u{00bb} \"{literal}\" given \u{00ab}class badm\u{00bb}:true\nreturn 0\non error number errorNumber\nreturn errorNumber\nend try\nend timeout\n"
    ))
}
fn start() -> io::Result<Session> {
    // A short, private directory avoids Darwin's Unix socket path length limit.
    let directory = tempfile::Builder::new()
        .prefix("ec-admin-")
        .tempdir_in("/tmp")?;
    let path = directory.path().join("socket");
    let listener = UnixListener::bind(&path)?;
    listener.set_nonblocking(true)?;
    let script = script(&std::env::current_exe()?, &path)?;
    let mut child = Command::new("/usr/bin/osascript")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let written = child
        .stdin
        .take()
        .expect("piped script")
        .write_all(script.as_bytes());
    if let Err(error) = written {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    let deadline = Instant::now() + Duration::from_secs(300);
    loop {
        if CLOSING.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        match listener.accept() {
            Ok((mut socket, _)) => {
                if transport::peer(&socket)?.0 == 0 {
                    configure(&socket)?;
                    let pid = transport::peer(&socket)?.2;
                    transport::write(&mut socket, &pid)?;
                    *CONTROL.lock_or_recover("admin.control") = Some(socket.try_clone()?);
                    return Ok(Session {
                        socket,
                        child: Some(child),
                        _directory: directory,
                    });
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        }
        if child.try_wait()?.is_some() {
            let mut output = String::new();
            if let Some(mut stdout) = child.stdout.take() {
                stdout.read_to_string(&mut output)?;
            }
            let code = output.trim().parse::<i32>().unwrap_or(-1);
            return Err(if code == -128 {
                io::Error::from(io::ErrorKind::Interrupted)
            } else {
                io::Error::other(format!("macOS authorization failed (code {code})"))
            });
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "administrator authorization timed out",
            ));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
