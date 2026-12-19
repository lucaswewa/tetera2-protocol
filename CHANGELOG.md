# Changelog

All notable changes to tetera2-protocol are recorded here, in the format of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). The crate, `tetera2-protocol`, and the package, `@tetera2/protocol`, share one version, which follows [Semantic Versioning](https://semver.org/): while it's 0.x, a new minor may break, and a patch doesn't. The protocol a release speaks is its major and minor.

## [Unreleased]

## [0.1.0] - 2026-12-19

The first release: the names every message uses, the frame every binary message is, the subscription's messages, the data socket's frames, and meshes, as [`docs/protocol.md`](https://github.com/lucaswewa/tetera2-protocol/blob/v0.1.0/docs/protocol.md) describes them. It speaks the protocol `0.1`.

- **The crate** is a git dependency on the tag `v0.1.0`. It does no I/O, and builds for `wasm32-unknown-unknown` as well as natively.
- **The package** is the release's tarball, `tetera2-protocol-0.1.0.tgz`: ES modules with their types, for browsers and for Node 24 and later.

### Added

- **The names:** a `Handle`, data's BLAKE3 hash, as its 32 bytes and as 64 lowercase hex digits; an `EntityId` and a `Version`, each at most 2<sup>53</sup> − 1, so that JavaScript reads them exactly.
- **The frame,** for every binary message: a header of 16 bytes, with a magic, a kind, the kind's major and minor, and the lengths of its meta and its body.
  - **A reader refuses what it doesn't know** rather than misread it, in a fixed order of checks. Each way bytes can be wrong has an error code that the crate and the package share, 11 in all.
  - **A newer minor adds at the end:** of a meta, and of a mesh's or a cluster's body. A reader skips a newer minor's additions, and refuses bytes past the end of its own minor's.
- **The subscription's messages,** in JSON:
  - a client's `subscribe`, to the document or to the scene, with the protocol it speaks and the last version it applied;
  - the core's answers: a snapshot, batches of changes, `resync`, and errors, `unsupported-protocol` among them;
  - what a change does to entities, and an entity's kind, transform, material and data.
- **The data socket's frames:** a request for content by its handle, with a priority; its cancellation; and its response, the content, or `not-found`, `cancelled` or `failed`. In Rust, `data::Requests` keeps a client's account of its requests in flight.
- **The mesh codec,** in Rust: meshoptimizer's vertex and index codecs, version 1 of each, written and read by meshopt-pure 1.3.0, natively and in wasm ([ADR-0001](https://github.com/lucaswewa/tetera2-protocol/blob/v0.1.0/docs/adr/0001-the-mesh-codec.md)).
- **Meshes:**
  - a mesh, kind 4: its levels of detail, finest first, each with its error, and each level's clusters, by their handles, with their boxes;
  - a cluster, kind 5: its vertices and its triangles, at most 65,536 of each, compressed with the codec. A vertex is 16 bytes: its position, three `f32`s, and its normal, octahedral in two `snorm16`s;
  - the crate decodes a cluster's contents, for the renderer, refusing an index past its vertices, and encodes them, for the core. The package splits a cluster's two encodings, without decoding them.
- **The fixtures,** 123 of them: each a message's bytes, and what they decode to or the error they're refused with. The crate and the package read every one alike. Three are stories:
  - a session of the subscription, which falls behind and resumes;
  - an exchange on the data socket, by priority, with a cancellation;
  - a small mesh, in two levels and three clusters.

[Unreleased]: https://github.com/lucaswewa/tetera2-protocol/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/lucaswewa/tetera2-protocol/releases/tag/v0.1.0
