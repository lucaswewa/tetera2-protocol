//! `hello`, the fixtures' first message: a number and a text.
//!
//! It isn't part of the data plane. It proves that the crate and the TypeScript package read the
//! same bytes the same way, until the first real messages arrive in P2.1.
//!
//! Its layout, little-endian:
//!
//! | Offset | Size | Field |
//! |---:|---:|---|
//! | 0 | 4 | `number`, a `u32` |
//! | 4 | 2 | the text's length in bytes, `n`, a `u16` |
//! | 6 | `n` | `text`, in UTF-8 |
//!
//! Nothing follows the text.

use serde::Serialize;

use crate::DecodeError;
use crate::read::Reader;

/// A decoded `hello`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hello {
    /// Any number.
    pub number: u32,
    /// Any text.
    pub text: String,
}

/// Reads a `hello` from all of `bytes`.
pub fn decode(bytes: &[u8]) -> Result<Hello, DecodeError> {
    let mut reader = Reader::new(bytes);
    let number = reader.u32()?;
    let length = reader.u16()?;
    let text = reader.utf8(length.into())?.to_owned();
    reader.finish()?;
    Ok(Hello { number, text })
}
