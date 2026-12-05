//! Shared file inspection for bounded text and hex reads, search, comparisons, imports,
//! file properties and thumbnails.

mod cp437;
pub mod encoding;
pub mod exif;
pub mod hex;
pub mod read;
pub mod secret;
pub mod sniff;
mod source;

#[cfg(test)]
pub(crate) mod exif_fixtures;

pub use cp437::is_dos_file;
pub use encoding::{
    DETECT_BYTES, Decoded, Detected, TextEncoding, decode_text, decode_window, detect, detect_dos,
    detect_whole,
};
pub use hex::{BYTES_PER_ROW, HexRow};
pub use read::{HexWindow, ReadHexRequest, ReadTextRequest, TextWindow};
pub use sniff::ImageFormat;
pub use source::{BLOCK_SIZE, CACHE_BLOCKS, FileWindow};
