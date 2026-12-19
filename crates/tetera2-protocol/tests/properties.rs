//! Properties of the names and of frames, over many generated values (`docs/protocol.md`).

use proptest::prelude::*;
use tetera2_protocol::{DecodeError, EntityId, Frame, Handle, MAX_SAFE, Version, frame};

/// A frame that `decode` accepts: any kind and major but 0, any minor, a meta of whole 8-byte
/// words, any body.
fn frames() -> impl Strategy<Value = (u16, u8, u8, Vec<u8>, Vec<u8>)> {
    (
        1..=u16::MAX,
        1..=u8::MAX,
        any::<u8>(),
        (0..5usize).prop_flat_map(|words| proptest::collection::vec(any::<u8>(), words * 8)),
        proptest::collection::vec(any::<u8>(), 0..64),
    )
}

/// Bytes that start as a frame does, so that decoding gets past the magic, then go anywhere.
fn frame_like() -> impl Strategy<Value = Vec<u8>> {
    proptest::collection::vec(any::<u8>(), 0..48).prop_map(|rest| {
        let mut bytes = frame::MAGIC.to_vec();
        bytes.extend(rest);
        bytes
    })
}

proptest! {
    #[test]
    fn a_frame_survives_encoding((kind, major, minor, meta, body) in frames()) {
        let frame = Frame { kind, major, minor, meta: &meta, body: &body };
        let bytes = frame.encode().unwrap();
        prop_assert_eq!(bytes.len(), frame::HEADER_LENGTH + meta.len() + body.len());
        prop_assert_eq!((frame::HEADER_LENGTH + meta.len()) % 8, 0);
        prop_assert_eq!(Frame::decode(&bytes), Ok(frame));
    }

    #[test]
    fn a_frame_has_one_encoding(bytes in prop_oneof![frame_like(), proptest::collection::vec(any::<u8>(), 0..48)]) {
        // Any bytes at all: decoding never panics, and what it accepts encodes back to them.
        if let Ok(frame) = Frame::decode(&bytes) {
            prop_assert_eq!(frame.encode().unwrap(), bytes);
        }
    }

    #[test]
    fn a_frame_cut_short_is_truncated((kind, major, minor, meta, body) in frames(), cut in 1..80usize) {
        let bytes = Frame { kind, major, minor, meta: &meta, body: &body }.encode().unwrap();
        let cut = cut.min(bytes.len());
        let refused = Frame::decode(&bytes[..bytes.len() - cut]).unwrap_err();
        prop_assert_eq!(refused.code(), "truncated");
    }

    #[test]
    fn a_frame_with_more_after_it_has_trailing_bytes((kind, major, minor, meta, body) in frames(), more in proptest::collection::vec(any::<u8>(), 1..16)) {
        let mut bytes = Frame { kind, major, minor, meta: &meta, body: &body }.encode().unwrap();
        bytes.extend(&more);
        prop_assert_eq!(Frame::decode(&bytes), Err(DecodeError::TrailingBytes { extra: more.len() }));
    }

    #[test]
    fn a_handle_survives_its_text(bytes in any::<[u8; 32]>()) {
        let handle = Handle::from_bytes(bytes);
        let text = handle.to_string();
        prop_assert_eq!(text.len(), 64);
        prop_assert!(text.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)));
        prop_assert_eq!(text.parse::<Handle>(), Ok(handle));
        prop_assert_eq!(Handle::decode(&bytes), Ok(handle));
    }

    #[test]
    fn a_handle_has_one_text(text in "[0-9a-fA-F]{64}|[ -~]{0,70}") {
        // A text read as a handle is the handle's own: so uppercase, or anything else, isn't.
        if let Ok(handle) = text.parse::<Handle>() {
            prop_assert_eq!(handle.to_string(), text);
        }
    }

    #[test]
    fn ids_and_versions_hold_what_a_javascript_number_does(value in any::<u64>()) {
        let expected = if value <= MAX_SAFE { Ok(value) } else { Err(DecodeError::OutOfRange { value }) };
        prop_assert_eq!(Version::new(value).map(u64::from), expected.clone());
        prop_assert_eq!(EntityId::new(value).map(u64::from), expected.clone());
        prop_assert_eq!(Version::decode(&value.to_le_bytes()).map(u64::from), expected.clone());
        prop_assert_eq!(EntityId::decode(&value.to_le_bytes()).map(u64::from), expected);
    }

    #[test]
    fn ids_and_versions_survive_binary_and_json(value in 0..=MAX_SAFE) {
        let version = Version::new(value).unwrap();
        prop_assert_eq!(Version::decode(&version.encode()), Ok(version));
        let json = serde_json::to_string(&version).unwrap();
        prop_assert_eq!(&json, &value.to_string());
        prop_assert_eq!(serde_json::from_str::<Version>(&json).unwrap(), version);
        let id = EntityId::new(value).unwrap();
        prop_assert_eq!(EntityId::decode(&id.encode()), Ok(id));
        prop_assert_eq!(serde_json::from_str::<EntityId>(&serde_json::to_string(&id).unwrap()).unwrap(), id);
    }
}
