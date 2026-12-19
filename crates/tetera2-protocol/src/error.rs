use std::fmt;

/// Why bytes were refused.
///
/// Each variant has a [code](DecodeError::code), the same as the TypeScript package's error for
/// it, and the one a fixture names when its bytes must be refused (`fixtures/README.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeError {
    /// The bytes end before the message does.
    Truncated {
        /// How many bytes the message needs, at least.
        needed: usize,
        /// How many there are.
        available: usize,
    },
    /// Bytes are left over after the message.
    TrailingBytes {
        /// How many.
        extra: usize,
    },
    /// The bytes don't start with a frame's magic (`docs/protocol.md`, Frames).
    BadMagic,
    /// A frame's kind is 0, or one the reader doesn't know.
    UnknownKind {
        /// The kind.
        kind: u16,
    },
    /// A frame's major is 0, or one of its kind that the reader doesn't know.
    UnknownVersion {
        /// The frame's kind.
        kind: u16,
        /// The major.
        major: u8,
    },
    /// A frame's meta isn't a multiple of 8 bytes long.
    Misaligned {
        /// The meta's length.
        meta_length: u64,
    },
    /// A number is past what its field holds: an id or a version past 2^53 − 1, or a frame's
    /// length past a `u32`.
    OutOfRange {
        /// The number.
        value: u64,
    },
    /// A field's value is outside what it may be, other than as a number past its field: a mesh's
    /// level 0 error that isn't 0, another level's that isn't finite and greater than the error
    /// before it, or a box with a bound that isn't finite, or a min past its max.
    OutOfBounds {
        /// The field.
        field: &'static str,
    },
    /// A handle's text isn't 64 lowercase hex digits.
    InvalidHandle,
    /// A field holds a value the reader doesn't know, such as a response's status, or padding
    /// that isn't zero.
    UnknownValue {
        /// The field.
        field: &'static str,
        /// Its value.
        value: u64,
    },
}

impl DecodeError {
    /// The error's code, shared with the TypeScript package and the fixtures.
    pub fn code(&self) -> &'static str {
        match self {
            DecodeError::Truncated { .. } => "truncated",
            DecodeError::TrailingBytes { .. } => "trailing-bytes",
            DecodeError::BadMagic => "bad-magic",
            DecodeError::UnknownKind { .. } => "unknown-kind",
            DecodeError::UnknownVersion { .. } => "unknown-version",
            DecodeError::Misaligned { .. } => "misaligned",
            DecodeError::OutOfRange { .. } | DecodeError::OutOfBounds { .. } => "out-of-range",
            DecodeError::InvalidHandle => "invalid-handle",
            DecodeError::UnknownValue { .. } => "unknown-value",
        }
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Truncated { needed, available } => {
                write!(f, "truncated: {needed} bytes needed, {available} given")
            }
            DecodeError::TrailingBytes { extra } => {
                write!(f, "trailing bytes: {extra} after the message")
            }
            DecodeError::BadMagic => f.write_str("bad magic: not a frame"),
            DecodeError::UnknownKind { kind } => write!(f, "unknown kind: {kind}"),
            DecodeError::UnknownVersion { kind, major } => {
                write!(f, "unknown version: major {major} of kind {kind}")
            }
            DecodeError::Misaligned { meta_length } => {
                write!(
                    f,
                    "misaligned: a meta of {meta_length} bytes, not a multiple of 8"
                )
            }
            DecodeError::OutOfRange { value } => write!(f, "out of range: {value}"),
            DecodeError::OutOfBounds { field } => write!(f, "out of range: the {field}"),
            DecodeError::InvalidHandle => {
                f.write_str("invalid handle: not 64 lowercase hex digits")
            }
            DecodeError::UnknownValue { field, value } => {
                write!(f, "unknown value: {value} in the {field}")
            }
        }
    }
}

impl std::error::Error for DecodeError {}
