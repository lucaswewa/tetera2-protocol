//! tetera2's data plane: the messages the core, the renderer and the devices send each other as
//! bytes (tetera2's ADR-0002). The control plane's contract is the core's own.
//!
//! - **No I/O:** the crate only reads and writes the bytes it is given, so the renderer can use it
//!   in wasm.
//! - **The names** every message uses: [`Handle`], [`EntityId`] and [`Version`].
//! - **Every binary message is a [`Frame`]:** a header with a magic, a kind, a version and the
//!   lengths of its meta and its body (`docs/protocol.md`).
//! - **Fixtures are the contract:** every message has binary fixtures under `fixtures/`, which this
//!   crate and the TypeScript package `@tetera2/protocol` are both tested against
//!   (`fixtures/README.md`).
//! - **A reader refuses what it doesn't know** rather than misread it: each way bytes can be wrong
//!   is a [`DecodeError`], with a code the TypeScript package shares.

mod error;
pub mod frame;
mod hex;
mod ids;
mod read;

pub use error::DecodeError;
pub use frame::Frame;
pub use ids::{EntityId, Handle, MAX_SAFE, Version};
