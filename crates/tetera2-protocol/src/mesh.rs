//! Meshes: a mesh's levels of detail and their clusters, and each cluster's vertices and
//! triangles, compressed with [`codec`] (`docs/protocol.md`, Meshes).
//!
//! - **A [`Mesh`]** lists its levels, finest first, and each level's clusters, each by its handle
//!   and its box: the renderer chooses the clusters it draws, then fetches them.
//! - **A [`Cluster`]** is drawn by itself. Its decoders split its frame into its two encodings
//!   without decoding them; [`Cluster::contents`] decodes them, for the renderer, and
//!   [`Contents::encode`] writes them, for the core.
//! - **A [`Vertex`]** is 16 bytes, as the GPU reads them: a position, and a normal in its
//!   octahedral encoding.

use std::fmt;

use serde::Serialize;

use crate::codec;
use crate::frame::Frame;
use crate::hex;
use crate::read::Reader;
use crate::{DecodeError, Handle};

/// Meshes' kinds of frame.
pub mod kind {
    /// A mesh: its levels of detail, and their clusters.
    pub const MESH: u16 = 4;
    /// A cluster: its vertices and its triangles.
    pub const CLUSTER: u16 = 5;
}

/// The major of each of meshes' kinds.
const MAJOR: u8 = 1;
/// The minor this crate writes, and reads in full.
const MINOR: u8 = 0;

/// The most vertices a cluster has: so that its indices fit a `u16`.
pub const MAX_VERTICES: u32 = 65_536;
/// The most triangles a cluster has.
pub const MAX_TRIANGLES: u32 = 65_536;

/// A level's bytes in a mesh's body: its error and its count of clusters.
const LEVEL_LENGTH: u64 = 8;
/// A cluster's bytes in a mesh's body: its handle and its box.
const CLUSTER_LENGTH: u64 = 56;

/// A mesh: its levels of detail, finest first.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mesh {
    /// At least one. Level 0 is the mesh as the core has it, and each after it the whole mesh
    /// again, coarser.
    pub levels: Vec<Level>,
}

/// A level of detail of a mesh: the whole mesh, in clusters.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Level {
    /// How far its surface may be from level 0's, at most, in the mesh's units: 0 for level 0, and
    /// for the others finite and greater than the error of the level before.
    pub error: f32,
    /// At least one.
    pub clusters: Vec<ClusterBox>,
}

/// A cluster as its mesh lists it, so that the renderer culls it before it fetches it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ClusterBox {
    /// Its cluster frame's handle.
    pub handle: Handle,
    /// The least x, y and z of its vertices.
    pub min: [f32; 3],
    /// The greatest: finite, and none less than `min`'s.
    pub max: [f32; 3],
}

/// A cluster: its vertices and its triangles, each encoded with [`codec`], split from its frame
/// but not decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Cluster<'a> {
    /// Its vertices: from 1 to [`MAX_VERTICES`], of [`Vertex::SIZE`] bytes each.
    pub vertices: Encoded<'a>,
    /// Its triangles: from 1 to [`MAX_TRIANGLES`], three indices each.
    pub triangles: Encoded<'a>,
}

/// How many of something a cluster has, and their encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Encoded<'a> {
    /// How many.
    pub count: u32,
    /// Their encoding, a view of the frame's bytes.
    #[serde(serialize_with = "hex::serialize")]
    pub encoding: &'a [u8],
}

/// A cluster's vertices and triangles, decoded: as the GPU reads them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    /// The vertices, [`Vertex::SIZE`] bytes each.
    pub vertices: Vec<u8>,
    /// The triangles, three indices each, each below the vertices' count. Decoding may rotate a
    /// triangle's indices, which keeps its front.
    pub indices: Vec<u32>,
}

/// Why a cluster's contents were refused, decoded or to encode. Only the crate decodes them, so
/// no fixture names these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentsError {
    /// The vertices aren't from 1 to 65,536 whole vertices, or their encoding isn't one of as
    /// many as the cluster says.
    Vertices,
    /// The triangles aren't from 1 to 65,536 whole triangles, or their encoding isn't one of as
    /// many as the cluster says.
    Triangles,
    /// An index is past the vertices.
    Index {
        /// The index.
        index: u32,
        /// How many vertices there are.
        vertices: u32,
    },
    /// meshopt-pure is set to write another version of the index codec, which
    /// [`codec::encode_indices`] refuses to write.
    Version,
}

impl fmt::Display for ContentsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ContentsError::Vertices => {
                f.write_str("not a cluster's vertices: from 1 to 65,536, whole, as it says")
            }
            ContentsError::Triangles => {
                f.write_str("not a cluster's triangles: from 1 to 65,536, whole, as it says")
            }
            ContentsError::Index { index, vertices } => {
                write!(f, "index {index} is past the cluster's {vertices} vertices")
            }
            ContentsError::Version => {
                f.write_str("meshopt-pure is set to write another version of the index codec")
            }
        }
    }
}

impl std::error::Error for ContentsError {}

/// A vertex as a cluster holds it, and the GPU reads it as `float32x3` then `snorm16x2`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    /// Where it is, in the mesh's coordinates.
    pub position: [f32; 3],
    /// Its normal, in its octahedral encoding: [`Vertex::new`] writes it, and [`Vertex::normal`]
    /// reads it.
    pub octahedral: [i16; 2],
}

impl Vertex {
    /// A vertex's bytes.
    pub const SIZE: usize = 16;

    /// A vertex at `position` whose normal is `normal`, which needn't be of length 1: each of its
    /// encoding's two numbers is the nearest. A normal of length 0 becomes +z.
    pub fn new(position: [f32; 3], normal: [f32; 3]) -> Self {
        let [x, y, z] = normal;
        let length = x.abs() + y.abs() + z.abs();
        let (mut u, mut v) = (x / length, y / length);
        if z < 0.0 {
            (u, v) = ((1.0 - v.abs()) * sign(u), (1.0 - u.abs()) * sign(v));
        }
        // A normal of length 0 gives NaN, which becomes 0.
        let snorm = |value: f32| (value.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        Vertex {
            position,
            octahedral: [snorm(u), snorm(v)],
        }
    }

    /// Its normal, of length 1, as the renderer reads it (`docs/protocol.md`, Cluster).
    pub fn normal(&self) -> [f32; 3] {
        let [u, v] = self
            .octahedral
            .map(|value| (f32::from(value) / 32767.0).max(-1.0));
        let z = 1.0 - u.abs() - v.abs();
        let [x, y] = match z < 0.0 {
            true => [(1.0 - v.abs()) * sign(u), (1.0 - u.abs()) * sign(v)],
            false => [u, v],
        };
        let length = (x * x + y * y + z * z).sqrt();
        [x / length, y / length, z / length]
    }

    /// Its bytes, as a cluster holds them.
    pub fn to_bytes(&self) -> [u8; Vertex::SIZE] {
        let mut bytes = [0; Vertex::SIZE];
        let (words, _) = bytes.as_chunks_mut::<4>();
        words[..3].copy_from_slice(&self.position.map(f32::to_le_bytes));
        let [[a0, a1], [b0, b1]] = self.octahedral.map(i16::to_le_bytes);
        words[3] = [a0, a1, b0, b1];
        bytes
    }

    /// The vertex that `bytes` hold.
    pub fn from_bytes(bytes: &[u8; Vertex::SIZE]) -> Self {
        let (words, _) = bytes.as_chunks::<4>();
        let [a0, a1, b0, b1] = words[3];
        Vertex {
            position: [0, 1, 2].map(|at| f32::from_le_bytes(words[at])),
            octahedral: [[a0, a1], [b0, b1]].map(i16::from_le_bytes),
        }
    }
}

/// −1 for a number below 0, and 1 for the others, 0 and −0 included.
fn sign(value: f32) -> f32 {
    if value < 0.0 { -1.0 } else { 1.0 }
}

/// A frame of `kind` in this crate's major and minor.
fn encode(kind: u16, meta: &[u8], body: &[u8]) -> Result<Vec<u8>, DecodeError> {
    Frame {
        kind,
        major: MAJOR,
        minor: MINOR,
        meta,
        body,
    }
    .encode()
}

/// Refuses a level's error as `docs/protocol.md` says: 0, not −0, for level 0, so that a mesh has
/// one encoding; and for the others finite, and greater than the error `before`.
fn check_error(error: f32, before: Option<f32>) -> Result<(), DecodeError> {
    let allowed = match before {
        None => error.to_bits() == 0,
        Some(before) => error.is_finite() && error > before,
    };
    match allowed {
        true => Ok(()),
        false => Err(DecodeError::OutOfBounds { field: "error" }),
    }
}

/// Refuses a box with a bound that isn't finite, or a min past its max.
fn check_box(min: &[f32; 3], max: &[f32; 3]) -> Result<(), DecodeError> {
    let allowed = min
        .iter()
        .zip(max)
        .all(|(min, max)| min.is_finite() && max.is_finite() && min <= max);
    match allowed {
        true => Ok(()),
        false => Err(DecodeError::OutOfBounds { field: "box" }),
    }
}

/// Refuses a count of a cluster's vertices or triangles that isn't from 1 to `max`.
fn check_count(count: u32, max: u32) -> Result<u32, DecodeError> {
    match (1..=max).contains(&count) {
        true => Ok(count),
        false => Err(DecodeError::OutOfRange {
            value: count.into(),
        }),
    }
}

/// Refuses an index past the `vertices`.
fn check_indices(indices: &[u32], vertices: u32) -> Result<(), ContentsError> {
    match indices.iter().find(|&&index| index >= vertices) {
        Some(&index) => Err(ContentsError::Index { index, vertices }),
        None => Ok(()),
    }
}

/// A count that fits a `u32`, or `out-of-range`.
fn u32_count(count: usize) -> Result<u32, DecodeError> {
    u32::try_from(count).map_err(|_| DecodeError::OutOfRange {
        value: count as u64,
    })
}

impl Mesh {
    const LENGTH: usize = 4;

    /// Reads a mesh from all of `bytes`.
    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        Mesh::from_frame(&Frame::decode(bytes)?)
    }

    /// Reads a mesh from a frame already split, checking it in `docs/protocol.md`'s order: its
    /// lengths, then its levels, then their clusters.
    pub fn from_frame(frame: &Frame<'_>) -> Result<Self, DecodeError> {
        let levels = frame
            .fields(kind::MESH, MAJOR, MINOR, Mesh::LENGTH)?
            .u32()?;
        if levels == 0 {
            return Err(DecodeError::OutOfRange { value: 0 });
        }
        // The levels' bytes, then from their counts, the clusters'.
        let level_bytes = u64::from(levels) * LEVEL_LENGTH;
        let heads =
            Reader::new(frame.body).take(usize::try_from(level_bytes).unwrap_or(usize::MAX))?;
        let clusters: u64 = heads
            .as_chunks::<8>()
            .0
            .iter()
            .map(|&[_, _, _, _, a, b, c, d]| u64::from(u32::from_le_bytes([a, b, c, d])))
            .sum();
        let length = level_bytes.saturating_add(clusters.saturating_mul(CLUSTER_LENGTH));
        let mut body = Reader::new(frame.body_fields(MINOR, length)?);
        let mut counts = Vec::with_capacity(heads.len() / 8);
        let mut before = None;
        for _ in 0..levels {
            let error = body.f32()?;
            check_error(error, before)?;
            before = Some(error);
            match body.u32()? {
                0 => return Err(DecodeError::OutOfRange { value: 0 }),
                count => counts.push((error, count)),
            }
        }
        let levels = counts
            .into_iter()
            .map(|(error, count)| {
                let clusters = (0..count)
                    .map(|_| ClusterBox::read(&mut body))
                    .collect::<Result<_, _>>()?;
                Ok(Level { error, clusters })
            })
            .collect::<Result<_, DecodeError>>()?;
        Ok(Mesh { levels })
    }

    /// The mesh's frame. Refuses, with the error [`Mesh::decode`] would give its bytes, a mesh
    /// that would be refused; and as `out-of-range` one past 4 GiB − 1.
    pub fn encode(&self) -> Result<Vec<u8>, DecodeError> {
        let levels = u32_count(self.levels.len())?;
        if levels == 0 {
            return Err(DecodeError::OutOfRange { value: 0 });
        }
        let mut meta = [0; 8];
        meta[..4].copy_from_slice(&levels.to_le_bytes());
        let mut body = Vec::new();
        let mut before = None;
        for level in &self.levels {
            check_error(level.error, before)?;
            before = Some(level.error);
            let clusters = u32_count(level.clusters.len())?;
            if clusters == 0 {
                return Err(DecodeError::OutOfRange { value: 0 });
            }
            body.extend_from_slice(&level.error.to_le_bytes());
            body.extend_from_slice(&clusters.to_le_bytes());
        }
        for cluster in self.levels.iter().flat_map(|level| &level.clusters) {
            check_box(&cluster.min, &cluster.max)?;
            body.extend_from_slice(cluster.handle.as_bytes());
            for coordinate in cluster.min.iter().chain(&cluster.max) {
                body.extend_from_slice(&coordinate.to_le_bytes());
            }
        }
        encode(kind::MESH, &meta, &body)
    }
}

impl ClusterBox {
    fn read(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let handle = Handle::from_bytes(reader.array()?);
        let mut point = || -> Result<[f32; 3], DecodeError> {
            Ok([reader.f32()?, reader.f32()?, reader.f32()?])
        };
        let (min, max) = (point()?, point()?);
        check_box(&min, &max)?;
        Ok(ClusterBox { handle, min, max })
    }
}

impl<'a> Cluster<'a> {
    const LENGTH: usize = 16;

    /// Reads a cluster from all of `bytes`. Its encodings are views of them.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        Cluster::from_frame(&Frame::decode(bytes)?)
    }

    /// Reads a cluster from a frame already split.
    pub fn from_frame(frame: &Frame<'a>) -> Result<Self, DecodeError> {
        let mut fields = frame.fields(kind::CLUSTER, MAJOR, MINOR, Cluster::LENGTH)?;
        let vertices = check_count(fields.u32()?, MAX_VERTICES)?;
        let triangles = check_count(fields.u32()?, MAX_TRIANGLES)?;
        let vertex_bytes = fields.u32()?;
        let triangle_bytes = fields.u32()?;
        let length = u64::from(vertex_bytes) + u64::from(triangle_bytes);
        let (encoded_vertices, encoded_triangles) = frame
            .body_fields(MINOR, length)?
            .split_at(vertex_bytes as usize);
        Ok(Cluster {
            vertices: Encoded {
                count: vertices,
                encoding: encoded_vertices,
            },
            triangles: Encoded {
                count: triangles,
                encoding: encoded_triangles,
            },
        })
    }

    /// The cluster's frame. Refuses, as [`Cluster::decode`] would its bytes, no vertices or
    /// triangles, or more than 65,536 of either; and as `out-of-range` encodings past 4 GiB − 1.
    pub fn encode(&self) -> Result<Vec<u8>, DecodeError> {
        let (vertices, triangles) = (self.vertices, self.triangles);
        let words = [
            check_count(vertices.count, MAX_VERTICES)?,
            check_count(triangles.count, MAX_TRIANGLES)?,
            u32_count(vertices.encoding.len())?,
            u32_count(triangles.encoding.len())?,
        ];
        let meta: Vec<u8> = words.iter().flat_map(|word| word.to_le_bytes()).collect();
        encode(
            kind::CLUSTER,
            &meta,
            &[vertices.encoding, triangles.encoding].concat(),
        )
    }

    /// Its vertices and triangles, decoded, for the renderer. Refuses an encoding that isn't one
    /// of as many vertices, or triangles, as the cluster says, and an index past its vertices.
    pub fn contents(&self) -> Result<Contents, ContentsError> {
        // The counts bound what the codecs allocate.
        let vertices =
            check_count(self.vertices.count, MAX_VERTICES).map_err(|_| ContentsError::Vertices)?;
        let triangles = check_count(self.triangles.count, MAX_TRIANGLES)
            .map_err(|_| ContentsError::Triangles)?;
        let decoded = (
            codec::decode_vertices(self.vertices.encoding, vertices as usize, Vertex::SIZE)
                .map_err(|_| ContentsError::Vertices)?,
            codec::decode_indices(self.triangles.encoding, triangles as usize * 3)
                .map_err(|_| ContentsError::Triangles)?,
        );
        check_indices(&decoded.1, vertices)?;
        Ok(Contents {
            vertices: decoded.0,
            indices: decoded.1,
        })
    }
}

impl Contents {
    /// The cluster's frame, its vertices and triangles encoded, for the core. Refuses vertices
    /// that aren't from 1 to 65,536 whole vertices, triangles that aren't from 1 to 65,536 whole
    /// triangles, and an index past the vertices.
    pub fn encode(&self) -> Result<Vec<u8>, ContentsError> {
        let count = |length: usize, size: usize, max: u32| {
            u32::try_from(length / size)
                .ok()
                .filter(|count| length.is_multiple_of(size) && (1..=max).contains(count))
        };
        let vertices = count(self.vertices.len(), Vertex::SIZE, MAX_VERTICES)
            .ok_or(ContentsError::Vertices)?;
        let triangles =
            count(self.indices.len(), 3, MAX_TRIANGLES).ok_or(ContentsError::Triangles)?;
        check_indices(&self.indices, vertices)?;
        let encoded_vertices = codec::encode_vertices(&self.vertices, Vertex::SIZE)
            .expect("whole vertices, of a size the codec takes");
        // The triangles are whole and their indices checked: the codec refuses them only if
        // meshopt-pure is set to write another version.
        let encoded_triangles = codec::encode_indices(&self.indices, vertices as usize)
            .map_err(|_| ContentsError::Version)?;
        let cluster = Cluster {
            vertices: Encoded {
                count: vertices,
                encoding: &encoded_vertices,
            },
            triangles: Encoded {
                count: triangles,
                encoding: &encoded_triangles,
            },
        };
        Ok(cluster
            .encode()
            .expect("a cluster of at most 65,536 vertices and triangles fits a frame"))
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{PI, TAU};

    use super::*;

    const A: Handle = Handle::from_bytes([0xaa; 32]);

    fn mesh() -> Mesh {
        let listed = |x: f32| ClusterBox {
            handle: A,
            min: [x, 0.0, 0.0],
            max: [x + 1.0, 1.0, 1.0],
        };
        Mesh {
            levels: vec![
                Level {
                    error: 0.0,
                    clusters: vec![listed(0.0), listed(1.0)],
                },
                Level {
                    error: 0.25,
                    clusters: vec![listed(0.0)],
                },
            ],
        }
    }

    fn cluster() -> Cluster<'static> {
        Cluster {
            vertices: Encoded {
                count: 3,
                encoding: b"vertices",
            },
            triangles: Encoded {
                count: 1,
                encoding: b"triangle",
            },
        }
    }

    #[test]
    fn each_kind_survives_encoding() {
        assert_eq!(Mesh::decode(&mesh().encode().unwrap()), Ok(mesh()));
        let bytes = cluster().encode().unwrap();
        assert_eq!(Cluster::decode(&bytes), Ok(cluster()));
    }

    /// `bytes` in the minor `minor`, with `extra` appended to their meta, and their body changed
    /// by `body`.
    fn reframed(bytes: &[u8], minor: u8, extra: &[u8], body: fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
        let frame = Frame::decode(bytes).unwrap();
        let (meta, body) = ([frame.meta, extra].concat(), body(frame.body));
        Frame {
            minor,
            meta: &meta,
            body: &body,
            ..frame
        }
        .encode()
        .unwrap()
    }

    #[test]
    fn a_newer_minor_s_additions_are_skipped_and_this_minor_s_refused() {
        let added = |body: &[u8]| [body, &[0x5a; 3]].concat();
        let cut = |body: &[u8]| body[..body.len() - 1].to_vec();
        let same = |body: &[u8]| body.to_vec();
        let (mesh_bytes, cluster_bytes) = (mesh().encode().unwrap(), cluster().encode().unwrap());
        // A newer minor's meta is longer, and its body may be.
        for body in [added, same] {
            let newer = reframed(&mesh_bytes, 1, &[0x5a; 8], body);
            assert_eq!(Mesh::decode(&newer), Ok(mesh()));
            let newer = reframed(&cluster_bytes, 1, &[0x5a; 8], body);
            assert_eq!(Cluster::decode(&newer), Ok(cluster()));
        }
        // In this minor, the body is exactly its fields; in any, no shorter.
        let longer = Err(DecodeError::TrailingBytes { extra: 3 });
        let refused = reframed(&mesh_bytes, 0, &[], added);
        assert_eq!(Mesh::decode(&refused).map(|_| ()), longer);
        let refused = reframed(&cluster_bytes, 0, &[], added);
        assert_eq!(Cluster::decode(&refused).map(|_| ()), longer);
        let newer = reframed(&mesh_bytes, 1, &[0; 8], cut);
        assert!(matches!(
            Mesh::decode(&newer),
            Err(DecodeError::Truncated { .. })
        ));
        let newer = reframed(&cluster_bytes, 1, &[0; 8], cut);
        assert!(matches!(
            Cluster::decode(&newer),
            Err(DecodeError::Truncated { .. })
        ));
    }

    #[test]
    fn the_encoders_refuse_what_the_decoders_would() {
        let encoded = |levels: Vec<Level>| Mesh { levels }.encode();
        let level = |error: f32| Level {
            error,
            ..mesh().levels.remove(1)
        };
        let none = Err(DecodeError::OutOfRange { value: 0 });
        assert_eq!(encoded(vec![]), none);
        assert_eq!(
            encoded(vec![Level {
                clusters: vec![],
                ..level(0.0)
            }]),
            none
        );
        for errors in [
            &[0.5][..],
            &[-0.0],
            &[f32::NAN],
            &[0.0, 0.0],
            &[0.0, 2.0, 1.0],
            &[0.0, f32::INFINITY],
            &[0.0, f32::NAN],
        ] {
            let levels = errors.iter().map(|&error| level(error)).collect();
            let refused = Err(DecodeError::OutOfBounds { field: "error" });
            assert_eq!(encoded(levels), refused, "{errors:?}");
        }
        for (min, max) in [
            ([0.0, 0.0, 2.0], [1.0; 3]),
            ([f32::NEG_INFINITY, 0.0, 0.0], [1.0; 3]),
            ([0.0; 3], [1.0, f32::NAN, 1.0]),
        ] {
            let clusters = vec![ClusterBox {
                handle: A,
                min,
                max,
            }];
            let refused = Err(DecodeError::OutOfBounds { field: "box" });
            assert_eq!(
                encoded(vec![Level {
                    clusters,
                    ..level(0.0)
                }]),
                refused
            );
        }
        // A cluster's counts are from 1 to 65,536.
        let counted = |vertices, triangles| Cluster {
            vertices: Encoded {
                count: vertices,
                ..cluster().vertices
            },
            triangles: Encoded {
                count: triangles,
                ..cluster().triangles
            },
        };
        for (vertices, triangles) in [(0, 1), (65_537, 1), (3, 0), (3, 65_537)] {
            let refused = counted(vertices, triangles).encode();
            assert!(matches!(refused, Err(DecodeError::OutOfRange { .. })));
        }
        let largest = counted(MAX_VERTICES, MAX_TRIANGLES);
        assert_eq!(Cluster::decode(&largest.encode().unwrap()), Ok(largest));
    }

    #[test]
    fn normals_survive_their_octahedral_encoding() {
        // Along the axes, exactly.
        for (normal, octahedral) in [
            ([0.0, 0.0, 1.0], [0, 0]),
            ([0.0, 0.0, -1.0], [32767, 32767]),
            ([1.0, 0.0, 0.0], [32767, 0]),
            ([-1.0, 0.0, 0.0], [-32767, 0]),
            ([0.0, 1.0, 0.0], [0, 32767]),
            ([0.0, -1.0, 0.0], [0, -32767]),
        ] {
            let vertex = Vertex::new([0.0; 3], normal);
            assert_eq!(vertex.octahedral, octahedral);
            assert_eq!(vertex.normal(), normal);
        }
        // In every direction, within 10^-4.
        for i in 0..64 {
            for j in 0..33 {
                let (around, down) = (i as f32 / 64.0 * TAU, j as f32 / 32.0 * PI);
                let normal = [
                    down.sin() * around.cos(),
                    down.sin() * around.sin(),
                    down.cos(),
                ];
                let read = Vertex::new([0.0; 3], normal).normal();
                let far = (0..3).map(|axis| (read[axis] - normal[axis]).abs());
                assert!(
                    far.fold(0.0, f32::max) < 1e-4,
                    "{normal:?} read as {read:?}"
                );
            }
        }
        // Only a normal's direction counts, and one of length 0 becomes +z.
        assert_eq!(
            Vertex::new([0.0; 3], [0.0, 3.0, 4.0]).octahedral,
            [0, 14043]
        );
        assert_eq!(Vertex::new([0.0; 3], [0.0; 3]).octahedral, [0, 0]);
        // −32768 reads as −1, as WebGPU's snorm16 does.
        let least = Vertex {
            position: [0.0; 3],
            octahedral: [-32768, 0],
        };
        assert_eq!(least.normal(), [-1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_vertex_is_its_bytes() {
        let vertex = Vertex {
            position: [1.0, -2.5, 3.0],
            octahedral: [-32767, 1],
        };
        let bytes = [
            0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x20, 0xc0, 0x00, 0x00, 0x40, 0x40, 0x01, 0x80,
            0x01, 0x00,
        ];
        assert_eq!(vertex.to_bytes(), bytes);
        assert_eq!(Vertex::from_bytes(&bytes), vertex);
    }
}
