//! Only the configured RAR program edits the private copy. Its delete arguments are
//! masks, so resolve indices against the original order and verify the whole result.

use super::{Old, Paced, Refused, Rewrite, Stats, normalize, open_old, refused};
use crate::pack::{
    rar::{run_update, stage},
    write::{Feed, MemberKind},
};
use rc_vfs::ArchiveLimits;
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, File},
    io::{self, BufWriter, Read, Seek},
    path::Path,
    process::Command,
};
use unicode_normalization::UnicodeNormalization;
use unrar_rs::{RarArchive, RarError, probe_volume};

fn unsupported() -> io::Error {
    refused(Refused::NotModifiable)
}
fn mismatch() -> io::Error {
    refused(Refused::Unverified)
}

fn decode(error: RarError) -> io::Error {
    match error {
        RarError::EncryptedArchive | RarError::EncryptedMember { .. } => {
            refused(Refused::Encrypted)
        }
        RarError::Io(error) => error,
        _ => unsupported(),
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Signature {
    dir: bool,
    size: u64,
    crc: Option<u32>,
    link: Option<String>,
}

fn inspect(path: &Path, limits: &ArchiveLimits) -> io::Result<Vec<(Old, Signature)>> {
    let mut file = open_old(path)?;
    let probe = probe_volume(&mut file).map_err(decode)?;
    if probe.is_header_encrypted || probe.has_encrypted_files {
        return Err(refused(Refused::Encrypted));
    }
    if probe.is_multi_volume
        || probe.has_next_volume
        || probe.files.iter().any(|f| f.split_before || f.split_after)
    {
        return Err(unsupported());
    }
    drop(probe);
    file.rewind()?;
    let archive = RarArchive::open(file).map_err(decode)?;
    if archive.is_locked() || archive.more_volumes() || archive.len() as u64 > limits.max_entries {
        return Err(unsupported());
    }
    let mut names = HashSet::new();
    let mut budget = limits.max_unpacked_size;
    let mut entries = Vec::new();
    for (index, member) in archive.entries().enumerate() {
        if member.is_encrypted {
            return Err(refused(Refused::Encrypted));
        }
        let size = member.unpacked_size.ok_or_else(unsupported)?;
        budget = budget.checked_sub(size).ok_or_else(unsupported)?;
        let name = normalize(&member.raw_name);
        // The panel can display cleaned names and duplicate entries. Neither is
        // safe to address with a name-based external editor.
        if name.is_empty()
            || name != member.raw_name.replace('\\', "/").trim_end_matches('/')
            || name.split('/').any(|s| matches!(s, "" | "." | ".."))
            || name.chars().any(char::is_control)
            || !names.insert(name.nfc().collect::<String>().to_lowercase())
            || member.compression.dict_size > limits.max_decoder_memory
            || member.is_hardlink
            || member.is_file_copy
            || member.version.is_some()
        {
            return Err(unsupported());
        }
        let dir = member.is_directory;
        let old = Old {
            index: index as u64,
            name,
            dir,
            size,
            modified: member.mtime,
        };
        entries.push((
            old,
            Signature {
                dir,
                size,
                crc: member.crc32,
                link: member.link_target,
            },
        ));
    }
    Ok(entries)
}

pub(super) fn scan(path: &Path, limits: &ArchiveLimits) -> io::Result<Vec<Old>> {
    Ok(inspect(path, limits)?
        .into_iter()
        .map(|(old, _)| old)
        .collect())
}

// RAR removes the container on deletion of its last member. Preserve the panel's
// archive as an empty RAR5 (signature, main header and end header, no data).
const EMPTY: &[u8] =
    b"Rar!\x1a\x07\x01\x00\xc1\xdf\x5f\x56\x03\x01\x04\x00\x1d\x77\x56\x51\x03\x05\x04\x00";

fn command(tool: &Path, dir: &Path, action: &str) -> Command {
    let mut cmd = Command::new(tool);
    cmd.current_dir(dir)
        .args([action, "-cfg-", "-idq", "-y", "-@"]);
    cmd
}

fn crc(path: &Path, feed: &Feed) -> io::Result<u32> {
    let mut reader = Paced::new(File::open(path)?, feed);
    let mut hash = crc32fast::Hasher::new();
    let mut buf = vec![0; 65536];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            return Ok(hash.finalize());
        }
        hash.update(&buf[..n]);
    }
}

pub(super) fn rewrite(
    job: &Rewrite,
    feed: &Feed,
    mut out: BufWriter<File>,
) -> io::Result<(File, Stats)> {
    let (tool, original) = job.rar.as_ref().ok_or_else(unsupported)?;
    let work = tempfile::tempdir()?;
    let archive = work.path().join("update.rar");
    let input = work.path().join("input");
    fs::create_dir(&input)?;
    io::copy(
        &mut Paced::new(open_old(&job.old)?, feed),
        &mut File::create_new(&archive)?,
    )?;
    let before = inspect(&archive, &job.limits)?;
    if !before.iter().map(|(old, _)| old).eq(original) {
        return Err(mismatch());
    }
    let mut expected = BTreeMap::new();
    let mut parents = HashSet::new();
    let mut delete = Vec::new();
    for (old, signature) in before {
        if job.remove.contains(&old.index) {
            if old.name.contains(['*', '?']) {
                return Err(unsupported());
            }
            delete.push(old.name);
        } else {
            expected.insert(old.name, signature);
        }
    }
    if delete.len() != job.remove.len() {
        return Err(mismatch());
    }
    // Bound argv and avoid deleting an explicit directory before its children.
    delete.sort_by_key(|name| std::cmp::Reverse(name.matches('/').count()));
    for group in delete.chunks(64) {
        let mut cmd = command(tool, &input, "d");
        cmd.arg("--").arg(&archive).args(group);
        run_update(&mut cmd, feed)?;
    }
    if expected.is_empty() && !archive.try_exists()? {
        fs::write(&archive, EMPTY)?;
    }
    if !job.members.is_empty() {
        let _restore = stage(&input, &job.members, feed)?;
        for member in &job.members {
            let name = &member.name;
            parents.extend(Path::new(name).ancestors().skip(1));
            let signature = match &member.kind {
                MemberKind::Dir => Signature {
                    dir: true,
                    size: 0,
                    crc: None,
                    link: None,
                },
                MemberKind::File => Signature {
                    dir: false,
                    size: member.size,
                    crc: Some(crc(&input.join(name), feed)?),
                    link: None,
                },
                MemberKind::Link(target) => Signature {
                    dir: false,
                    size: 0,
                    crc: Some(0),
                    link: Some(target.clone()),
                },
            };
            if expected.insert(name.clone(), signature).is_some() {
                return Err(mismatch());
            }
        }
        let mut cmd = command(tool, &input, "a");
        cmd.args(["-ol", "-r"])
            .arg(format!("-m{}", job.level.min(5)))
            .arg(if job.solid { "-s" } else { "-s-" })
            .arg("--")
            .arg(&archive)
            .arg(".");
        run_update(&mut cmd, feed)?;
    }
    let after = inspect(&archive, &job.limits)?;
    let count = after.len() as u64;
    for (entry, signature) in after {
        match expected.remove(&entry.name) {
            Some(want) if want == signature => {}
            // RAR also stores implicit parents when adding inside an archive.
            None if entry.dir && parents.contains(Path::new(&entry.name)) => {}
            _ => return Err(mismatch()),
        }
    }
    if !expected.is_empty() {
        return Err(mismatch());
    }
    if job.verify && count != 0 {
        let mut cmd = command(tool, &input, "t");
        cmd.arg("--").arg(&archive);
        run_update(&mut cmd, feed)?;
    }
    io::copy(&mut Paced::new(open_old(&archive)?, feed), &mut out)?;
    feed.checkpoint()?;
    Ok((
        out.into_inner()?,
        Stats {
            entries: count,
            ..Stats::default()
        },
    ))
}

#[cfg(test)]
#[path = "rar_tests.rs"]
mod tests;
