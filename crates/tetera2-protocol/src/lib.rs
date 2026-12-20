//! tetera2's data plane: the messages the core, the renderer and the devices send each other as
//! bytes (tetera2's ADR-0002). The control plane's contract is the core's own.
//!
//! - **No I/O:** the crate only reads and writes the bytes it is given, so the renderer can use it
//!   in wasm.
//! - **The names** every message uses: [`Handle`], [`EntityId`], [`Version`] and [`JobId`].
//! - **Every binary message is a [`Frame`]:** a header with a magic, a kind, a version and the
//!   lengths of its meta and its body (`docs/protocol.md`).
//! - **The subscription's messages,** JSON as serde reads and writes it: [`subscription`] for
//!   subscribing, resuming and resyncing, and [`scene`] for what a change says. serde_json reads
//!   them exactly with its `float_roundtrip` feature.
//! - **The data socket's frames,** in [`data`]: requests, cancellations and responses, and
//!   [`data::Requests`], a client's account of them.
//! - **Meshes' codecs,** in [`codec`]: meshoptimizer's, written and read by meshopt-pure, in
//!   Rust, natively and in wasm (`docs/adr/0001-the-mesh-codec.md`).
//! - **Meshes,** in [`mesh`]: a mesh's levels of detail and their clusters, and each cluster's
//!   vertices and triangles, compressed with those codecs.
//! - **Fixtures are the contract:** every message has binary fixtures under `fixtures/`, which this
//!   crate and the TypeScript package `@tetera2/protocol` are both tested against
//!   (`fixtures/README.md`).
//! - **A reader refuses what it doesn't know** rather than misread it: each way bytes can be wrong
//!   is a [`DecodeError`], with a code the TypeScript package shares.

pub mod codec;
pub mod data;
mod error;
pub mod frame;
mod hex;
mod ids;
pub mod mesh;
mod read;
pub mod scene;
pub mod subscription;

pub use error::DecodeError;
pub use frame::Frame;
pub use ids::{EntityId, Handle, JobId, MAX_SAFE, Version};
