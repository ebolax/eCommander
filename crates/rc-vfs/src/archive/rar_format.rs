//! RAR4/RAR5 decoding through the outer VFS and the existing bounded entry pipe.
//! Never use the decoder's disk extraction helpers: the operations queue owns paths, links,
//! conflicts and destination writes. Solid sessions retain their decoder for forward reads.
//!
//! UnRAR source code may be used in any software to handle
//! RAR archives without limitations free of charge, but cannot be
//! used to develop RAR (WinRAR) compatible archiver and to
//! re-create RAR compression algorithm, which is proprietary.
//! Distribution of modified UnRAR source code in separate form
//! or as a part of other software is permitted, provided that
//! full text of this paragraph, starting from "UnRAR source code"
//! words, is included in license, or in documentation if license
//! is not available, and in source code comments of resulting package.

use std::{
    io::{self, Write},
    path::Path,
};

use unrar_rs::{HostOs, LimitKind, Limits, MemberInfo, RarArchive, RarError};

use super::{
    ArchiveLimits, ArchivePassword, ArchiveSettings,
    pipe::{PipeWriter, Pumped},
    safety::Budget,
    session::{Feed, Request},
    source::{Source, io_error},
    tree::{RawEntry, RawKind, permission_bits, readonly_mode},
};
use crate::{Result, VfsError};

fn open(
    source: &Source,
    limits: &ArchiveLimits,
    password: Option<&ArchivePassword>,
) -> Result<RarArchive> {
    let reader = source.seekable()?;
    let opened = match password {
        Some(password) => RarArchive::open_with_password(reader, password.text()),
        None => RarArchive::open(reader),
    };
    let mut archive = opened.map_err(|error| rar_error(error, source.path()))?;
    let mut decoder_limits = Limits::default();
    decoder_limits.max_dict_size = limits.max_decoder_memory;
    decoder_limits.max_ppmd_arena_size = limits.max_decoder_memory;
    decoder_limits.max_unpacked_size = limits.max_unpacked_size;
    archive.set_limits(decoder_limits);
    if let Some(set) = source.volumes()?
        && set.kind == super::volumes::Kind::Rar
    {
        for (index, part) in set.parts.iter().enumerate().skip(1) {
            archive
                .add_volume(index, Box::new(source.part_seekable(&part.path)?))
                .map_err(|error| rar_error(error, source.path()))?;
        }
    }
    if archive.more_volumes()
        || archive
            .entries()
            .any(|member| !archive.missing_volumes(&member.name).is_empty())
    {
        return Err(super::volumes::damaged(
            source.path(),
            "a RAR volume is missing; all parts must be in the same folder",
        ));
    }
    Ok(archive)
}

pub(crate) fn scan(
    source: &Source,
    settings: &ArchiveSettings,
    password: Option<&ArchivePassword>,
) -> Result<Vec<RawEntry>> {
    let archive = open(source, &settings.limits, password)?;
    let path = source.path();
    let mut budget = Budget::new(&settings.limits, path).of_archive(source.len());
    let mut entries = Vec::new();
    for (index, member) in archive.entries().enumerate() {
        // Never silently expose an incomplete member as an empty file.
        let size = member
            .unpacked_size
            .ok_or_else(|| unsupported(path, "reading incomplete RAR volumes"))?;
        budget.admit(size, Some(member.compressed_size))?;
        settings
            .limits
            .check_decoder_memory(member.compression.dict_size, path)?;
        entries.push(describe(member, index as u64));
    }
    Ok(entries)
}

fn describe(member: MemberInfo, index: u64) -> RawEntry {
    let unix = matches!(member.host_os, HostOs::Unix | HostOs::Darwin);
    let attributes = member.attributes.0;
    let file_type = attributes & 0o170000;
    let kind = if member.is_symlink || (unix && file_type == 0o120000) {
        RawKind::Symlink(member.link_target.unwrap_or_default())
    } else if member.is_hardlink || member.is_file_copy {
        RawKind::Other
    } else if member.is_directory {
        RawKind::Dir
    } else if unix && file_type != 0 && file_type != 0o100000 {
        RawKind::Other
    } else {
        RawKind::File
    };
    // Keep the original name so our shared safety checks can flag traversal/prefixes.
    // The decoder's already-sanitized `name` would hide that information.
    let mut entry = RawEntry::new(member.raw_name, kind, index);
    entry.size = member.unpacked_size.unwrap_or(0);
    entry.packed = Some(member.compressed_size);
    entry.modified = member.mtime;
    entry.mode = unix.then(|| permission_bits(attributes as u32));
    entry.readonly = if unix {
        readonly_mode(entry.mode)
    } else {
        attributes & 1 != 0
    };
    entry.hidden = !unix && attributes & 2 != 0;
    entry.encrypted = member.is_encrypted;
    entry
}

pub(crate) fn serve(
    source: &Source,
    limits: &ArchiveLimits,
    password: Option<&ArchivePassword>,
    first: Request,
    feed: &mut Feed,
) {
    let mut archive = match open(source, limits, password) {
        Ok(archive) => archive,
        Err(error) => return first.fail(error),
    };
    let mut previous = None;
    let mut request = first;
    loop {
        let index = request.wanted.index;
        // A user can open entries out of archive order. Restart the solid dictionary before
        // moving back, while sequential Unpack keeps its existing decoding state.
        if previous.is_some_and(|last| index <= last) {
            archive.reset_solid_state();
        }
        let outcome = read_member(&mut archive, &request);
        previous = Some(index);
        match feed.finish(request, outcome) {
            Some(next) => request = next,
            None => return,
        }
    }
}

fn read_member(archive: &mut RarArchive, request: &Request) -> Result<Pumped> {
    let path = &request.wanted.path;
    let index = usize::try_from(request.wanted.index)
        .map_err(|_| VfsError::NotFound { path: path.clone() })?;
    let mut sink = Sink {
        writer: &request.writer,
        sent: 0,
        declared: request.wanted.size,
        abandoned: false,
        path,
    };
    let result = archive
        .by_index(index)
        .and_then(|entry| entry.copy_to(&mut sink));
    if sink.abandoned {
        return Ok(Pumped::Abandoned { sent: sink.sent });
    }
    result.map_err(|error| rar_error(error, path))?;
    if sink.sent != sink.declared {
        return Err(VfsError::ArchiveDamaged {
            path: path.clone(),
            reason: "entry shorter than its stated size".to_owned(),
        });
    }
    Ok(Pumped::Complete)
}

struct Sink<'a> {
    writer: &'a PipeWriter,
    sent: u64,
    declared: u64,
    abandoned: bool,
    path: &'a Path,
}

impl Write for Sink<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let total = self.sent.saturating_add(bytes.len() as u64);
        if total > self.declared {
            return Err(VfsError::ArchiveLimit {
                path: self.path.to_path_buf(),
                limit: "entry larger than its stated size",
            }
            .into_io());
        }
        if let Err(error) = self.writer.write_bytes(bytes) {
            self.abandoned = true;
            return Err(error);
        }
        self.sent = total;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn unsupported(path: &Path, operation: &'static str) -> VfsError {
    VfsError::Unsupported {
        path: path.to_path_buf(),
        operation,
    }
}

fn rar_error(error: RarError, path: &Path) -> VfsError {
    match error {
        RarError::Io(error) => io_error(error, path),
        RarError::EncryptedArchive | RarError::EncryptedMember { .. } => {
            VfsError::PasswordRequired {
                path: path.to_path_buf(),
            }
        }
        RarError::InvalidPassword | RarError::WrongPassword { .. } => VfsError::PasswordWrong {
            path: path.to_path_buf(),
        },
        RarError::DictionaryTooLarge { .. }
        | RarError::AllocationFailed { .. }
        | RarError::ResourceLimit {
            kind: LimitKind::PpmdArena | LimitKind::AddressSpace,
            ..
        } => VfsError::ArchiveDecoderMemory {
            path: path.to_path_buf(),
        },
        RarError::ResourceLimit { .. } => VfsError::ArchiveLimit {
            path: path.to_path_buf(),
            limit: "RAR resource limit",
        },
        RarError::MissingVolume { .. } => unsupported(path, "reading incomplete RAR volumes"),
        RarError::UnsupportedCompression { .. }
        | RarError::UnsupportedEncryption { .. }
        | RarError::UnsupportedFormat { .. }
        | RarError::UnsupportedFilter { .. }
        | RarError::UnsupportedEncryptionKdf { .. } => {
            unsupported(path, "decoding this RAR format")
        }
        other => VfsError::ArchiveDamaged {
            path: path.to_path_buf(),
            reason: other.to_string(),
        },
    }
}

#[cfg(test)]
#[path = "rar_format_tests.rs"]
mod tests;
