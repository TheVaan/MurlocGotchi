//! File formats of the game assets and their decoders. `no_std`, the decoders never allocate:
//! they borrow the bytes (read from the SD card or built into the firmware) and write into
//! buffers of the caller. The encoders (feature `encode`) are for the asset generator and the
//! importer.
//!
//! - [`image`]: pictures and animations (RGB565, with or without alpha, raw or run-length coded)
//! - [`sound`]: short sounds (16 kHz, mono, 16 bit)
//! - [`font`]: bitmap fonts (version 1: monochrome, one size for all glyphs)
//! - [`font2`]: fonts rendered from a TrueType file (version 2: anti-aliased, proportional)
//! - [`fontdraw`]: drawing the glyphs of such a font into an RGB565 buffer
//! - [`builtin_font`]: the font built into the program, for text without any file
//!
//! All formats start with a four-letter magic and a version byte, and every decoder checks sizes
//! and offsets before it reads, so damaged or hostile files give an error and never a panic.
#![cfg_attr(not(test), no_std)]
// Newer std helpers (`is_multiple_of`, `as_chunks`) may be missing from the ESP toolchain.
#![allow(unknown_lints, clippy::manual_is_multiple_of, clippy::chunks_exact_with_const_size, clippy::chunks_exact_to_as_chunks)]

#[cfg(feature = "encode")]
extern crate alloc;

pub mod builtin_font;
pub mod font;
pub mod font2;
pub mod fontdraw;
pub mod image;
pub mod sound;

/// Why a file could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatError {
    /// Too short to hold the header or the data it announces.
    TooShort,
    BadMagic,
    UnsupportedVersion(u8),
    /// A header field holds a value that is not allowed (size 0, unknown encoding, ...).
    BadHeader,
    /// An offset points outside the file or backwards.
    BadOffset,
    /// The pixel data does not match the size in the header.
    BadData,
    /// The frame index is out of range.
    NoSuchFrame,
    /// The buffer given to a decoder is too small.
    BufferTooSmall,
}
