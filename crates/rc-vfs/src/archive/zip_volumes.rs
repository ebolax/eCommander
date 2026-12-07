//! Normalize split ZIP metadata into a temporary central directory. File data stays in its
//! original VFS volumes; ZIP64 offsets address their concatenation without buffering payloads.

use super::{
    source::{ReadSeek, SeekReader},
    volumes::Reader,
};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
};

const MAX_DIRECTORY: u64 = 256 << 20;
const MAX_ENTRIES: u64 = 1_000_000;

/// A final .zip alone must not be mistaken for a complete ordinary archive. The ZIP crate
/// can otherwise list its directory even when all preceding disks are absent.
pub(crate) fn expects_other_disks(source: &super::source::Source) -> crate::Result<bool> {
    let mut reader = source.part_seekable(source.path())?;
    let mut check = || -> io::Result<bool> {
        let len = reader.seek(SeekFrom::End(0))?;
        let count = len.min(65_557) as usize;
        reader.seek(SeekFrom::End(-(count as i64)))?;
        let mut tail = vec![0; count];
        reader.read_exact(&mut tail)?;
        let Some(at) = (0..tail.len().saturating_sub(21)).rev().find(|&i| {
            &tail[i..i + 4] == b"PK\x05\x06"
                && i + 22 + usize::from(u16_at(&tail, i + 20)) == tail.len()
        }) else {
            return Ok(false);
        };
        let end = &tail[at..];
        let disk = u16_at(end, 4);
        let cd_disk = u16_at(end, 6);
        if (disk != u16::MAX && disk > 0) || (cd_disk != u16::MAX && cd_disk > 0) {
            return Ok(true);
        }
        if disk == u16::MAX
            || cd_disk == u16::MAX
            || u16_at(end, 10) == u16::MAX
            || u32_at(end, 12) == u32::MAX
            || u32_at(end, 16) == u32::MAX
        {
            if at >= 20 && &tail[at - 20..at - 16] == b"PK\x06\x07" {
                return Ok(u32_at(&tail, at - 4) > 1);
            }
        }
        Ok(false)
    };
    check().map_err(|error| super::source::io_error(error, source.path()))
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}
fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}
fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().expect("eight bytes"))
}
fn take64(bytes: &mut &[u8]) -> io::Result<u64> {
    if bytes.len() < 8 {
        return Err(invalid("truncated ZIP64 extra field"));
    }
    let value = u64_at(bytes, 0);
    *bytes = &bytes[8..];
    Ok(value)
}
fn at(reader: &mut Reader, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    reader.seek(SeekFrom::Start(offset))?;
    let mut bytes = vec![0; len];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}
fn global(reader: &Reader, disk: u64, relative: u64) -> io::Result<u64> {
    let offset = *reader
        .offsets
        .get(usize::try_from(disk).map_err(|_| invalid("invalid ZIP disk"))?)
        .ok_or_else(|| invalid("a ZIP volume is missing"))?;
    offset
        .checked_add(relative)
        .ok_or_else(|| invalid("ZIP offset overflow"))
}

struct Directory {
    start: u64,
    size: u64,
    entries: u64,
    comment: Vec<u8>,
}

fn directory(reader: &mut Reader) -> io::Result<Directory> {
    let count = reader.len().min(65_557);
    let start = reader.len() - count;
    let tail = at(reader, start, count as usize)?;
    let end = (0..tail.len().saturating_sub(21))
        .rev()
        .find(|&i| {
            &tail[i..i + 4] == b"PK\x05\x06"
                && i + 22 + usize::from(u16_at(&tail, i + 20)) == tail.len()
        })
        .ok_or_else(|| invalid("the final ZIP directory is missing or truncated"))?;
    let eocd = &tail[end..];
    let mut disk = u64::from(u16_at(eocd, 4));
    let mut cd_disk = u64::from(u16_at(eocd, 6));
    let mut entries = u64::from(u16_at(eocd, 10));
    let mut size = u64::from(u32_at(eocd, 12));
    let mut relative = u64::from(u32_at(eocd, 16));
    if disk == u64::from(u16::MAX)
        || cd_disk == u64::from(u16::MAX)
        || entries == u64::from(u16::MAX)
        || size == u64::from(u32::MAX)
        || relative == u64::from(u32::MAX)
    {
        let locator_at = (start + end as u64)
            .checked_sub(20)
            .ok_or_else(|| invalid("missing ZIP64 locator"))?;
        let locator = at(reader, locator_at, 20)?;
        if &locator[..4] != b"PK\x06\x07" || u32_at(&locator, 16) as usize != reader.offsets.len() {
            return Err(invalid("invalid ZIP64 volume locator"));
        }
        let record_at = global(reader, u64::from(u32_at(&locator, 4)), u64_at(&locator, 8))?;
        let record = at(reader, record_at, 56)?;
        if &record[..4] != b"PK\x06\x06" || u64_at(&record, 4) < 44 {
            return Err(invalid("invalid ZIP64 directory"));
        }
        disk = u64::from(u32_at(&record, 16));
        cd_disk = u64::from(u32_at(&record, 20));
        entries = u64_at(&record, 32);
        size = u64_at(&record, 40);
        relative = u64_at(&record, 48);
    }
    if disk + 1 != reader.offsets.len() as u64 {
        return Err(invalid("ZIP volume count does not match its directory"));
    }
    let offset = global(reader, cd_disk, relative)?;
    if entries > MAX_ENTRIES
        || size > MAX_DIRECTORY
        || offset
            .checked_add(size)
            .is_none_or(|end| end > reader.len())
    {
        return Err(invalid("invalid or oversized split ZIP central directory"));
    }
    Ok(Directory {
        start: offset,
        size,
        entries,
        comment: eocd[22..].to_vec(),
    })
}

fn rewrite_record(reader: &mut Reader, out: &mut File) -> io::Result<()> {
    let mut fixed = [0; 46];
    reader.read_exact(&mut fixed)?;
    if &fixed[..4] != b"PK\x01\x02" {
        return Err(invalid("invalid split ZIP central header"));
    }
    let n = usize::from(u16_at(&fixed, 28));
    let e = usize::from(u16_at(&fixed, 30));
    let c = usize::from(u16_at(&fixed, 32));
    let mut name = vec![0; n];
    reader.read_exact(&mut name)?;
    let mut extra = vec![0; e];
    reader.read_exact(&mut extra)?;
    let mut comment = vec![0; c];
    reader.read_exact(&mut comment)?;
    let mut rest = extra.as_slice();
    let mut kept = Vec::new();
    let mut zip64 = None;
    while !rest.is_empty() {
        if rest.len() < 4 {
            return Err(invalid("truncated ZIP extra field"));
        }
        let len = usize::from(u16_at(rest, 2));
        if rest.len() < 4 + len {
            return Err(invalid("truncated ZIP extra field"));
        }
        if u16_at(rest, 0) == 1 {
            if zip64.replace(&rest[4..4 + len]).is_some() {
                return Err(invalid("duplicate ZIP64 field"));
            }
        } else {
            kept.extend_from_slice(&rest[..4 + len]);
        }
        rest = &rest[4 + len..];
    }
    let mut old = zip64.unwrap_or_default();
    let mut updated = Vec::new();
    if u32_at(&fixed, 24) == u32::MAX {
        updated.extend(take64(&mut old)?.to_le_bytes());
    }
    if u32_at(&fixed, 20) == u32::MAX {
        updated.extend(take64(&mut old)?.to_le_bytes());
    }
    let local = if u32_at(&fixed, 42) == u32::MAX {
        take64(&mut old)?
    } else {
        u64::from(u32_at(&fixed, 42))
    };
    let disk = if u16_at(&fixed, 34) == u16::MAX {
        if old.len() < 4 {
            return Err(invalid("missing ZIP64 disk number"));
        }
        u64::from(u32_at(old, 0))
    } else {
        u64::from(u16_at(&fixed, 34))
    };
    let offset = global(reader, disk, local)?;
    if offset >= reader.len() {
        return Err(invalid("ZIP local header lies outside its volumes"));
    }
    updated.extend(offset.to_le_bytes());
    kept.extend(1u16.to_le_bytes());
    kept.extend((updated.len() as u16).to_le_bytes());
    kept.extend(updated);
    let extra_len =
        u16::try_from(kept.len()).map_err(|_| invalid("ZIP extra fields are too large"))?;
    let version = u16_at(&fixed, 6).max(45);
    fixed[6..8].copy_from_slice(&version.to_le_bytes());
    fixed[30..32].copy_from_slice(&extra_len.to_le_bytes());
    fixed[34..36].fill(0);
    fixed[42..46].fill(255);
    out.write_all(&fixed)?;
    out.write_all(&name)?;
    out.write_all(&kept)?;
    out.write_all(&comment)
}

pub(crate) fn normalize(mut reader: Reader) -> io::Result<SeekReader> {
    let directory = directory(&mut reader)?;
    let mut tail = tempfile::tempfile()?;
    reader.seek(SeekFrom::Start(directory.start))?;
    for _ in 0..directory.entries {
        rewrite_record(&mut reader, &mut tail)?;
        if reader.stream_position()? > directory.start + directory.size
            || tail.stream_position()? > MAX_DIRECTORY
        {
            return Err(invalid("split ZIP directory exceeds its declared size"));
        }
    }
    let size = tail.stream_position()?;
    let raw_len = reader.len();
    let mut record = Vec::new();
    record.extend(b"PK\x06\x06");
    record.extend(44u64.to_le_bytes());
    record.extend(45u16.to_le_bytes());
    record.extend(45u16.to_le_bytes());
    record.extend(0u32.to_le_bytes());
    record.extend(0u32.to_le_bytes());
    record.extend(directory.entries.to_le_bytes());
    record.extend(directory.entries.to_le_bytes());
    record.extend(size.to_le_bytes());
    record.extend(raw_len.to_le_bytes());
    record.extend(b"PK\x06\x07");
    record.extend(0u32.to_le_bytes());
    record.extend((raw_len + size).to_le_bytes());
    record.extend(1u32.to_le_bytes());
    record.extend(b"PK\x05\x06");
    record.extend([0; 4]);
    record.extend([255; 12]);
    record.extend((directory.comment.len() as u16).to_le_bytes());
    record.extend(directory.comment);
    tail.write_all(&record)?;
    let len = raw_len
        .checked_add(tail.stream_position()?)
        .ok_or_else(|| invalid("ZIP size overflow"))?;
    Ok(Box::new(Normalized {
        reader,
        tail,
        raw_len,
        len,
        pos: 0,
    }))
}

struct Normalized {
    reader: Reader,
    tail: File,
    raw_len: u64,
    len: u64,
    pos: u64,
}
impl Read for Normalized {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.len || bytes.is_empty() {
            return Ok(0);
        }
        let n = if self.pos < self.raw_len {
            self.reader.seek(SeekFrom::Start(self.pos))?;
            let limit = bytes
                .len()
                .min(usize::try_from(self.raw_len - self.pos).unwrap_or(usize::MAX));
            self.reader.read(&mut bytes[..limit])?
        } else {
            self.tail.seek(SeekFrom::Start(self.pos - self.raw_len))?;
            self.tail.read(bytes)?
        };
        self.pos += n as u64;
        Ok(n)
    }
}
impl Seek for Normalized {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.pos = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(by) => self.len.checked_add_signed(by),
            SeekFrom::Current(by) => self.pos.checked_add_signed(by),
        }
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek before ZIP start"))?;
        Ok(self.pos)
    }
}
impl ReadSeek for Normalized {}

#[cfg(test)]
#[path = "zip_volumes_tests.rs"]
mod tests;
