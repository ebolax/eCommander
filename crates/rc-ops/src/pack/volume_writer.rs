//! A seekable writer over bounded-size files. ZIP/7z can backpatch headers across volume
//! boundaries without ever creating an oversized single temporary archive.

use super::{
    PackFormat,
    write::{BUFFER, Feed, MemberKind, Spec},
};
use std::{
    fs::{File, OpenOptions},
    io::{self, Seek, SeekFrom, Write},
    path::Path,
};

const MAX_PARTS: u64 = 10_000;

pub(super) fn encode(spec: &Spec, size: u64, feed: &Feed) -> io::Result<Ready> {
    let minimum = if spec.level == 0 {
        spec.members
            .iter()
            .filter(|member| member.kind == MemberKind::File)
            .try_fold(0u64, |total, member| {
                total.checked_add(member.size).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "archive size overflow")
                })
            })?
    } else {
        0
    };
    let writer = VolumeWriter::new(&spec.temp, size, minimum, feed)?;
    let out = io::BufWriter::with_capacity(BUFFER, writer);
    let level = u32::from(spec.level);
    let out = match spec.format {
        PackFormat::Zip => {
            super::zip::write_into(out, &spec.members, level, spec.password.as_ref(), feed)?
        }
        PackFormat::SevenZ => super::sevenz::write_into(
            out,
            &spec.members,
            level,
            spec.solid,
            spec.password.as_ref(),
            feed,
        )?,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "only ZIP and 7z can be split",
            ));
        }
    };
    out.into_inner()
        .map_err(io::IntoInnerError::into_error)?
        .finish()
}

#[derive(Clone, Copy)]
pub(super) enum Naming {
    Numbered,
    RarSingle,
    RarParts { width: usize },
}

pub(super) struct Ready {
    pub naming: Naming,
    pub stage: tempfile::TempDir,
    pub count: u64,
}

pub(super) struct VolumeWriter<'a> {
    stage: tempfile::TempDir,
    feed: &'a Feed,
    size: u64,
    pos: u64,
    len: u64,
    created: u64,
    current: Option<(u64, File)>,
}

impl<'a> VolumeWriter<'a> {
    pub(super) fn new(temp: &Path, size: u64, minimum: u64, feed: &'a Feed) -> io::Result<Self> {
        if size == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "volume size must be positive",
            ));
        }
        // Store mode has a known lower bound; reject impossible tiny-volume requests before
        // creating thousands of files. Compressed streams still enforce the limit as they grow.
        if minimum.div_ceil(size) > MAX_PARTS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "archive volume count exceeds 10000",
            ));
        }
        feed.checkpoint()?;
        let stage = tempfile::Builder::new()
            .prefix(".ecommander-volumes-")
            .tempdir_in(temp.parent().unwrap_or(Path::new(".")))?;
        Ok(Self {
            stage,
            feed,
            size,
            pos: 0,
            len: 0,
            created: 0,
            current: None,
        })
    }

    fn select(&mut self, index: u64) -> io::Result<&mut File> {
        if index > MAX_PARTS {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "archive volume count exceeds 10000",
            ));
        }
        if !self
            .current
            .as_ref()
            .is_some_and(|(open, _)| *open == index)
        {
            if let Some((_, old)) = self.current.take() {
                old.sync_all()?;
            }
            while self.created < index {
                self.feed.checkpoint()?;
                self.created += 1;
                let part = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(self.stage.path().join(format!("new-{}", self.created)))?;
                if self.created < index {
                    part.set_len(self.size)?;
                    part.sync_all()?;
                }
            }
            let file = OpenOptions::new()
                .write(true)
                .open(self.stage.path().join(format!("new-{index}")))?;
            self.current = Some((index, file));
        }
        Ok(&mut self.current.as_mut().expect("selected volume").1)
    }

    pub(super) fn finish(mut self) -> io::Result<Ready> {
        self.feed.checkpoint()?;
        self.flush()?;
        if let Some((_, file)) = self.current.take() {
            file.sync_all()?;
        }
        if self.len == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "empty archive output",
            ));
        }
        Ok(Ready {
            naming: Naming::Numbered,
            stage: self.stage,
            count: self.len.div_ceil(self.size),
        })
    }
}

impl Write for VolumeWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.feed.checkpoint()?;
        if bytes.is_empty() {
            return Ok(0);
        }
        let index = self.pos / self.size + 1;
        let offset = self.pos % self.size;
        let count = bytes
            .len()
            .min(usize::try_from(self.size - offset).unwrap_or(usize::MAX));
        let file = self.select(index)?;
        file.seek(SeekFrom::Start(offset))?;
        let n = file.write(&bytes[..count])?;
        self.pos = self.pos.checked_add(n as u64).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "archive position overflow")
        })?;
        self.len = self.len.max(self.pos);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        if let Some((_, file)) = &mut self.current {
            file.flush()?;
        }
        Ok(())
    }
}

impl Seek for VolumeWriter<'_> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.pos = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.len.checked_add_signed(by),
            SeekFrom::Current(by) => self.pos.checked_add_signed(by),
        }
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek before archive start"))?;
        Ok(self.pos)
    }
}

#[cfg(test)]
#[path = "volume_writer_tests.rs"]
mod tests;
