//! Bounded messages and descriptor transfer on a private Unix socket.
#![allow(
    unsafe_code,
    reason = "Darwin peer credentials, SCM_RIGHTS descriptor ownership and exclusive rename FFI"
)]
use serde::{Serialize, de::DeserializeOwned};
use std::{
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::net::UnixStream,
    },
};
const LIMIT: usize = 64 * 1024;

pub(super) fn write<T: Serialize>(socket: &mut UnixStream, value: &T) -> io::Result<()> {
    let data = serde_json::to_vec(value).map_err(io::Error::other)?;
    if data.len() > LIMIT {
        return Err(io::Error::other("authorization request too large"));
    }
    socket.write_all(&(data.len() as u32).to_be_bytes())?;
    socket.write_all(&data)
}
pub(super) fn read<T: DeserializeOwned>(socket: &mut UnixStream) -> io::Result<T> {
    let mut size = [0; 4];
    socket.read_exact(&mut size)?;
    let size = u32::from_be_bytes(size) as usize;
    if size > LIMIT {
        return Err(io::Error::other("authorization request too large"));
    }
    let mut data = vec![0; size];
    socket.read_exact(&mut data)?;
    serde_json::from_slice(&data).map_err(io::Error::other)
}
pub(super) fn peer(socket: &UnixStream) -> io::Result<(u32, u32, i32)> {
    let (mut uid, mut gid, mut pid) = (0, 0, 0_i32);
    let mut size = std::mem::size_of_val(&pid) as nix::libc::socklen_t;
    // SAFETY: the socket is live; all output pointers address correctly sized scalars.
    unsafe {
        if nix::libc::getpeereid(socket.as_raw_fd(), &mut uid, &mut gid) != 0
            || nix::libc::getsockopt(
                socket.as_raw_fd(),
                0,
                nix::libc::LOCAL_PEERPID,
                (&mut pid as *mut i32).cast(),
                &mut size,
            ) != 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok((uid, gid, pid))
}
pub(super) fn send_file(socket: &UnixStream, file: &std::fs::File) -> io::Result<()> {
    use nix::libc;
    let mut byte = 1_u8;
    let mut control = [0_usize; 8];
    let mut iov = libc::iovec {
        iov_base: (&mut byte as *mut u8).cast(),
        iov_len: 1,
    };
    // SAFETY: zero is the initial empty msghdr; the header, payload and aligned control
    // storage remain live during sendmsg. CMSG_SPACE fits within control's 64 bytes.
    unsafe {
        let mut message: libc::msghdr = std::mem::zeroed();
        message.msg_iov = &mut iov;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen = libc::CMSG_SPACE(std::mem::size_of::<i32>() as u32);
        let header = libc::CMSG_FIRSTHDR(&message);
        (*header).cmsg_level = libc::SOL_SOCKET;
        (*header).cmsg_type = libc::SCM_RIGHTS;
        (*header).cmsg_len = libc::CMSG_LEN(std::mem::size_of::<i32>() as u32);
        std::ptr::write_unaligned(libc::CMSG_DATA(header).cast::<i32>(), file.as_raw_fd());
        if libc::sendmsg(socket.as_raw_fd(), &message, 0) != 1 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
pub(super) fn receive_file(socket: &UnixStream) -> io::Result<std::fs::File> {
    use nix::libc;
    let mut byte = 0_u8;
    let mut control = [0_usize; 8];
    let mut iov = libc::iovec {
        iov_base: (&mut byte as *mut u8).cast(),
        iov_len: 1,
    };
    let mut files = Vec::new();
    // SAFETY: message/control/iovec storage is aligned and live. Each received fd is
    // newly owned by this process and is immediately wrapped, including malformed input.
    unsafe {
        let mut message: libc::msghdr = std::mem::zeroed();
        message.msg_iov = &mut iov;
        message.msg_iovlen = 1;
        message.msg_control = control.as_mut_ptr().cast();
        message.msg_controllen = std::mem::size_of_val(&control) as u32;
        let count = libc::recvmsg(socket.as_raw_fd(), &mut message, 0);
        if count < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut header = libc::CMSG_FIRSTHDR(&message);
        while !header.is_null() {
            if (*header).cmsg_level == libc::SOL_SOCKET && (*header).cmsg_type == libc::SCM_RIGHTS {
                let size = (*header).cmsg_len.saturating_sub(libc::CMSG_LEN(0)) as usize;
                for index in 0..size / std::mem::size_of::<i32>() {
                    let fd =
                        std::ptr::read_unaligned(libc::CMSG_DATA(header).cast::<i32>().add(index));
                    files.push(std::fs::File::from_raw_fd(fd));
                }
            }
            header = libc::CMSG_NXTHDR(&message, header);
        }
        if count != 1 || message.msg_flags & libc::MSG_CTRUNC != 0 || files.len() != 1 {
            return Err(io::Error::other("invalid authorization descriptor"));
        }
    }
    let file = files.remove(0);
    use nix::fcntl::{FcntlArg, FdFlag, fcntl};
    fcntl(&file, FcntlArg::F_SETFD(FdFlag::FD_CLOEXEC)).map_err(io::Error::from)?;
    Ok(file)
}

#[cfg(test)]
#[path = "transport_tests.rs"]
mod tests;

pub(crate) fn rename_exclusive(from: &std::path::Path, to: &std::path::Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt as _;
    let from = std::ffi::CString::new(from.as_os_str().as_bytes())?;
    let to = std::ffi::CString::new(to.as_os_str().as_bytes())?;
    // SAFETY: both strings are live NUL-terminated paths; RENAME_EXCL prevents replacement.
    let status =
        unsafe { nix::libc::renamex_np(from.as_ptr(), to.as_ptr(), nix::libc::RENAME_EXCL) };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
