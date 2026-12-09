//! The root worker has no GUI, stores, shell-command endpoint or network listener.
use super::{Request, transport};
use crate::{LocalFs, Vfs, VfsError};
use nix::unistd::{Gid, Uid, fchown, getuid};
use std::{
    fs::{File, OpenOptions},
    io,
    os::unix::{fs::OpenOptionsExt, net::UnixStream},
    path::Path,
};
use transport::rename_exclusive;

pub(super) fn entry() -> Option<i32> {
    let mut args = std::env::args_os().skip(1);
    if args.next()?.as_os_str() != "--privileged-file-helper" {
        return None;
    }
    Some(
        (|| -> io::Result<i32> {
            if !getuid().is_root() {
                return Ok(1);
            }
            let socket = args
                .next()
                .ok_or_else(|| io::Error::other("missing socket"))?;
            let parent: i32 = args
                .next()
                .and_then(|arg| arg.to_str()?.parse().ok())
                .ok_or_else(|| io::Error::other("missing parent"))?;
            let uid: u32 = args
                .next()
                .and_then(|arg| arg.to_str()?.parse().ok())
                .ok_or_else(|| io::Error::other("missing user"))?;
            if args.next().is_some() || uid == 0 {
                return Ok(1);
            }
            let mut socket = UnixStream::connect(socket)?;
            let (peer_uid, peer_gid, peer_pid) = transport::peer(&socket)?;
            if peer_uid != uid || peer_pid != parent {
                return Ok(1);
            }
            let own_pid: i32 = transport::read(&mut socket)?;
            if own_pid != std::process::id() as i32 {
                return Ok(1);
            }
            serve(socket, Uid::from_raw(peer_uid), Gid::from_raw(peer_gid))?;
            Ok(0)
        })()
        .unwrap_or(1),
    )
}
/// Run the same request loop in tests over a socket pair, without system authorization.
pub(super) fn serve(mut socket: UnixStream, uid: Uid, gid: Gid) -> io::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    loop {
        let request: Request = match transport::read(&mut socket) {
            Ok(request) => request,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset
                ) =>
            {
                break;
            }
            Err(error) => return Err(error),
        };
        let response = runtime.block_on(execute(request, uid, gid));
        match response {
            Ok(file) => {
                transport::write(&mut socket, &(0_i32, file.is_some()))?;
                if let Some(file) = file {
                    transport::send_file(&socket, &file)?;
                }
            }
            Err(error) => transport::write(
                &mut socket,
                &(error.raw_os_error().unwrap_or(nix::libc::EIO), false),
            )?,
        }
    }
    Ok(())
}

fn validate(path: &Path) -> io::Result<()> {
    if !path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
    {
        return Err(io::Error::from_raw_os_error(nix::libc::EINVAL));
    }
    Ok(())
}
fn vfs_error(error: VfsError) -> io::Error {
    use nix::libc;
    io::Error::from_raw_os_error(match error {
        VfsError::Io { source, .. } => return source,
        VfsError::PermissionDenied { .. } => libc::EACCES,
        VfsError::NotFound { .. } => libc::ENOENT,
        VfsError::AlreadyExists { .. } => libc::EEXIST,
        VfsError::NotADirectory { .. } => libc::ENOTDIR,
        VfsError::IsADirectory { .. } => libc::EISDIR,
        VfsError::DirectoryNotEmpty { .. } => libc::ENOTEMPTY,
        VfsError::Unsupported { .. } => libc::ENOTSUP,
        _ => libc::EIO,
    })
}

async fn execute(request: Request, uid: Uid, gid: Gid) -> io::Result<Option<File>> {
    let fs = LocalFs;
    match request {
        Request::Open { path, mode } => {
            validate(&path)?;
            if mode > 3 {
                return Err(io::Error::from_raw_os_error(nix::libc::EINVAL));
            }
            let mut options = OpenOptions::new();
            options
                .custom_flags(nix::libc::O_NOFOLLOW | nix::libc::O_NONBLOCK | nix::libc::O_CLOEXEC);
            if mode == 0 {
                options.read(true);
            } else {
                options.write(true).create_new(true);
            }
            let (file, created) = match options.open(&path) {
                Ok(file) => (file, mode != 0),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists && mode >= 2 => {
                    let mut options = OpenOptions::new();
                    options.write(true).append(mode == 3).custom_flags(
                        nix::libc::O_NOFOLLOW | nix::libc::O_NONBLOCK | nix::libc::O_CLOEXEC,
                    );
                    (options.open(&path)?, false)
                }
                Err(error) => return Err(error),
            };
            if !file.metadata()?.is_file() {
                return Err(io::Error::from_raw_os_error(nix::libc::EINVAL));
            }
            if mode == 2 && !created {
                file.set_len(0)?;
            }
            if created {
                fchown(&file, Some(uid), Some(gid)).map_err(io::Error::from)?;
            }
            return Ok(Some(file));
        }
        Request::Mkdir { path, recursive } => {
            validate(&path)?;
            make_directory(&path, recursive, uid, gid)?;
        }
        Request::Rename {
            from,
            to,
            exclusive,
        } => {
            validate(&from)?;
            validate(&to)?;
            if exclusive {
                rename_exclusive(&from, &to)?;
            } else {
                std::fs::rename(from, to)?;
            }
        }
        Request::Remove {
            path,
            directory,
            recursive,
        } => {
            validate(&path)?;
            if directory {
                fs.remove_dir(&path, recursive).await.map_err(vfs_error)?;
            } else {
                fs.remove_file(&path).await.map_err(vfs_error)?;
            }
        }
        Request::Modified { path, time } => {
            validate(&path)?;
            fs.set_mtime(&path, time).await.map_err(vfs_error)?;
        }
        Request::Created {
            original,
            replacement,
        } => {
            validate(&original)?;
            validate(&replacement)?;
            fs.preserve_created(&original, &replacement)
                .await
                .map_err(vfs_error)?;
        }
        Request::Attributes { path, change } => {
            validate(&path)?;
            fs.set_attributes(&path, change).await.map_err(vfs_error)?;
        }
        Request::Properties { path, change } => {
            validate(&path)?;
            fs.set_properties(&path, change).await.map_err(vfs_error)?;
        }
        Request::Link { path, target, kind } => {
            validate(&path)?;
            fs.create_link(&path, &target, kind)
                .await
                .map_err(vfs_error)?;
        }
        Request::Sync { path } => {
            validate(&path)?;
            fs.sync(&path).await.map_err(vfs_error)?;
        }
        Request::Trash { path, folder } => {
            validate(&path)?;
            validate(&folder)?;
            use std::os::unix::fs::MetadataExt as _;
            let meta = std::fs::symlink_metadata(&folder)?;
            if !meta.is_dir() || meta.uid() != uid.as_raw() || meta.mode() & 0o077 != 0 {
                return Err(io::Error::from_raw_os_error(nix::libc::EACCES));
            }
            let name = path
                .file_name()
                .ok_or_else(|| io::Error::from_raw_os_error(nix::libc::EINVAL))?;
            for index in 0..10_000 {
                let candidate = if index == 0 {
                    folder.join(name)
                } else {
                    let mut name = name.to_os_string();
                    name.push(format!(" ({index})"));
                    folder.join(name)
                };
                match rename_exclusive(&path, &candidate) {
                    Ok(()) => return Ok(None),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error),
                }
            }
            return Err(io::Error::from_raw_os_error(nix::libc::EEXIST));
        }
    }
    Ok(None)
}

#[cfg(test)]
#[path = "worker_tests.rs"]
mod tests;

fn make_directory(path: &Path, recursive: bool, uid: Uid, gid: Gid) -> io::Result<()> {
    if recursive {
        match std::fs::metadata(path) {
            Ok(meta) if meta.is_dir() => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                if let Some(parent) = path.parent() {
                    make_directory(parent, true, uid, gid)?;
                }
            }
            _ => {}
        }
    }
    match std::fs::create_dir(path) {
        Err(error)
            if recursive && error.kind() == io::ErrorKind::AlreadyExists && path.is_dir() =>
        {
            return Ok(());
        }
        result => result?,
    }
    let directory = OpenOptions::new()
        .read(true)
        .custom_flags(nix::libc::O_DIRECTORY | nix::libc::O_NOFOLLOW)
        .open(path)?;
    fchown(&directory, Some(uid), Some(gid)).map_err(io::Error::from)
}
