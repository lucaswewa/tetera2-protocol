# The protocol

The data plane's contract, in prose: what the crate and the package both read, and the core and the renderer write. The fixtures pin it down byte by byte ([`fixtures/README.md`](../fixtures/README.md)); where this page and a fixture disagree, the fixture wins and this page is fixed.

Integers are little-endian, everywhere.

## Names

The names every other message uses ([ADR-0002](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0002-the-control-and-data-planes.md), decision 3).

### Handle

Data's name: the BLAKE3 hash of its bytes, 32 bytes. Data is addressed immutably, so a handle names one content for ever.

- **In binary:** its 32 bytes, as they are.
- **As text,** in JSON and in URLs such as `/data/{handle}`: 64 lowercase hex digits. Anything else is refused as `invalid-handle`: an uppercase digit, another length, any other character. So a handle has one text, and two texts of one handle never miss each other in a cache.
- **The crate and the package name data, they don't hash it.** The core's content store does.

### EntityId and Version

- **An `EntityId`** names an entity of the document. The core gives entities their ids.
- **A `Version`** is the document's version. It only goes up, and every change, query result and acknowledgement carries one.

Both are integers from 0 to 2<sup>53</sup> − 1, the largest a JavaScript number holds exactly:

- **in binary,** a `u64`;
- **in JSON,** a number;
- **past 2<sup>53</sup> − 1,** both sides refuse it, as `out-of-range`, so that neither reads a value the other can't. At a million versions a second, 2<sup>53</sup> lasts 285 years.

## Frames

Every binary message is a frame: a header of 16 bytes, then the kind's own header, its meta, then its body.

| Offset | Size | Field | |
|---:|---:|---|---|
| 0 | 4 | magic | `89 54 32 50`, or `\x89T2P` |
| 4 | 2 | kind | a `u16`: what the frame holds. 0 is never a kind |
| 6 | 1 | major | a `u8`: the kind's encoding. 0 is never one |
| 7 | 1 | minor | a `u8`: additions to that encoding |
| 8 | 4 | meta length, *m* | a `u32`, a multiple of 8 |
| 12 | 4 | body length, *b* | a `u32` |
| 16 | *m* | meta | the kind's own header: its fields, then zeros to a multiple of 8 |
| 16 + *m* | *b* | body | the bulk bytes |

Nothing follows the body: a frame is a whole message, such as one WebSocket message.

- **The magic starts with `0x89`,** which no UTF-8 text starts with: no JSON or other text is ever read as a frame, nor a frame as text. `T2P` reads in a hex dump.
- **The kind and its major** say which decoder reads the meta and the body. A reader refuses a kind, or a major of it, that it doesn't know, rather than misread it.
- **The minor is for additions.** A newer minor appends fields to the meta:
  - a reader that knows an older minor reads the fields it knows and skips the rest, up to the meta's length;
  - a reader that knows this minor reads every field, and refuses any byte after them that isn't zero.
- **The two lengths split a frame without knowing its kind,** so a relay, a cache or a log can pass on what it can't read.
- **The body starts at a multiple of 8** from the frame's start, so a reader can view it as `f32`, `f64`, `u32` or `u64` values without copying it.
- **A body is at most 4 GiB − 1 bytes.** Bigger data is split into chunks, which a client pulls by level of detail (ADR-0002, decision 5).
- **The header never changes.** A header of another layout would need another magic.
- **What a frame is for is its kind's.** A stream frame's settings counter (ADR-0002, decision 3), or a chunk's handle, is in its kind's meta, not the header: not every frame is a stream's, nor a chunk's.

### The kinds

None yet: the fixtures of `frame` hold any kind, since a frame splits without knowing its own. The data socket's come in P2.3, and mesh chunks in P2.5. Each kind gets a number here, and its layout below, when its phase adds it.

| Kind | Name | Majors | Phase |
|---:|---|---|---|

### When a header is wrong

A reader checks a header in this order, and refuses it at the first check that fails, so that both sides refuse a broken frame with the same error:

| # | Check | Error |
|---:|---|---|
| 1 | its first bytes, up to 4, are the magic's | `bad-magic` |
| 2 | there are 16 bytes | `truncated` |
| 3 | the kind isn't 0 | `unknown-kind` |
| 4 | the major isn't 0 | `unknown-version` |
| 5 | the meta's length is a multiple of 8 | `misaligned` |
| 6 | there are 16 + *m* + *b* bytes: no fewer | `truncated` |
| 7 | and no more | `trailing-bytes` |

A reader of a given kind then refuses another kind as `unknown-kind`, and a major it doesn't know as `unknown-version`.
