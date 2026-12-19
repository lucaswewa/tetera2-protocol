//! Meshes as the core writes them and the renderer reads them: the story of
//! `fixtures/small-mesh/`, made again from its height field, and what a cluster's contents refuse.
//! Natively, and in wasm, where the renderer reads them.

use std::ops::RangeInclusive;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

use tetera2_protocol::Handle;
use tetera2_protocol::mesh::{
    Cluster, ClusterBox, Contents, ContentsError, Encoded, Level, Mesh, Vertex,
};

/// The story's frames, in the order the renderer fetches them: the mesh, then level 1's cluster,
/// then level 0's two.
const STORY: [&[u8]; 4] = [
    include_bytes!("../../../fixtures/small-mesh/1-mesh.bin"),
    include_bytes!("../../../fixtures/small-mesh/2-coarse.bin"),
    include_bytes!("../../../fixtures/small-mesh/3-fine-left.bin"),
    include_bytes!("../../../fixtures/small-mesh/4-fine-right.bin"),
];

/// The story's height field: z at x from 0 to 4, and y from 0 to 2.
const HEIGHTS: [[i16; 5]; 3] = [[0, 1, 2, 1, 0], [1, 3, 3, 2, 1], [2, 3, 4, 3, 2]];

/// The cluster of the `columns` of the grid whose columns are at the x's `xs`, and rows at the y's
/// `ys`. A vertex's normal is from the slopes between its neighbours, one-sided at the grid's
/// edges, and each square is two triangles, counterclockwise from above.
fn grid(xs: &[usize], ys: &[usize], columns: RangeInclusive<usize>) -> Contents {
    let height = |c: usize, r: usize| f32::from(HEIGHTS[ys[r]][xs[c]]);
    let mut vertices = Vec::new();
    for r in 0..ys.len() {
        for c in columns.clone() {
            let (c0, c1) = (c.saturating_sub(1), (c + 1).min(xs.len() - 1));
            let (r0, r1) = (r.saturating_sub(1), (r + 1).min(ys.len() - 1));
            let dx = (height(c1, r) - height(c0, r)) / (xs[c1] - xs[c0]) as f32;
            let dy = (height(c, r1) - height(c, r0)) / (ys[r1] - ys[r0]) as f32;
            let position = [xs[c] as f32, ys[r] as f32, height(c, r)];
            vertices.extend(Vertex::new(position, [-dx, -dy, 1.0]).to_bytes());
        }
    }
    let (first, width) = (*columns.start(), columns.clone().count());
    let index = |c: usize, r: usize| (r * width + c - first) as u32;
    let mut indices = Vec::new();
    for r in 1..ys.len() {
        for c in first + 1..=*columns.end() {
            let corners = [(c - 1, r - 1), (c, r - 1), (c, r), (c - 1, r)];
            let [a, b, c, d] = corners.map(|(c, r)| index(c, r));
            indices.extend([a, b, c, a, c, d]);
        }
    }
    Contents { vertices, indices }
}

fn vertices(contents: &Contents) -> Vec<Vertex> {
    let (vertices, _) = contents.vertices.as_chunks::<{ Vertex::SIZE }>();
    vertices.iter().map(Vertex::from_bytes).collect()
}

/// The least, or the greatest, of the vertices' coordinates, axis by axis.
fn bound(contents: &Contents, pick: fn(f32, f32) -> f32) -> [f32; 3] {
    let positions = vertices(contents).into_iter().map(|vertex| vertex.position);
    let pick = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|axis| pick(a[axis], b[axis]));
    positions.reduce(pick).expect("a cluster has vertices")
}

fn hash(bytes: &[u8]) -> Handle {
    Handle::from_bytes(*blake3::hash(bytes).as_bytes())
}

#[test]
fn the_core_writes_the_story_from_its_height_field() {
    let (fine, coarse) = ([0, 1, 2, 3, 4], [0, 2, 4]);
    let clusters = [
        grid(&coarse, &[0, 2], 0..=2),
        grid(&fine, &[0, 1, 2], 0..=2),
        grid(&fine, &[0, 1, 2], 2..=4),
    ];
    let frames = clusters.each_ref().map(|cluster| cluster.encode().unwrap());
    let listed = |at: usize| ClusterBox {
        handle: hash(&frames[at]),
        min: bound(&clusters[at], f32::min),
        max: bound(&clusters[at], f32::max),
    };
    let mesh = Mesh {
        levels: vec![
            Level {
                error: 0.0,
                clusters: vec![listed(1), listed(2)],
            },
            // Level 1 is 1 below level 0 at (1, 1), and nowhere further from it: each of level 0's
            // triangles lies in one of level 1's, so the furthest is at a vertex of level 0.
            Level {
                error: 1.0,
                clusters: vec![listed(0)],
            },
        ],
    };
    assert_eq!(mesh.encode().unwrap(), STORY[0]);
    for (frame, fixture) in frames.iter().zip(&STORY[1..]) {
        assert_eq!(frame, fixture);
    }
}

#[test]
fn the_renderer_reads_the_story() {
    let mesh = Mesh::decode(STORY[0]).unwrap();
    // Coarse levels first.
    for level in mesh.levels.iter().rev() {
        for listed in &level.clusters {
            let fetched = STORY[1..]
                .iter()
                .find(|&&frame| hash(frame) == listed.handle);
            let contents = Cluster::decode(fetched.expect("the story holds the cluster"))
                .unwrap()
                .contents()
                .unwrap();
            // Its box is its vertices'.
            assert_eq!(bound(&contents, f32::min), listed.min);
            assert_eq!(bound(&contents, f32::max), listed.max);
            // Each triangle's front faces its vertices' normals.
            let vertices = vertices(&contents);
            for triangle in contents.indices.as_chunks::<3>().0 {
                let [a, b, c] = triangle.map(|index| vertices[index as usize].position);
                let [ab, ac] = [b, c].map(|to| [0, 1, 2].map(|axis| to[axis] - a[axis]));
                let front = [0, 1, 2].map(|axis| {
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    ab[u] * ac[v] - ab[v] * ac[u]
                });
                for index in triangle {
                    let normal = vertices[*index as usize].normal();
                    assert!((0..3).map(|axis| front[axis] * normal[axis]).sum::<f32>() > 0.0);
                }
            }
        }
    }
}

/// The triangles, each rotated to start at its least index: the same triangles, with the same
/// fronts.
fn rotated(indices: &[u32]) -> Vec<[u32; 3]> {
    let rotated = |&[a, b, c]: &[u32; 3]| match a.min(b).min(c) {
        least if least == a => [a, b, c],
        least if least == b => [b, c, a],
        _ => [c, a, b],
    };
    indices.as_chunks::<3>().0.iter().map(rotated).collect()
}

#[test]
fn the_story_survives_decoding() {
    assert_eq!(Mesh::decode(STORY[0]).unwrap().encode().unwrap(), STORY[0]);
    for frame in &STORY[1..] {
        let cluster = Cluster::decode(frame).unwrap();
        assert_eq!(cluster.encode().unwrap(), *frame);
        let contents = cluster.contents().unwrap();
        let again = Cluster::decode(&contents.encode().unwrap())
            .unwrap()
            .contents()
            .unwrap();
        assert_eq!(again.vertices, contents.vertices);
        assert_eq!(rotated(&again.indices), rotated(&contents.indices));
    }
}

#[test]
fn an_index_past_the_vertices_is_refused() {
    let past = include_bytes!("../../../fixtures/cluster/index-past-vertices.bin");
    let past = Cluster::decode(past).unwrap().contents();
    assert_eq!(
        past,
        Err(ContentsError::Index {
            index: 3,
            vertices: 3
        })
    );
    let triangle = include_bytes!("../../../fixtures/cluster/cluster.bin");
    let triangle = Cluster::decode(triangle).unwrap().contents().unwrap();
    let past = Contents {
        indices: vec![0, 1, 3],
        ..triangle
    };
    assert_eq!(
        past.encode(),
        Err(ContentsError::Index {
            index: 3,
            vertices: 3
        })
    );
}

#[test]
fn encodings_of_other_counts_are_refused() {
    let largest = include_bytes!("../../../fixtures/cluster/largest-counts.bin");
    let largest = Cluster::decode(largest).unwrap().contents();
    assert_eq!(largest, Err(ContentsError::Vertices));
    let cluster = Cluster::decode(STORY[1]).unwrap();
    let more = |encoded: Encoded<'static>| Encoded {
        count: encoded.count + 1,
        ..encoded
    };
    let vertices = Cluster {
        vertices: more(cluster.vertices),
        ..cluster
    };
    assert_eq!(vertices.contents(), Err(ContentsError::Vertices));
    let triangles = Cluster {
        triangles: more(cluster.triangles),
        ..cluster
    };
    assert_eq!(triangles.contents(), Err(ContentsError::Triangles));
}

#[test]
fn contents_no_cluster_holds_are_refused() {
    let vertex = Vertex::new([0.0; 3], [0.0, 0.0, 1.0]).to_bytes();
    let contents = |vertices: usize, indices: Vec<u32>| Contents {
        vertices: vertex.repeat(vertices),
        indices,
    };
    let part = Contents {
        vertices: vertex.repeat(3)[1..].to_vec(),
        indices: vec![0, 1, 2],
    };
    assert_eq!(part.encode(), Err(ContentsError::Vertices));
    for vertices in [0, 65_537] {
        let refused = contents(vertices, vec![0, 1, 2]).encode();
        assert_eq!(refused, Err(ContentsError::Vertices));
    }
    for indices in [vec![], vec![0, 1], [0, 1, 2].repeat(65_537)] {
        let refused = contents(3, indices).encode();
        assert_eq!(refused, Err(ContentsError::Triangles));
    }
    // The most of each a cluster holds.
    let largest = contents(
        65_536,
        (0..65_536 * 3).map(|index| index % 65_536).collect(),
    );
    let cluster = largest.encode().unwrap();
    let read = Cluster::decode(&cluster).unwrap().contents().unwrap();
    assert_eq!(read.vertices, largest.vertices);
    assert_eq!(rotated(&read.indices), rotated(&largest.indices));
}
