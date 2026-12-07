//! A gzip stream contains exactly one file; folders require a TAR container instead.

use std::{
    fs::File,
    io::{self, BufWriter},
    path::Path,
};

use super::{
    PackFormat, PackSettings,
    write::{Feed, Member, MemberKind},
};
use crate::OpsError;
use rc_vfs::{VfsError, VfsPath, unix_seconds};

pub(crate) fn check_sources(
    sources: &[VfsPath],
    target: &VfsPath,
    settings: &PackSettings,
) -> Result<(), OpsError> {
    if settings.format == PackFormat::Gzip && sources.len() > 1 && !settings.each_own_archive {
        return Err(VfsError::Unsupported {
            path: target.path.clone(),
            operation: "compressing multiple files into one gzip stream; use a separate archive for each file or tar.gz",
        }.into());
    }
    Ok(())
}

pub(super) fn write(
    out: BufWriter<File>,
    members: &[Member],
    level: u32,
    feed: &Feed,
) -> io::Result<File> {
    let [member] = members else {
        return Err(single_file_error());
    };
    if member.kind != MemberKind::File {
        return Err(single_file_error());
    }
    // Store only a basename, never the source's directory hierarchy, in the optional header.
    let name = Path::new(&member.name)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let mtime = member
        .modified
        .and_then(unix_seconds)
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(0);
    let mut encoder = flate2::GzBuilder::new()
        .filename(name.as_bytes())
        .mtime(mtime)
        .write(out, flate2::Compression::new(level));
    let mut source = feed.open(member)?;
    io::copy(&mut source, &mut encoder)?;
    encoder
        .finish()?
        .into_inner()
        .map_err(io::IntoInnerError::into_error)
}

fn single_file_error() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "gzip compresses one file; use tar.gz for folders",
    )
}
