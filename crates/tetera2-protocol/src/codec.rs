//! Meshes' codecs: meshoptimizer's vertex codec and index codec, version 1 of each, written and
//! read by meshopt-pure (`docs/adr/0001-the-mesh-codec.md`). Mesh chunks hold their bytes.
//!
//! - **A vertex buffer** is vertices of `vertex_size` bytes each, as the GPU reads them: a
//!   multiple of 4, from 4 to 256.
//! - **A triangle list** is `u32` indices, three a triangle. Decoding may rotate a triangle's
//!   vertices, keeping its winding.
//! - **The codecs detect no damage:** changed bytes may decode to other vertices or indices,
//!   without an error. A chunk is content, named by the hash of its bytes.
//! - **The caller bounds the counts** it decodes: the decoders allocate as many vertices and
//!   indices as asked for.

use std::fmt;

/// The codecs' version: the one the crate writes, and the only one it reads.
pub const VERSION: i32 = 1;

/// The vertex codec's level: meshoptimizer's default, so that its C++ writes the same bytes.
const LEVEL: i32 = 2;

/// Why the codecs refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecError {
    /// What was asked for can't be encoded or decoded, and why: a vertex size that isn't a
    /// multiple of 4 from 4 to 256, part of a vertex or of a triangle, an index past the
    /// vertices, more vertices than memory holds, or meshopt-pure set to write another version.
    Argument(&'static str),
    /// The bytes aren't an encoding, in version 1, of as many vertices of that size, or as many
    /// indices, as asked for.
    Invalid,
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodecError::Argument(why) => write!(f, "can't be encoded or decoded: {why}"),
            CodecError::Invalid => f.write_str("not an encoding of that, in version 1"),
        }
    }
}

impl std::error::Error for CodecError {}

/// Refuses a vertex size that isn't a multiple of 4 from 4 to 256, as meshopt-pure does.
fn check_vertex_size(vertex_size: usize) -> Result<(), CodecError> {
    match (4..=256).contains(&vertex_size) && vertex_size.is_multiple_of(4) {
        true => Ok(()),
        false => Err(CodecError::Argument(
            "a vertex size that isn't a multiple of 4 from 4 to 256",
        )),
    }
}

/// Refuses part of a triangle, as meshopt-pure does.
fn check_triangles(index_count: usize) -> Result<(), CodecError> {
    match index_count.is_multiple_of(3) {
        true => Ok(()),
        false => Err(CodecError::Argument("part of a triangle")),
    }
}

/// `encoded`, cut to the `length` an encoder wrote: 0 only if the encoding didn't fit, and the
/// bound it was given makes it fit.
fn written(mut encoded: Vec<u8>, length: usize) -> Vec<u8> {
    assert!(length > 0, "an encoding fits its bound");
    encoded.truncate(length);
    encoded
}

/// Encodes `vertices`, a whole number of vertices of `vertex_size` bytes each.
pub fn encode_vertices(vertices: &[u8], vertex_size: usize) -> Result<Vec<u8>, CodecError> {
    check_vertex_size(vertex_size)?;
    if !vertices.len().is_multiple_of(vertex_size) {
        return Err(CodecError::Argument("part of a vertex"));
    }
    let count = vertices.len() / vertex_size;
    let bound = meshoptimizer::encode_vertex_buffer_bound(count, vertex_size)
        .expect("the vertex size is checked");
    let mut encoded = vec![0; bound];
    let length = meshoptimizer::encode_vertex_buffer_level(
        &mut encoded,
        bound,
        vertices,
        count,
        vertex_size,
        LEVEL,
        VERSION,
    )
    .expect("the vertex size is checked, and meshopt-pure has the level and the version");
    Ok(written(encoded, length))
}

/// Decodes `vertex_count` vertices of `vertex_size` bytes each from all of `encoded`.
pub fn decode_vertices(
    encoded: &[u8],
    vertex_count: usize,
    vertex_size: usize,
) -> Result<Vec<u8>, CodecError> {
    check_vertex_size(vertex_size)?;
    let length = vertex_count
        .checked_mul(vertex_size)
        .ok_or(CodecError::Argument("more vertices than memory holds"))?;
    if meshoptimizer::decode_vertex_version(encoded, encoded.len()) != Ok(VERSION) {
        return Err(CodecError::Invalid);
    }
    let mut vertices = vec![0; length];
    meshoptimizer::decode_vertex_buffer(
        &mut vertices,
        vertex_count,
        vertex_size,
        encoded,
        encoded.len(),
    )
    .map_err(|_| CodecError::Invalid)?;
    Ok(vertices)
}

/// Encodes `indices`, a triangle list of `vertex_count` vertices.
///
/// meshopt-pure takes the index codec's version from a setting of the process's, not from an
/// argument: if other code has set another, this refuses rather than write it.
pub fn encode_indices(indices: &[u32], vertex_count: usize) -> Result<Vec<u8>, CodecError> {
    check_triangles(indices.len())?;
    // The bound counts on it.
    if indices.iter().any(|&index| index as usize >= vertex_count) {
        return Err(CodecError::Argument("an index past the vertices"));
    }
    let bound = meshoptimizer::encode_index_buffer_bound(indices.len(), vertex_count)
        .expect("the triangles are whole");
    let mut encoded = vec![0; bound];
    let length = meshoptimizer::encode_index_buffer(&mut encoded, bound, indices, indices.len())
        .expect("the triangles are whole");
    let encoded = written(encoded, length);
    match meshoptimizer::decode_index_version(&encoded, encoded.len()) {
        Ok(VERSION) => Ok(encoded),
        _ => Err(CodecError::Argument(
            "meshopt-pure is set to write another version",
        )),
    }
}

/// Decodes a triangle list of `index_count` indices from all of `encoded`. It doesn't know the
/// vertices, so an index may point past them: the caller checks.
pub fn decode_indices(encoded: &[u8], index_count: usize) -> Result<Vec<u32>, CodecError> {
    check_triangles(index_count)?;
    if meshoptimizer::decode_index_version(encoded, encoded.len()) != Ok(VERSION) {
        return Err(CodecError::Invalid);
    }
    let mut indices = vec![0; index_count];
    meshoptimizer::decode_index_buffer(&mut indices, index_count, encoded, encoded.len())
        .map_err(|_| CodecError::Invalid)?;
    Ok(indices)
}
