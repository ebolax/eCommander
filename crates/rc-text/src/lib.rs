//! Text decoding for files read from disk or the clipboard: the byte-order marks, UTF-8, UTF-16
//! and Windows-1252.
//!
//! An editor's file says what it is with its first bytes; Notepad writes UTF-8 with a BOM and
//! UTF-16 with one, and an ANSI file on Windows is Windows-1252. [`detect`] reads the mark and
//! falls back to UTF-8 when the bytes are valid UTF-8, to the caller's `fallback` otherwise.
//! [`Decoder`] then turns bytes into text in chunks, so a reader that copies a large file through
//! a buffer never has to hold it whole; a split surrogate or a split two-byte sequence carries
//! over to the next chunk.

/// The encoding a text is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
    Windows1252,
}

/// The byte-order marks, longest first so a UTF-32 LE file is not read as two UTF-16 units.
const MARKS: &[(&[u8], Encoding, usize)] = &[
    (&[0xEF, 0xBB, 0xBF], Encoding::Utf8, 3),
    (&[0xFF, 0xFE], Encoding::Utf16Le, 2),
    (&[0xFE, 0xFF], Encoding::Utf16Be, 2),
];

/// `bytes`' encoding and how many leading bytes the mark holds: the mark when there is one, else
/// UTF-8 when the bytes are valid UTF-8, else `fallback` with nothing to skip.
///
/// Only the head decides, since a whole file is rarely held here: the first 4 KiB are tried as
/// UTF-8, which is what a mixed file fails on anyway.
#[must_use]
pub fn detect(bytes: &[u8], fallback: Encoding) -> (Encoding, usize) {
    for (mark, encoding, length) in MARKS {
        if bytes.starts_with(mark) {
            return (*encoding, *length);
        }
    }
    let head = &bytes[..bytes.len().min(4096)];
    (
        std::str::from_utf8(head).map_or(fallback, |_| Encoding::Utf8),
        0,
    )
}

/// A decoder of one [`Encoding`], fed in chunks.
#[derive(Debug)]
pub struct Decoder {
    encoding: Encoding,
    /// The UTF-16 high surrogate held until its low half arrives.
    pending: Option<u16>,
    /// The first byte of a UTF-16 unit whose half is in the next chunk.
    half: Option<u8>,
}

impl Decoder {
    /// A decoder of `encoding`.
    #[must_use]
    pub fn new(encoding: Encoding) -> Self {
        Self {
            encoding,
            pending: None,
            half: None,
        }
    }

    /// Appends the text of `bytes` to `out`.
    pub fn push(&mut self, bytes: &[u8], out: &mut String) {
        match self.encoding {
            Encoding::Utf8 => out.push_str(&String::from_utf8_lossy(bytes)),
            Encoding::Windows1252 => out.extend(bytes.iter().map(|&byte| char_of_1252(byte))),
            Encoding::Utf16Le | Encoding::Utf16Be => self.push_utf16(bytes, out),
        }
    }

    /// Appends what a chunk boundary held back: a lone surrogate, a final odd byte.
    pub fn finish(&mut self, out: &mut String) {
        if let Some(high) = self.pending.take() {
            out.push(char::REPLACEMENT_CHARACTER);
            out.push(utf16_char(high, None));
        }
        if self.half.take().is_some() {
            out.push(char::REPLACEMENT_CHARACTER);
        }
    }

    fn push_utf16(&mut self, bytes: &[u8], out: &mut String) {
        let mut units: Vec<u16> = Vec::with_capacity(bytes.len() / 2 + 1);
        if let Some(first) = self.half.take() {
            let Some((&second, rest)) = bytes.split_first_chunk::<1>() else {
                // Still one byte short: it waits for the next chunk.
                self.half = Some(first);
                return;
            };
            units.push(join(first, second[0], self.encoding == Encoding::Utf16Le));
            return self.consume(rest, units, out);
        }
        let whole = bytes.len() - bytes.len() % 2;
        units.extend(
            bytes[..whole]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| join(pair[0], pair[1], self.encoding == Encoding::Utf16Le)),
        );
        self.consume(&bytes[whole..], units, out);
    }

    fn consume(&mut self, tail: &[u8], units: Vec<u16>, out: &mut String) {
        // The odd byte of a chunk that ends mid-unit waits for the next one.
        if let Some(&extra) = tail.first() {
            self.half = Some(extra);
        }
        for unit in units {
            match self.pending.take() {
                None => match unit {
                    0xD800..=0xDBFF => self.pending = Some(unit),
                    _ => out.push(utf16_char(unit, None)),
                },
                Some(high) => {
                    if (0xDC00..=0xDFFF).contains(&unit) {
                        out.push(utf16_char(high, Some(unit)));
                    } else {
                        // A high half with no low half after it: one replacement, then this unit.
                        out.push(char::REPLACEMENT_CHARACTER);
                        self.pending = None;
                        match unit {
                            0xD800..=0xDBFF => self.pending = Some(unit),
                            _ => out.push(utf16_char(unit, None)),
                        }
                    }
                }
            }
        }
    }
}

/// The two bytes of a UTF-16 unit in the byte order `little` says.
fn join(first: u8, second: u8, little: bool) -> u16 {
    if little {
        u16::from_le_bytes([first, second])
    } else {
        u16::from_be_bytes([first, second])
    }
}

/// A UTF-16 unit, with its low half when it is a surrogate pair; U+FFFD when it stands alone.
fn utf16_char(unit: u16, low: Option<u16>) -> char {
    match (unit, low) {
        (high, Some(low))
            if (0xD800..=0xDBFF).contains(&high) && (0xDC00..=0xDFFF).contains(&low) =>
        {
            let combined =
                0x1_0000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(low) - 0xDC00);
            char::from_u32(combined).unwrap_or(char::REPLACEMENT_CHARACTER)
        }
        (_, None) if !(0xD800..=0xDFFF).contains(&unit) => {
            char::from_u32(u32::from(unit)).unwrap_or(char::REPLACEMENT_CHARACTER)
        }
        _ => char::REPLACEMENT_CHARACTER,
    }
}

/// A Windows-1252 byte as a character: the C1 range it repurposes, Latin-1 elsewhere.
fn char_of_1252(byte: u8) -> char {
    match byte {
        0x80 => '\u{20AC}',
        0x82 => '\u{201A}',
        0x83 => '\u{0192}',
        0x84 => '\u{201E}',
        0x85 => '\u{2026}',
        0x86 => '\u{2020}',
        0x87 => '\u{2021}',
        0x88 => '\u{02C6}',
        0x89 => '\u{2030}',
        0x8A => '\u{0160}',
        0x8B => '\u{2039}',
        0x8C => '\u{0152}',
        0x8E => '\u{017D}',
        0x91 => '\u{2018}',
        0x92 => '\u{2019}',
        0x93 => '\u{201C}',
        0x94 => '\u{201D}',
        0x95 => '\u{2022}',
        0x96 => '\u{2013}',
        0x97 => '\u{2014}',
        0x98 => '\u{02DC}',
        0x99 => '\u{2122}',
        0x9A => '\u{0161}',
        0x9B => '\u{203A}',
        0x9C => '\u{0153}',
        0x9E => '\u{017E}',
        0x9F => '\u{0178}',
        // The rest of the C1 range, and every other byte, is Latin-1's own.
        0x81 | 0x8D | 0x8F | 0x90 | 0x9D => char::REPLACEMENT_CHARACTER,
        _ => char::from(byte),
    }
}
