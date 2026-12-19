//! The mesh codec (`docs/adr/0001-the-mesh-codec.md`), natively and in wasm under Node: the
//! fixture, compressed natively, decodes the same in both; meshes survive the round trip; and a
//! reader refuses what isn't an encoding of what it asked for. Natively, meshopt-pure is also held
//! to meshoptimizer's C++.

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use tetera2_protocol::codec::{self, CodecError};

/// The fixture: [`grid`]`(16, 16)`'s vertices and indices, compressed natively. Both encoders
/// write exactly these bytes, so anyone can make them again.
const VERTICES: &[u8] = include_bytes!("data/grid-vertices.bin");
const INDICES: &[u8] = include_bytes!("data/grid-indices.bin");

/// The size of [`grid`]'s vertices: x, y and z as `u16`, a `u16` of zeros, a normal's slopes as
/// two `i16`, and texture coordinates as two `u16`.
const VERTEX_SIZE: usize = 16;

/// A height field of `columns` by `rows` quads, two triangles each. Integers only, so that it is
/// the same mesh natively and in wasm.
fn grid(columns: u16, rows: u16) -> (Vec<u8>, Vec<u32>) {
    let height = |x: i32, y: i32| (3 * x * x + 5 * y * y + 7 * x * y).rem_euclid(1024);
    let slope = |a: i32, b: i32| ((a - b) as i16).cast_unsigned();
    let mut vertices = Vec::new();
    for y in 0..=rows {
        for x in 0..=columns {
            let (i, j) = (i32::from(x), i32::from(y));
            let fields = [
                x * 64,
                y * 64,
                height(i, j) as u16,
                0,
                slope(height(i + 1, j), height(i - 1, j)),
                slope(height(i, j + 1), height(i, j - 1)),
                x * (u16::MAX / columns),
                y * (u16::MAX / rows),
            ];
            for field in fields {
                vertices.extend_from_slice(&field.to_le_bytes());
            }
        }
    }
    let width = u32::from(columns) + 1;
    let mut indices = Vec::new();
    for y in 0..u32::from(rows) {
        for x in 0..u32::from(columns) {
            let (a, b) = (y * width + x, (y + 1) * width + x);
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    (vertices, indices)
}

/// `indices`' triangles in order, each rotated to start at its least index: what the index codec
/// keeps of a triangle list.
fn triangles(indices: &[u32]) -> Vec<[u32; 3]> {
    indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let first = (0..3).min_by_key(|&k| t[k]).expect("a triangle has three");
            [t[first], t[(first + 1) % 3], t[(first + 2) % 3]]
        })
        .collect()
}

#[test]
fn the_fixture_decodes_to_the_grid() {
    let (vertices, indices) = grid(16, 16);
    let count = vertices.len() / VERTEX_SIZE;
    assert_eq!(
        codec::decode_vertices(VERTICES, count, VERTEX_SIZE),
        Ok(vertices)
    );
    let decoded = codec::decode_indices(INDICES, indices.len()).expect("the fixture decodes");
    assert_eq!(triangles(&decoded), triangles(&indices));
}

#[test]
fn the_encoders_write_the_fixture() {
    let (vertices, indices) = grid(16, 16);
    let count = vertices.len() / VERTEX_SIZE;
    assert_eq!(
        codec::encode_vertices(&vertices, VERTEX_SIZE).unwrap(),
        VERTICES
    );
    assert_eq!(codec::encode_indices(&indices, count).unwrap(), INDICES);
}

#[test]
fn meshes_survive_the_round_trip() {
    for (columns, rows) in [(1, 1), (3, 7), (40, 30)] {
        let (vertices, indices) = grid(columns, rows);
        let count = vertices.len() / VERTEX_SIZE;
        // The same bytes as vertices of every kind of size, cut to whole vertices.
        for size in [4, 8, 12, VERTEX_SIZE, 32, 256] {
            let whole = &vertices[..vertices.len() / size * size];
            let encoded = codec::encode_vertices(whole, size).unwrap();
            assert_eq!(
                codec::decode_vertices(&encoded, whole.len() / size, size).as_deref(),
                Ok(whole)
            );
        }
        let encoded = codec::encode_indices(&indices, count).unwrap();
        let decoded = codec::decode_indices(&encoded, indices.len()).unwrap();
        assert_eq!(triangles(&decoded), triangles(&indices));
    }
    let nothing = codec::encode_vertices(&[], VERTEX_SIZE).unwrap();
    assert_eq!(
        codec::decode_vertices(&nothing, 0, VERTEX_SIZE),
        Ok(Vec::new())
    );
    let nothing = codec::encode_indices(&[], 0).unwrap();
    assert_eq!(codec::decode_indices(&nothing, 0), Ok(Vec::new()));
}

#[test]
fn a_reader_refuses_another_version_and_other_bytes() {
    let (vertices, indices) = grid(16, 16);
    let count = vertices.len() / VERTEX_SIZE;
    // Version 0 of the vertex codec, which meshoptimizer still reads, isn't the format.
    let bound = meshoptimizer::encode_vertex_buffer_bound(count, VERTEX_SIZE).unwrap();
    let mut old = vec![0; bound];
    let length = meshoptimizer::encode_vertex_buffer_level(
        &mut old,
        bound,
        &vertices,
        count,
        VERTEX_SIZE,
        2,
        0,
    )
    .unwrap();
    old.truncate(length);
    assert_eq!(
        codec::decode_vertices(&old, count, VERTEX_SIZE),
        Err(CodecError::Invalid)
    );
    // Nor is an index sequence, the index codec's other kind: it isn't a triangle list.
    let bound = meshoptimizer::encode_index_sequence_bound(indices.len(), count);
    let mut sequence = vec![0; bound];
    let length =
        meshoptimizer::encode_index_sequence(&mut sequence, bound, &indices, indices.len())
            .unwrap();
    sequence.truncate(length);
    assert_eq!(
        codec::decode_indices(&sequence, indices.len()),
        Err(CodecError::Invalid)
    );
    // Nothing, and the fixture cut short.
    assert_eq!(
        codec::decode_vertices(&[], 0, VERTEX_SIZE),
        Err(CodecError::Invalid)
    );
    assert_eq!(codec::decode_indices(&[], 0), Err(CodecError::Invalid));
    let short = &VERTICES[..VERTICES.len() - 1];
    assert_eq!(
        codec::decode_vertices(short, count, VERTEX_SIZE),
        Err(CodecError::Invalid)
    );
    let short = &INDICES[..INDICES.len() - 1];
    assert_eq!(
        codec::decode_indices(short, indices.len()),
        Err(CodecError::Invalid)
    );
}

#[test]
fn what_can_t_be_asked_for_is_refused() {
    let (vertices, indices) = grid(16, 16);
    let count = vertices.len() / VERTEX_SIZE;
    fn argument<T>(result: Result<T, CodecError>) -> bool {
        matches!(result, Err(CodecError::Argument(_)))
    }
    for size in [0, 2, 6, 260] {
        assert!(argument(codec::encode_vertices(&vertices, size)));
        assert!(argument(codec::decode_vertices(VERTICES, count, size)));
    }
    assert!(argument(codec::encode_vertices(
        &vertices[1..],
        VERTEX_SIZE
    )));
    assert!(argument(codec::decode_vertices(
        VERTICES,
        usize::MAX,
        VERTEX_SIZE
    )));
    assert!(argument(codec::encode_indices(&indices[1..], count)));
    assert!(argument(codec::decode_indices(INDICES, indices.len() - 1)));
    // An index past the vertices.
    assert!(argument(codec::encode_indices(&indices, count - 1)));
}

/// meshopt-pure held to meshoptimizer's C++, through `meshopt`, which builds only natively here.
#[cfg(not(target_arch = "wasm32"))]
mod against_the_c_plus_plus {
    use super::*;

    /// The C++'s encoding and decoding of `bytes` as vertices of `N` bytes.
    fn vertices_by_the_c_plus_plus<const N: usize>(bytes: &[u8]) -> (Vec<u8>, Vec<u8>)
    where
        [u8; N]: Default,
    {
        let whole = &bytes[..bytes.len() / N * N];
        let encoded = meshopt::encode_vertex_buffer(whole.as_chunks::<N>().0).unwrap();
        let decoded: Vec<[u8; N]> = meshopt::decode_vertex_buffer(&encoded, whole.len() / N)
            .expect("the C++ decodes its own");
        (encoded, decoded.concat())
    }

    #[test]
    fn the_c_plus_plus_writes_the_fixture() {
        let (vertices, indices) = grid(16, 16);
        let count = vertices.len() / VERTEX_SIZE;
        assert_eq!(vertices_by_the_c_plus_plus::<16>(&vertices).0, VERTICES);
        assert_eq!(
            meshopt::encode_index_buffer(&indices, count).unwrap(),
            INDICES
        );
    }

    #[test]
    fn the_encodings_are_the_c_plus_plus_s_byte_for_byte() {
        for (columns, rows) in [(1, 1), (16, 16), (40, 30)] {
            let (vertices, indices) = grid(columns, rows);
            let count = vertices.len() / VERTEX_SIZE;
            for (size, (encoded, decoded)) in [
                (4, vertices_by_the_c_plus_plus::<4>(&vertices)),
                (8, vertices_by_the_c_plus_plus::<8>(&vertices)),
                (16, vertices_by_the_c_plus_plus::<16>(&vertices)),
                (32, vertices_by_the_c_plus_plus::<32>(&vertices)),
            ] {
                let whole = &vertices[..vertices.len() / size * size];
                assert_eq!(codec::encode_vertices(whole, size).unwrap(), encoded);
                assert_eq!(
                    codec::decode_vertices(&encoded, whole.len() / size, size),
                    Ok(decoded)
                );
            }
            let encoded = meshopt::encode_index_buffer(&indices, count).unwrap();
            assert_eq!(codec::encode_indices(&indices, count).unwrap(), encoded);
            let decoded: Vec<u32> = meshopt::decode_index_buffer(&encoded, indices.len()).unwrap();
            assert_eq!(codec::decode_indices(&encoded, indices.len()), Ok(decoded));
        }
    }

    /// A step of a linear congruential generator: damage that is the same on every run.
    fn next(seed: &mut u64) -> usize {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (*seed >> 33) as usize
    }

    #[test]
    fn damaged_encodings_are_read_as_the_c_plus_plus_reads_them() {
        let (vertices, indices) = grid(16, 16);
        let count = vertices.len() / VERTEX_SIZE;
        let mut seed = 1;
        for round in 0..2000 {
            let original = if round % 2 == 0 { VERTICES } else { INDICES };
            let mut bytes = original.to_vec();
            match next(&mut seed) % 3 {
                0 => bytes.truncate(next(&mut seed) % bytes.len()),
                1 => {
                    for _ in 0..4 {
                        let at = next(&mut seed) % bytes.len();
                        bytes[at] ^= 1 << (next(&mut seed) % 8);
                    }
                }
                _ => {
                    let at = next(&mut seed) % bytes.len();
                    bytes[at] = next(&mut seed) as u8;
                }
            }
            let (ours, theirs) = if round % 2 == 0 {
                (
                    codec::decode_vertices(&bytes, count, VERTEX_SIZE).ok(),
                    meshopt::decode_vertex_buffer::<[u8; 16]>(&bytes, count)
                        .ok()
                        .map(|decoded| decoded.concat()),
                )
            } else {
                let as_bytes = |indices: Vec<u32>| -> Vec<u8> {
                    indices
                        .iter()
                        .flat_map(|index| index.to_le_bytes())
                        .collect()
                };
                (
                    codec::decode_indices(&bytes, indices.len())
                        .ok()
                        .map(as_bytes),
                    meshopt::decode_index_buffer::<u32>(&bytes, indices.len())
                        .ok()
                        .map(as_bytes),
                )
            };
            if bytes.first() == original.first() {
                assert_eq!(ours, theirs, "round {round}");
            } else {
                // Another version, or no header: the C++ may read version 0, but the format is 1.
                assert_eq!(ours, None, "round {round}");
            }
        }
    }
}
