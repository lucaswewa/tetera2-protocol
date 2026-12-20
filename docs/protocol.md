# The protocol

The data plane's contract, in prose: what the crate and the package both read, and the core and the renderer write. The fixtures pin it down byte by byte ([`fixtures/README.md`](../fixtures/README.md)); where this page and a fixture disagree, the fixture wins and this page is fixed.

Binary integers are little-endian, everywhere. JSON messages follow [JSON](#json).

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
- **in JSON, by its value:** `42`, `42.0` and `4.2e1` are all 42, since a JavaScript reader can't tell them apart. A writer writes `42`.

### JobId

Since 0.1.1. A `JobId` names a [job](#jobs): long work that a command started, such as an import. The core gives jobs their ids.

- **Only JSON carries one:** it has no binary form.
- **An integer from 0 to 2<sup>53</sup> − 1, read by its value,** as an `EntityId` is in JSON. One past it is refused as `invalid-message`.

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
- **The minor is for additions.** A newer minor appends fields to the meta, after the older ones and their padding, so its meta is longer:
  - a reader of an older minor reads the fields it knows, and skips the rest up to the meta's length. It refuses a newer minor's meta that isn't longer than its own as `truncated`, since the newer fields are missing;
  - in its own minor, a reader takes the meta to be exactly its fields, then zeros to a multiple of 8. It refuses a longer meta as `trailing-bytes`, and padding that isn't zero as `unknown-value`. So a frame has one encoding;
  - the bodies of a mesh and of a cluster, which hold fields, take additions the same way, after their fields: a reader of an older minor skips them, and in its own minor refuses them as `trailing-bytes`. Other bodies don't: a request's and a cancellation's are empty in every minor, and a response's is its content;
  - a new value of a field, such as a response's status, isn't an addition: an older reader would refuse it. It needs a new major.
- **The two lengths split a frame without knowing its kind,** so a relay, a cache or a log can pass on what it can't read.
- **The body starts at a multiple of 8** from the frame's start, so a reader can view it as `f32`, `f64`, `u32` or `u64` values without copying it.
- **A body is at most 4 GiB − 1 bytes.** Bigger data is split into chunks, which a client pulls by level of detail (ADR-0002, decision 5).
- **The header never changes.** A header of another layout would need another magic.
- **What a frame is for is its kind's.** A stream frame's settings counter (ADR-0002, decision 3), or a chunk's handle, is in its kind's meta, not the header: not every frame is a stream's, nor a chunk's.

### The kinds

Each kind gets a number here, and its layout in its own section, when its phase adds it. The fixtures of `frame` hold any kind, since a frame splits without knowing its own.

| Kind | Name | Majors | Phase | |
|---:|---|---|---|---|
| 1 | request | 1 | P2.3 | [the data socket](#request-kind-1) |
| 2 | cancel | 1 | P2.3 | [the data socket](#cancel-kind-2) |
| 3 | response | 1 | P2.3 | [the data socket](#response-kind-3) |
| 4 | mesh | 1 | P2.5 | [meshes](#mesh-kind-4) |
| 5 | cluster | 1 | P2.5 | [meshes](#cluster-kind-5) |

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

A kind's reader then checks, in this order:

| # | Check | Error |
|---:|---|---|
| 8 | the kind is its own | `unknown-kind` |
| 9 | it knows the major | `unknown-version` |
| 10 | the meta holds its fields, and in a newer minor more: no shorter | `truncated` |
| 11 | in its own minor, no longer | `trailing-bytes` |
| 12 | in its own minor, the padding is zeros | `unknown-value` |
| 13 | each field, in order | its own errors |
| 14 | the body holds what the kind says: nothing for a request, a cancellation, and a response but one with `ok`; a mesh's levels and clusters; a cluster's two encodings. No less | `truncated` |
| 15 | and no more, but a newer minor's additions to a mesh's or a cluster's | `trailing-bytes` |
| 16 | each of the body's fields, in order: a mesh's levels, then its clusters | their own errors |

## JSON

The subscription's messages are JSON text, one a WebSocket text message.

- **UTF-8, with nothing around the value:** no BOM, nothing after it. Bytes that aren't one JSON value are refused as `invalid-json`.
- **A message is an object with a `type`,** and its other fields by name. A JSON value that isn't one of the messages is refused as `invalid-message`: a field missing or of the wrong type, a `type`, an `op` or a job's `status` the reader doesn't know, a number out of its range.
- **A field the reader doesn't know is passed over,** not refused: it's a newer minor's addition. The message decodes to the fields the reader knows.
- **A `type`, an `op` or a job's `status` the reader doesn't know is refused.** A new one is a break, so it needs a new minor, which the subscription negotiates.
- **Numbers:**
  - floats, such as a transform's, are read exactly, as JavaScript reads them. serde_json needs its `float_roundtrip` feature for that;
  - a number past an `f64` is refused as `invalid-json`, as serde_json refuses it.
- **What the fixtures don't pin,** where readers may differ: a key twice in one object, a text with a lone surrogate, and an unknown field nested more than 100 deep. Writers write none of them.

In Rust, the crate's types are serde's, and serde_json reads them from text, `from_str`, after the bytes are checked as UTF-8: `from_slice` passes over a byte that isn't UTF-8 in a field it skips. serde_json's `Syntax` and `Eof` errors are `invalid-json`, and its `Data` errors `invalid-message`. In TypeScript, the package's decoders read and check them, from text or from bytes.

## The subscription

How a client follows the document or the scene ([ADR-0002](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0002-the-control-and-data-planes.md), decision 4). It's a WebSocket route of the core's own. On a socket that authenticates with its first message, teta-wot's `{"authorization": "Bearer …"}`, the subscription starts after it.

### Subscribing

The client sends one `subscribe`, and nothing after it:

```json
{ "type": "subscribe", "topic": "scene", "since": 41, "protocol": "0.1" }
```

| Field | |
|---|---|
| `topic` | `doc`, for the UI's stores, or `scene`, for the renderer |
| `since` | the last version the client applied. Absent, or `null`, for a client with nothing yet |
| `protocol` | the protocol's version the client speaks: the release's major and minor, `0.1` for every 0.1.x |

The core reads `protocol` first, alone, and answers `unsupported-protocol` before it reads the rest. So a client of another minor finds out at once, even when the rest of its `subscribe` is new.

### What the core sends

| `type` | Fields | |
|---|---|---|
| `snapshot` | `version`, `handle` | the topic at `version`, as content: a [snapshot](#snapshots). The changes after it follow |
| `changes` | `changes` | a batch of [changes](#changes), in version order |
| `resync` | | the client fell behind: the core closes the socket |
| `error` | `code`, `message`, and `supported` with `unsupported-protocol` | the core closes the socket |

- **Its first answer to `subscribe` comes at once:**
  - the changes after `since`, while the core still retains them: a batch, empty if the client is up to date;
  - otherwise a snapshot, then the changes after it;
  - or an error.
- **Versions only go up across messages,** but they skip: a topic's changes are only the ones it shows, so the scene's skip what isn't drawn. A client applies a change only if its version is greater than the last it applied.
- **A client reconnects by subscribing again,** `since` the last version it applied, after a lost connection and after `resync` alike. The core answers with a snapshot if that version is no longer retained.
- **An error's `code`** is one of these, or another a newer core sends; the client shows the `message` of one it doesn't know.

  | Code | |
  |---|---|
  | `unsupported-protocol` | the core doesn't speak the client's `protocol`. `supported` lists those it does |
  | `invalid-message` | the client sent what isn't a `subscribe`, or a second one |

### Changes

A change is what one command did to the topic, at the version it made:

| Field | |
|---|---|
| `version` | the version the command made |
| `session` | the session that sent the command |
| `command` | the command's id: it flows into its jobs, changes and data (ADR-0002, decision 8) |
| `operations` | what happened to the entities, in order |
| `job` | since 0.1.1, with a job's start, a step of it or its finish: the [job](#jobs), as it is after the change. Absent, or `null`, otherwise |

| `op` | Fields | |
|---|---|---|
| `entity-added` | `entity` | a whole [entity](#entities) |
| `entity-removed` | `id` | |
| `transform-changed` | `id`, `transform` | |
| `material-changed` | `id`, `material` | |
| `data-changed` | `id`, `data` | the entity's handles, all of them |

### Jobs

Since 0.1.1. A job is long work that a command started, such as an import ([ADR-0002](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0002-the-control-and-data-planes.md), decision 2). The core gives it a [`JobId`](#jobid) at once, and its start and its finish are changes, so a subscriber never misses either: a [snapshot](#snapshots) lists the jobs not finished at its version.

```json
{ "id": 3, "status": "error", "reason": "not a mesh: no PLY header" }
```

| Field | |
|---|---|
| `id` | its `JobId` |
| `status` | `pending`, waiting to run; `running`; or, once it has finished, `completed`, `cancelled` or `error` |
| `reason` | with `error`: why, for people |

- **A job's changes are its command's, at versions of their own:** each carries the `session` and the `command` that started the job, and says where the job is after it. Its `operations` are what happened to the entities at that version: the change that completes an import adds what it imported.
- **Its status only moves on:** from `pending` to `running`, and from either to one of the three that finish it. No change names a finished job again.
- **A status the reader doesn't know is refused,** as an `op` is: a new one is a break.
- **Its progress isn't a change.** ADR-0002 coalesces progress, and a change is reliable.

### Entities

| Field | |
|---|---|
| `id` | its `EntityId` |
| `kind` | what it is, such as `mesh`. Any text: a client draws or lists the kinds it knows, and passes over the rest |
| `transform` | where it is: a 4 × 4 matrix of `f64`, in 16 numbers, column by column |
| `material` | `color`, in sRGB, 3 numbers from 0 to 1, and `opacity`, from 0 to 1 |
| `data` | its data's handles, by name, such as `{"mesh": "…"}`. The names are its kind's |

The renderer clamps a colour or an opacity past 0 to 1; the decoders don't refuse one.

### Snapshots

A snapshot is content, JSON text under its handle: the topic's entities at a version, and since 0.1.1 its jobs.

```json
{ "topic": "doc", "version": 50, "entities": [], "jobs": [{ "id": 3, "status": "running" }] }
```

| Field | |
|---|---|
| `topic` | `doc` or `scene` |
| `version` | its version |
| `entities` | its [entities](#entities) |
| `jobs` | since 0.1.1: the [jobs](#jobs) not finished at its version, `pending` or `running`. Absent, `null` or empty when there are none, as in a 0.1.0 core's snapshots |

## The data socket

How a client asks for content, cancels it, and gets it back ([ADR-0002](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0002-the-control-and-data-planes.md), decision 5). It's a WebSocket route of the core's own, one socket a client, apart from the subscription's, so that bulk bytes never hold up a change. Each message is one binary frame. On a socket that authenticates with its first message, teta-wot's text message comes first. The socket doesn't negotiate the protocol's version: the client's [subscription](#subscribing) does, and each frame says its own.

### Requests and responses

- **A client sends requests and cancellations; the core sends responses.**
- **Every request gets one response, and only one:** its content, `not-found`, `cancelled` or `failed`. So a client knows when a request is done, and refuses a response that answers no request in flight. In Rust, `data::Requests` keeps that account.
- **A request's id is the client's:** any `u32` that none of its requests in flight has. A counter that wraps will do.
- **The core sends the highest priority first,** and of equal ones the earliest. A client still takes responses in any order, and matches each to its request by its id.
- **A cancellation ends a request early.**
  - The core answers `cancelled` if it hasn't sent the content yet.
  - If it has, the cancellation finds nothing in flight, and the core passes it over.
  - A client decodes no content for a request it cancelled, even content that crossed its cancellation.
- **`not-found` is also the answer for content the session may not read,** so that a client can't find out by a hash whether such content exists (ADR-0002, decision 8: a hash isn't a permission).
- **A side closes the socket on a frame it can't read:** the core also on a request whose id is in flight, and a client on a response that answers none of its requests. The client connects again, and asks again.
- **A response is one frame,** never split, so a large one holds up those behind it. Content that a client pulls by priority comes in chunks, each content of its own (ADR-0002, decision 5).

### Request, kind 1

| Offset | Size | Field | |
|---:|---:|---|---|
| 0 | 4 | id | a `u32`, the client's |
| 4 | 4 | priority | a `u32`: higher is sooner |
| 8 | 32 | handle | the content's |

No body.

### Cancel, kind 2

| Offset | Size | Field | |
|---:|---:|---|---|
| 0 | 4 | id | a `u32`: the request's |
| 4 | 4 | padding | zeros |

No body.

### Response, kind 3

| Offset | Size | Field | |
|---:|---:|---|---|
| 0 | 4 | id | a `u32`: the request's |
| 4 | 4 | status | a `u32`, below |
| 8 | 32 | handle | the request's |

The body is the content with `ok`, and empty otherwise.

| Status | | |
|---:|---|---|
| 1 | `ok` | the body is the content |
| 2 | `not-found` | the core has no such content, or the session may not read it |
| 3 | `cancelled` | the request was cancelled before its content was sent |
| 4 | `failed` | the core couldn't read the content |

- **0 is never a status,** and a reader refuses a status it doesn't know as `unknown-value`.
- **The handle comes back,** so that a response says what it holds by itself, for a log or a cache, and a client checks it against its request's: a response with another handle than its request's answers no request either.
- **The decoders don't hash the content.** A client that wants to can check it against the handle.

## Meshes

How the core sends a mesh and the renderer reads it. A `mesh` entity's `data` names its mesh, `{"mesh": "…"}`: a [mesh](#mesh-kind-4), content of its own, which lists the mesh's levels of detail and the clusters of each. Each cluster is content of its own too, a [cluster](#cluster-kind-5): the renderer fetches those it draws, by priority (ADR-0002, decision 5).

- **A mesh comes in levels of detail,** finest first.
  - Level 0 is the mesh as the core has it. Each level after it is the whole mesh again, coarser, with its error: how far its surface may be from level 0's, at most, in the mesh's units.
  - Levels share no clusters, and their clusters don't line up with each other's, so a renderer draws one level of a mesh at a time: the coarsest whose error it can't see. It fetches the coarse levels first.
- **A level comes in clusters,** each with its box, so that the renderer culls a cluster before it fetches it.
- **A cluster is drawn by itself:**
  - its vertices, and triangles of its own indices, at most 65,536 of each;
  - compressed with meshoptimizer's codecs ([ADR-0001](adr/0001-the-mesh-codec.md)).
- **Coordinates are the mesh's own,** which the entity's transform places. Positions are `f32`, so the core keeps a mesh near its origin, and the transform holds where it is.
- **A triangle's front is counterclockwise,** seen from the side its normals point to.

### Mesh, kind 4

| Offset | Size | Field | |
|---:|---:|---|---|
| 0 | 4 | levels | a `u32`: how many, at least 1 |
| 4 | 4 | padding | zeros |

The body is the levels, finest first, then their clusters, level by level, then in a newer minor its additions:

| Size | Field |
|---:|---|
| 8 × *levels* | each level: its error, and how many clusters it has |
| 56 × *clusters* | each cluster: its handle and its box. *clusters* is the sum of the levels' counts |

A level:

| Offset | Size | Field | |
|---:|---:|---|---|
| 0 | 4 | error | an `f32`, in the mesh's units: 0 for level 0, and for the others greater than the error of the level before |
| 4 | 4 | clusters | a `u32`: how many, at least 1 |

A cluster:

| Offset | Size | Field | |
|---:|---:|---|---|
| 0 | 32 | handle | its cluster frame's |
| 32 | 12 | min | three `f32`: the least x, y and z of its vertices |
| 44 | 12 | max | three `f32`: the greatest |

- **A reader checks the lengths first:** the levels' count, then the body's: the levels' bytes, then, from their counts of clusters, the clusters'. Then each level's fields, in order, then each cluster's.
- **`out-of-range`:**
  - no levels, or a level without clusters;
  - a level 0 error that isn't 0, −0 included, so that a mesh has one encoding;
  - an error of another level that isn't finite, or isn't greater than the error before it;
  - a box with a bound that isn't finite, or a min past its max.
- **The handles aren't checked:** like any handle, each is only a name.

### Cluster, kind 5

| Offset | Size | Field | |
|---:|---:|---|---|
| 0 | 4 | vertices | a `u32`: how many, from 1 to 65,536 |
| 4 | 4 | triangles | a `u32`: how many, from 1 to 65,536 |
| 8 | 4 | vertex bytes, *v* | a `u32`: the length of the vertices' encoding |
| 12 | 4 | triangle bytes, *t* | a `u32`: the length of the triangles' encoding |

The body is the vertices' encoding, *v* bytes, then the triangles', *t* bytes, then in a newer minor its additions.

- **The vertices' encoding** is meshoptimizer's vertex codec's, version 1, of *vertices* vertices of 16 bytes each:

  | Offset | Size | Field | |
  |---:|---:|---|---|
  | 0 | 12 | position | three `f32`: x, y and z |
  | 12 | 4 | normal | two `i16`, *a* and *b*: its octahedral encoding, below |

- **The triangles' encoding** is its index codec's, version 1, of 3 × *triangles* indices, three a triangle, each below *vertices*. The codec may rotate a triangle's indices, which keeps its front.
- **A normal's octahedral encoding,** as WebGPU's `snorm16x2` reads it:
  - *u* = *a* / 32767 and *v* = *b* / 32767, each at least −1;
  - *n* = (*u*, *v*, 1 − |*u*| − |*v*|);
  - if *n*'s z is below 0, its x and y become (1 − |*v*|) · sign(*u*) and (1 − |*u*|) · sign(*v*), where sign(0) is 1;
  - the normal is *n*, normalized.
- **`out-of-range`:** no vertices or triangles, or more than 65,536 of either.
- **What reads a cluster's encodings:**
  - The decoders read the meta, and split the body into the two encodings, without decoding them.
  - The crate also decodes them, for the renderer: `mesh::Cluster::contents`. It refuses an encoding that isn't one of as many vertices, or triangles, as the meta says, and an index past the vertices.
  - The package doesn't: the renderer, which draws the clusters, is in Rust (ADR-0002, decision 9).
