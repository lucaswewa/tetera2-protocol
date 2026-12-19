# The fixtures

The data plane's contract, as bytes. Each fixture is a message's bytes and a description of what they decode to, and the Rust crate and the TypeScript package are both tested against every one (tetera2's [ADR-0002](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0002-the-control-and-data-planes.md), decision 9).

## A fixture

- **Two files with one name:** `<name>.bin`, the bytes, and `<name>.json`, their description.
  - A fixture's name is its path under `fixtures/` without the extension, with `/` between folders: `hello` now, later such as `frame/bad-magic`.
- **The description** is a JSON object with these fields, and no others:

  | Field | |
  |---|---|
  | `message` | which message the bytes are: the name of a decoder that both sides have |
  | `about` | one line: what the fixture shows |
  | `value` | what the bytes decode to: the message as the TypeScript package returns it, and as the Rust crate serializes it with serde |
  | `error` | instead of `value`: the code of the error the bytes are refused with |

  Exactly one of `value` and `error`.
- **A value is plain JSON.** Integers past 2<sup>53</sup>, which a JavaScript number can't hold exactly, have no form yet: P2.1's `Version`, a `u64`, decides it.

## The error codes

Each way bytes can be wrong has a code, the same on both sides: `DecodeError::code()` in Rust, `DecodeError.code` in TypeScript.

| Code | The bytes |
|---|---|
| `truncated` | end before the message does |
| `trailing-bytes` | go on after the message |
| `invalid-utf8` | hold a text that isn't UTF-8 |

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
- **`hello` isn't part of the data plane.** It proves the harnesses until the first real messages, in P2.1; its layout is in `crates/tetera2-protocol/src/hello.rs` and `ts/src/hello.ts`.
