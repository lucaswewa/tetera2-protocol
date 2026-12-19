//! Frames: the header every binary message starts with (`docs/protocol.md`, Frames).
//!
//! | Offset | Size | Field |
//! |---:|---:|---|
//! | 0 | 4 | magic, `89 54 32 50` |
//! | 4 | 2 | kind, a `u16`, never 0 |
//! | 6 | 1 | major, a `u8`, never 0 |
//! | 7 | 1 | minor, a `u8` |
//! | 8 | 4 | meta length *m*, a `u32`, a multiple of 8 |
//! | 12 | 4 | body length *b*, a `u32` |
//! | 16 | *m* | meta, the kind's own header |
//! | 16 + *m* | *b* | body |

use serde::Serialize;

use crate::DecodeError;
use crate::hex;
use crate::read::Reader;

/// The bytes every frame starts with: `0x89`, which no UTF-8 text starts with, then `T2P`.
pub const MAGIC: [u8; 4] = [0x89, b'T', b'2', b'P'];

/// The header's length in bytes, before the meta.
pub const HEADER_LENGTH: usize = 16;

/// A frame, split into its header's fields, its meta and its body, without reading either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Frame<'a> {
    /// What the frame holds.
    pub kind: u16,
    /// The kind's encoding.
    pub major: u8,
    /// Additions to that encoding.
    pub minor: u8,
    /// The kind's own header: its fields, then zeros to a multiple of 8.
    #[serde(serialize_with = "hex::serialize")]
    pub meta: &'a [u8],
    /// The bulk bytes, which start at a multiple of 8 from the frame's start.
    #[serde(serialize_with = "hex::serialize")]
    pub body: &'a [u8],
}

impl<'a> Frame<'a> {
    /// Splits all of `bytes` into a frame, checking its header in the order
    /// `docs/protocol.md` gives, so that both sides refuse a broken frame with one error.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        // 1: the magic, as far as there are bytes.
        let start = &bytes[..bytes.len().min(MAGIC.len())];
        if start != &MAGIC[..start.len()] {
            return Err(DecodeError::BadMagic);
        }
        // 2: the whole header.
        if bytes.len() < HEADER_LENGTH {
            return Err(DecodeError::Truncated {
                needed: HEADER_LENGTH,
                available: bytes.len(),
            });
        }
        let mut header = Reader::new(&bytes[MAGIC.len()..HEADER_LENGTH]);
        let (kind, major, minor) = (header.u16()?, header.u8()?, header.u8()?);
        let (meta_length, body_length) = (header.u32()?, header.u32()?);
        // 3 and 4: 0 is never a kind, nor a major.
        if kind == 0 {
            return Err(DecodeError::UnknownKind { kind });
        }
        if major == 0 {
            return Err(DecodeError::UnknownVersion { kind, major });
        }
        // 5: the body starts at a multiple of 8.
        if meta_length % 8 != 0 {
            return Err(DecodeError::Misaligned {
                meta_length: meta_length.into(),
            });
        }
        // 6 and 7: the lengths are the frame's. In u64, which a wasm32 `usize` isn't.
        let length = HEADER_LENGTH as u64 + u64::from(meta_length) + u64::from(body_length);
        let available = bytes.len() as u64;
        if available < length {
            return Err(DecodeError::Truncated {
                needed: usize::try_from(length).unwrap_or(usize::MAX),
                available: bytes.len(),
            });
        }
        if available > length {
            return Err(DecodeError::TrailingBytes {
                extra: (available - length) as usize,
            });
        }
        let (meta, body) = bytes[HEADER_LENGTH..].split_at(meta_length as usize);
        Ok(Frame {
            kind,
            major,
            minor,
            meta,
            body,
        })
    }

    /// The frame's bytes. Refuses, with the error [`Frame::decode`] would give its bytes, a
    /// frame that would be refused: kind or major 0, a meta that isn't a multiple of 8 bytes, or
    /// a meta or a body past 4 GiB − 1.
    pub fn encode(&self) -> Result<Vec<u8>, DecodeError> {
        if self.kind == 0 {
            return Err(DecodeError::UnknownKind { kind: self.kind });
        }
        if self.major == 0 {
            return Err(DecodeError::UnknownVersion {
                kind: self.kind,
                major: self.major,
            });
        }
        let length = |bytes: &[u8]| {
            u32::try_from(bytes.len()).map_err(|_| DecodeError::OutOfRange {
                value: bytes.len() as u64,
            })
        };
        let (meta_length, body_length) = (length(self.meta)?, length(self.body)?);
        if meta_length % 8 != 0 {
            return Err(DecodeError::Misaligned {
                meta_length: meta_length.into(),
            });
        }
        let mut bytes = Vec::with_capacity(HEADER_LENGTH + self.meta.len() + self.body.len());
        bytes.extend_from_slice(&MAGIC);
        bytes.extend_from_slice(&self.kind.to_le_bytes());
        bytes.extend_from_slice(&[self.major, self.minor]);
        bytes.extend_from_slice(&meta_length.to_le_bytes());
        bytes.extend_from_slice(&body_length.to_le_bytes());
        bytes.extend_from_slice(self.meta);
        bytes.extend_from_slice(self.body);
        Ok(bytes)
    }

    /// The meta's first `length` bytes, the fields of a frame of `kind` and `major` for a reader of
    /// `minor`, checked as `docs/protocol.md` says, in its order: the kind, the major, then the
    /// meta's length and padding.
    pub(crate) fn fields(
        &self,
        kind: u16,
        major: u8,
        minor: u8,
        length: usize,
    ) -> Result<Reader<'a>, DecodeError> {
        if self.kind != kind {
            return Err(DecodeError::UnknownKind { kind: self.kind });
        }
        if self.major != major {
            return Err(DecodeError::UnknownVersion {
                kind,
                major: self.major,
            });
        }
        // A newer minor appends fields after this one's and their padding, so its meta is longer.
        // No older minor exists yet: when one does, its frames are read by its own, shorter layout.
        let padded = length.next_multiple_of(8);
        let least = if self.minor == minor {
            padded
        } else {
            padded + 8
        };
        if self.meta.len() < least {
            return Err(DecodeError::Truncated {
                needed: least,
                available: self.meta.len(),
            });
        }
        // A newer minor's fields are skipped; in this minor, the meta is exactly its fields.
        if self.minor == minor {
            if self.meta.len() > padded {
                return Err(DecodeError::TrailingBytes {
                    extra: self.meta.len() - padded,
                });
            }
            if let Some(&byte) = self.meta[length..].iter().find(|&&byte| byte != 0) {
                return Err(DecodeError::UnknownValue {
                    field: "padding",
                    value: byte.into(),
                });
            }
        }
        Ok(Reader::new(&self.meta[..length]))
    }

    /// The body's first `length` bytes, its fields, for a reader of `minor`: a shorter body is
    /// truncated, and in this minor a longer one has trailing bytes. A newer minor's additions
    /// follow the fields, and are skipped.
    pub(crate) fn body_fields(&self, minor: u8, length: u64) -> Result<&'a [u8], DecodeError> {
        let available = self.body.len();
        let Some(length) = usize::try_from(length).ok().filter(|&n| n <= available) else {
            return Err(DecodeError::Truncated {
                needed: usize::try_from(length).unwrap_or(usize::MAX),
                available,
            });
        };
        if self.minor == minor && available > length {
            return Err(DecodeError::TrailingBytes {
                extra: available - length,
            });
        }
        Ok(&self.body[..length])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Frame<'static> = Frame {
        kind: 0x0102,
        major: 3,
        minor: 4,
        meta: &[1, 2, 3, 4, 5, 6, 7, 8],
        body: &[0xaa, 0xbb, 0xcc],
    };

    #[test]
    fn a_frame_is_its_header_its_meta_then_its_body() {
        let bytes = FRAME.encode().unwrap();
        assert_eq!(
            bytes,
            [
                0x89, b'T', b'2', b'P', 0x02, 0x01, 3, 4, 8, 0, 0, 0, 3, 0, 0, 0, 1, 2, 3, 4, 5, 6,
                7, 8, 0xaa, 0xbb, 0xcc
            ]
        );
        assert_eq!(Frame::decode(&bytes), Ok(FRAME));
    }

    #[test]
    fn what_decode_refuses_encode_won_t_write() {
        let kind_zero = Frame { kind: 0, ..FRAME };
        assert_eq!(
            kind_zero.encode(),
            Err(DecodeError::UnknownKind { kind: 0 })
        );
        let major_zero = Frame { major: 0, ..FRAME };
        assert_eq!(
            major_zero.encode(),
            Err(DecodeError::UnknownVersion {
                kind: 0x0102,
                major: 0
            })
        );
        let misaligned = Frame {
            meta: &[1, 2, 3],
            ..FRAME
        };
        assert_eq!(
            misaligned.encode(),
            Err(DecodeError::Misaligned { meta_length: 3 })
        );
    }

    #[test]
    fn lengths_past_the_bytes_are_truncated_even_past_a_usize() {
        let mut bytes = Frame {
            meta: &[],
            body: &[],
            ..FRAME
        }
        .encode()
        .unwrap();
        bytes[8..16].copy_from_slice(&[0xf8, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]);
        assert_eq!(
            Frame::decode(&bytes).map_err(|e| e.code()),
            Err("truncated")
        );
    }
}
