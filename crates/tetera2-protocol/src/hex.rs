//! Lowercase hex: a handle's text, and the form of bytes in the fixtures' descriptions.

use serde::Serializer;

const DIGITS: &[u8; 16] = b"0123456789abcdef";

/// `bytes` as lowercase hex, two digits a byte.
pub(crate) fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(DIGITS[usize::from(byte >> 4)].into());
        text.push(DIGITS[usize::from(byte & 0xf)].into());
    }
    text
}

/// The value of a lowercase hex digit; `None` for anything else, an uppercase digit included.
pub(crate) fn digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    }
}

/// Serializes bytes as their lowercase hex, for `#[serde(serialize_with)]`.
pub(crate) fn serialize<S: Serializer>(bytes: &&[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_become_two_lowercase_digits_each() {
        assert_eq!(encode(&[0x00, 0x0f, 0xa0, 0xff]), "000fa0ff");
        assert_eq!(encode(&[]), "");
    }

    #[test]
    fn only_lowercase_digits_have_a_value() {
        assert_eq!(digit(b'0'), Some(0));
        assert_eq!(digit(b'f'), Some(15));
        assert_eq!(digit(b'F'), None);
        assert_eq!(digit(b'g'), None);
    }
}
