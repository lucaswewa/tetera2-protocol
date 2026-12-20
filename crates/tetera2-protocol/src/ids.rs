//! The names every other message uses: [`Handle`], [`EntityId`], [`Version`] and [`JobId`]
//! (`docs/protocol.md`, Names).

use std::fmt;
use std::str::FromStr;

use serde::de::{self, Deserialize, Deserializer};
use serde::{Serialize, Serializer};

use crate::DecodeError;
use crate::hex;
use crate::read::Reader;

/// The largest id or version, 2^53 − 1: the largest integer a JavaScript number holds exactly.
pub const MAX_SAFE: u64 = (1 << 53) - 1;

/// Data's name: the BLAKE3 hash of its bytes.
///
/// Its text, in JSON and in URLs, is 64 lowercase hex digits, and nothing else is read as one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Handle([u8; Handle::LENGTH]);

impl Handle {
    /// A handle's length in bytes.
    pub const LENGTH: usize = 32;

    /// The handle of these 32 bytes: a BLAKE3 hash, which the content store computes.
    pub const fn from_bytes(bytes: [u8; Handle::LENGTH]) -> Self {
        Handle(bytes)
    }

    /// The handle's 32 bytes.
    pub const fn as_bytes(&self) -> &[u8; Handle::LENGTH] {
        &self.0
    }

    /// Reads a handle in binary from all of `bytes`: exactly 32 of them.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut reader = Reader::new(bytes);
        let handle = Handle(reader.array()?);
        reader.finish()?;
        Ok(handle)
    }

    /// Reads a handle's text from its bytes, such as a URL's path before it is decoded: 64
    /// lowercase hex digits, and nothing else.
    pub fn from_hex(digits: &[u8]) -> Result<Self, DecodeError> {
        if digits.len() != Handle::LENGTH * 2 {
            return Err(DecodeError::InvalidHandle);
        }
        let mut bytes = [0; Handle::LENGTH];
        let (pairs, _) = digits.as_chunks::<2>();
        for (byte, &[high, low]) in bytes.iter_mut().zip(pairs) {
            let (Some(high), Some(low)) = (hex::digit(high), hex::digit(low)) else {
                return Err(DecodeError::InvalidHandle);
            };
            *byte = high << 4 | low;
        }
        Ok(Handle(bytes))
    }
}

impl fmt::Display for Handle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&hex::encode(&self.0))
    }
}

impl fmt::Debug for Handle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Handle({self})")
    }
}

impl FromStr for Handle {
    type Err = DecodeError;

    /// Reads a handle's text: 64 lowercase hex digits, and nothing else.
    fn from_str(text: &str) -> Result<Self, DecodeError> {
        Handle::from_hex(text.as_bytes())
    }
}

impl Serialize for Handle {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Handle {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        text.parse().map_err(de::Error::custom)
    }
}

/// Reads a JSON number by its value, as JavaScript does: `42`, `42.0` and `4.2e1` are all 42
/// (`docs/protocol.md`, Names). The range is checked after.
struct SafeInteger;

impl de::Visitor<'_> for SafeInteger {
    type Value = u64;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an integer from 0 to 2^53 − 1")
    }

    fn visit_u64<E: de::Error>(self, value: u64) -> Result<u64, E> {
        Ok(value)
    }

    fn visit_i64<E: de::Error>(self, value: i64) -> Result<u64, E> {
        u64::try_from(value).map_err(|_| E::invalid_value(de::Unexpected::Signed(value), &self))
    }

    fn visit_f64<E: de::Error>(self, value: f64) -> Result<u64, E> {
        // At most 2^53 − 1, so the cast is exact; -0.0 is 0.
        if value.fract() == 0.0 && (0.0..=MAX_SAFE as f64).contains(&value) {
            Ok(value as u64)
        } else {
            Err(E::invalid_value(de::Unexpected::Float(value), &self))
        }
    }
}

/// An integer from 0 to [`MAX_SAFE`], in JSON a number.
macro_rules! safe_integer {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
        #[serde(transparent)]
        pub struct $name(u64);

        impl $name {
            /// The largest, 2^53 − 1.
            pub const MAX: $name = $name(MAX_SAFE);

            /// `value`, if it's at most 2^53 − 1.
            pub const fn new(value: u64) -> Result<Self, DecodeError> {
                if value <= MAX_SAFE {
                    Ok($name(value))
                } else {
                    Err(DecodeError::OutOfRange { value })
                }
            }

            /// Its value.
            pub const fn get(self) -> u64 {
                self.0
            }
        }

        impl TryFrom<u64> for $name {
            type Error = DecodeError;

            fn try_from(value: u64) -> Result<Self, DecodeError> {
                $name::new(value)
            }
        }

        impl From<$name> for u64 {
            fn from(value: $name) -> u64 {
                value.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                // `any`, not `u64`: inside a tagged enum, serde hands a float only to `any`.
                $name::new(deserializer.deserialize_any(SafeInteger)?).map_err(de::Error::custom)
            }
        }
    };
}

/// A [`safe_integer`] in binary too: a little-endian `u64`.
macro_rules! in_binary {
    ($name:ident) => {
        impl $name {
            /// Reads one in binary from all of `bytes`: exactly 8 of them.
            pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
                let mut reader = Reader::new(bytes);
                let value = $name::new(reader.u64()?)?;
                reader.finish()?;
                Ok(value)
            }

            /// Its 8 bytes in binary.
            pub const fn encode(self) -> [u8; 8] {
                self.0.to_le_bytes()
            }
        }
    };
}

safe_integer! {
    /// An entity of the document. The core gives entities their ids.
    EntityId
}

in_binary!(EntityId);

safe_integer! {
    /// The document's version, which only goes up: every change, query result and
    /// acknowledgement carries one.
    Version
}

in_binary!(Version);

safe_integer! {
    /// A job: long work that a command started, such as an import. The core gives jobs their
    /// ids. Only JSON carries one: it has no binary form.
    JobId
}

impl Version {
    /// The version after this one; `None` after the last.
    pub const fn next(self) -> Option<Version> {
        match Version::new(self.0 + 1) {
            Ok(next) => Some(next),
            Err(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

    #[test]
    fn a_handle_s_text_is_its_bytes_in_lowercase_hex() {
        let bytes: [u8; 32] = std::array::from_fn(|i| i as u8);
        let handle = Handle::from_bytes(bytes);
        assert_eq!(handle.to_string(), TEXT);
        assert_eq!(TEXT.parse(), Ok(handle));
        assert_eq!(format!("{handle:?}"), format!("Handle({TEXT})"));
    }

    #[test]
    fn a_handle_s_text_is_refused_unless_it_is_exactly_that() {
        for text in [
            TEXT.to_uppercase(),
            TEXT[..63].to_owned(),
            format!("{TEXT}0"),
            format!("{TEXT}\n"),
            TEXT.replace('f', "g"),
            String::new(),
        ] {
            assert_eq!(
                text.parse::<Handle>(),
                Err(DecodeError::InvalidHandle),
                "{text}"
            );
        }
    }

    #[test]
    fn a_handle_is_a_string_in_json() {
        let handle: Handle = TEXT.parse().unwrap();
        let json = serde_json::to_string(&handle).unwrap();
        assert_eq!(json, format!("\"{TEXT}\""));
        assert_eq!(serde_json::from_str::<Handle>(&json).unwrap(), handle);
        let upper = format!("\"{}\"", TEXT.to_uppercase());
        assert!(serde_json::from_str::<Handle>(&upper).is_err());
    }

    #[test]
    fn ids_and_versions_stop_at_2_to_the_53_minus_1() {
        assert_eq!(
            Version::new(MAX_SAFE).map(u64::from),
            Ok(9_007_199_254_740_991)
        );
        assert_eq!(
            Version::new(MAX_SAFE + 1),
            Err(DecodeError::OutOfRange {
                value: 9_007_199_254_740_992
            })
        );
        assert_eq!(
            EntityId::try_from(u64::MAX).map(u64::from),
            Err(DecodeError::OutOfRange { value: u64::MAX })
        );
        assert_eq!(
            Version::new(41).unwrap().next(),
            Some(Version::new(42).unwrap())
        );
        assert_eq!(Version::MAX.next(), None);
    }

    #[test]
    fn ids_and_versions_are_numbers_in_json() {
        let id = EntityId::new(42).unwrap();
        assert_eq!(serde_json::to_string(&id).unwrap(), "42");
        assert_eq!(serde_json::from_str::<EntityId>("42").unwrap(), id);
        let job = JobId::new(3).unwrap();
        assert_eq!(serde_json::to_string(&job).unwrap(), "3");
        assert_eq!(serde_json::from_str::<JobId>("3.0").unwrap(), job);
        assert!(serde_json::from_str::<JobId>("9007199254740992").is_err());
        assert_eq!(
            serde_json::from_str::<Version>("9007199254740991").unwrap(),
            Version::MAX
        );
        for (by_value, value) in [("42.0", 42), ("4.2e1", 42), ("-0.0", 0), ("0", 0)] {
            assert_eq!(
                serde_json::from_str::<EntityId>(by_value)
                    .map(u64::from)
                    .unwrap(),
                value
            );
        }
        for refused in [
            "9007199254740992",
            "9007199254740992.0",
            "1e300",
            "-1",
            "1.5",
            "\"42\"",
            "null",
        ] {
            assert!(
                serde_json::from_str::<Version>(refused).is_err(),
                "{refused}"
            );
        }
    }
}
