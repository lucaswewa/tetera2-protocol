//! The index codec's version is a setting of meshopt-pure's for the whole process. This test
//! changes it, so it runs alone, in a test binary of its own.

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use tetera2_protocol::codec::{self, CodecError};

#[test]
fn the_index_codec_s_version_0_is_neither_written_nor_read() {
    let triangle = [0, 1, 2];
    meshoptimizer::encode_index_version(0).expect("meshopt-pure writes version 0 too");
    let refused = codec::encode_indices(&triangle, 3);
    let bound = meshoptimizer::encode_index_buffer_bound(3, 3).unwrap();
    let mut old = vec![0; bound];
    let length = meshoptimizer::encode_index_buffer(&mut old, bound, &triangle, 3);
    meshoptimizer::encode_index_version(codec::VERSION).expect("and version 1");

    assert!(matches!(refused, Err(CodecError::Argument(_))));
    old.truncate(length.unwrap());
    assert_eq!(codec::decode_indices(&old, 3), Err(CodecError::Invalid));
    assert!(codec::encode_indices(&triangle, 3).is_ok());
}
