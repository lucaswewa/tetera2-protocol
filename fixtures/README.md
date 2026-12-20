# The fixtures

The data plane's contract, as bytes. Each fixture is a message's bytes and a description of what they decode to, and the Rust crate and the TypeScript package are both tested against every one (tetera2's [ADR-0002](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0002-the-control-and-data-planes.md), decision 9).

## A fixture

- **Two files with one name:** `<name>.bin`, the bytes, and `<name>.json`, their description.
  - A fixture's name is its path under `fixtures/` without the extension, with `/` between folders, such as `frame/bad-magic`. Each message's fixtures are in a folder of their own, and a story's, such as `session/`, `exchange/` or `small-mesh/`, in its own, numbered in order.
- **The description** is a JSON object with these fields, and no others:

  | Field | |
  |---|---|
  | `message` | which message the bytes are: the name of a decoder that both sides have |
  | `about` | one line: what the fixture shows |
  | `value` | what the bytes decode to: the message as the TypeScript package returns it, and as the Rust crate serializes it with serde |
  | `error` | instead of `value`: the code of the error the bytes are refused with |

  Exactly one of `value` and `error`.
- **A value is plain JSON:**
  - integers are numbers. Every integer of the protocol fits a JavaScript number exactly: ids and versions stop at 2<sup>53</sup> − 1 ([`docs/protocol.md`](../docs/protocol.md), Names);
  - numbers compare by value, as JavaScript sees them: `1` and `1.0` are one number;
  - bytes, such as a frame's meta and body, are their lowercase hex, two digits a byte;
  - a JSON message's value is the message itself, with only the fields its reader knows.

## The error codes

Each way bytes can be wrong has a code, the same on both sides: `DecodeError::code()` in Rust, `DecodeError.code` in TypeScript.

| Code | The bytes |
|---|---|
| `truncated` | end before the message does |
| `trailing-bytes` | go on after the message |
| `bad-magic` | don't start with a frame's magic |
| `unknown-kind` | are a frame of kind 0, or of a kind the reader doesn't know |
| `unknown-version` | are a frame of major 0, or of a major of its kind the reader doesn't know |
| `misaligned` | are a frame whose meta isn't a multiple of 8 bytes long |
| `out-of-range` | hold a number past its field: an id or a version past 2<sup>53</sup> − 1; or a mesh's or a cluster's count, error or box that it may not have ([`docs/protocol.md`](../docs/protocol.md), Meshes) |
| `invalid-handle` | are a handle's text that isn't 64 lowercase hex digits |
| `unknown-value` | hold a value its field doesn't have: a response's status that isn't one, or padding that isn't zero |
| `invalid-json` | aren't one JSON value in UTF-8 |
| `invalid-message` | are JSON, but not the message: a field missing or of the wrong type, a `type`, an `op` or a job's `status` the reader doesn't know, a number out of its range |

Rust's crate has no JSON reader of its own: serde_json reads its types, and the harness gives its errors these two codes, as [`docs/protocol.md`](../docs/protocol.md) says.

## The messages

| Message | The bytes | Its value |
|---|---|---|
| `frame` | a frame, of any kind ([`docs/protocol.md`](../docs/protocol.md), Frames) | `kind`, `major`, `minor`, `meta` and `body`: the frame split, neither its meta nor its body read |
| `handle` | a handle's 32 bytes | its text |
| `handle-text` | a handle's text, as its bytes: 64 lowercase hex digits | its text |
| `entity-id` | an id, a little-endian `u64` | the id |
| `version` | a version, a little-endian `u64` | the version |
| `client-message` | what a client sends the subscription, in JSON | the message |
| `server-message` | what the core sends it, in JSON | the message |
| `change` | a change, in JSON | the change |
| `snapshot` | a snapshot's content, in JSON | the snapshot |
| `request` | a frame of kind 1: a client asks for content | `id`, `priority` and `handle` |
| `cancel` | a frame of kind 2: a client cancels a request | `id` |
| `response` | a frame of kind 3: the core answers one | `id`, `status`, `handle` and `content`, the body |
| `mesh` | a frame of kind 4: a mesh's levels of detail and their clusters | `levels`, each with its `error` and its `clusters`, each with its `handle`, `min` and `max` |
| `cluster` | a frame of kind 5: a cluster's vertices and triangles, encoded | `vertices` and `triangles`, each its `count` and its `encoding`, not decoded |

Each kind of frame gets its own message, and its own folder, when a phase adds it.

The mesh codec's test data isn't here: the codec isn't a message, and only the crate's tests read it, in `crates/tetera2-protocol/tests/data/` ([ADR-0001](../docs/adr/0001-the-mesh-codec.md)). The mesh chunks that hold its bytes are messages, `mesh` and `cluster`, with fixtures here. A cluster's value is its frame split, its encodings as they are: only the crate decodes them, for the renderer, and its tests hold the fixtures' encodings to what they say (`crates/tetera2-protocol/tests/mesh.rs`).

## The harnesses

`crates/tetera2-protocol/tests/fixtures.rs` and `ts/test/fixtures.test.ts` each read every fixture here.

- **A fixture passes** when its bytes decode to exactly its `value`, compared as JSON, or are refused with exactly its `error`.
- **Every byte of a fixture with a `value` counts.** Each harness changes each byte in turn, and the check must fail for every one. So a description says everything its bytes say, and a decoder that ignores a byte is caught.
- **Nothing is skipped.** The harness fails on:
  - a `.bin` without its `.json`, or the reverse;
  - a description with a field it doesn't know, or with both `value` and `error`;
  - a message that side has no decoder for;
  - any other file, but these README files.

## The rules

- **A released fixture never changes.** A new encoding gets a new version and new fixtures; readers keep decoding the old ones for as long as they're supported.
- **The bytes are binary to Git** (`.gitattributes`), so no checkout changes them.
