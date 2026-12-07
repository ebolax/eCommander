//! Validate native RAR output and stage it beside the destination for transactional publication.

use super::{
    volume_writer::{Naming, Ready},
    write::{Feed, Spec},
};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Seek},
    path::Path,
};

pub(super) fn prepare(
    spec: &Spec,
    workspace: &Path,
    archive: &Path,
    feed: &Feed,
) -> io::Result<Ready> {
    let mut parts = Vec::new();
    let naming = if spec.volume_size.is_some() {
        let mut width = 1;
        for entry in std::fs::read_dir(workspace)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(digits) = name
                .to_str()
                .and_then(|name| name.strip_prefix("output.part"))
                .and_then(|tail| tail.strip_suffix(".rar"))
            else {
                continue;
            };
            let index = digits.parse::<u64>().map_err(io::Error::other)?;
            if index == 0 || parts.len() >= 10_000 {
                return Err(io::Error::other("invalid RAR volume count"));
            }
            width = width.max(digits.len());
            parts.push((index, entry.path()));
        }
        Naming::RarParts { width }
    } else {
        parts.push((1, archive.to_path_buf()));
        Naming::RarSingle
    };
    parts.sort_by_key(|(index, _)| *index);
    if parts.is_empty()
        || parts
            .iter()
            .enumerate()
            .any(|(at, (index, _))| *index != at as u64 + 1)
    {
        return Err(io::Error::other("RAR produced an incomplete volume set"));
    }
    let stage = tempfile::Builder::new()
        .prefix(".rc-rar-")
        .tempdir_in(spec.temp.parent().unwrap_or(Path::new(".")))?;
    for (index, part) in &parts {
        feed.checkpoint()?;
        let mut file = File::open(part)?;
        let mut magic = [0; 8];
        file.read_exact(&mut magic)?;
        if !magic.starts_with(b"Rar!\x1a\x07\x00") && magic != *b"Rar!\x1a\x07\x01\x00" {
            return Err(io::Error::other(
                "RAR command did not produce a RAR archive",
            ));
        }
        file.rewind()?;
        let mut target = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(stage.path().join(format!("new-{index}")))?;
        let mut buffer = vec![0; super::write::BUFFER];
        loop {
            feed.checkpoint()?;
            let count = file.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            std::io::Write::write_all(&mut target, &buffer[..count])?;
        }
        target.sync_all()?;
    }
    Ok(Ready {
        stage,
        count: parts.len() as u64,
        naming,
    })
}

#[cfg(test)]
#[path = "rar_output_tests.rs"]
mod tests;
