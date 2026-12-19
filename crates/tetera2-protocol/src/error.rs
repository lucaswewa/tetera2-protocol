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
    /// A text isn't UTF-8.
    InvalidUtf8,
}

impl DecodeError {
    /// The error's code, shared with the TypeScript package and the fixtures.
    pub fn code(&self) -> &'static str {
        match self {
            DecodeError::Truncated { .. } => "truncated",
            DecodeError::TrailingBytes { .. } => "trailing-bytes",
            DecodeError::InvalidUtf8 => "invalid-utf8",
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
            DecodeError::InvalidUtf8 => f.write_str("invalid UTF-8 in a text"),
        }
    }
}

impl std::error::Error for DecodeError {}
