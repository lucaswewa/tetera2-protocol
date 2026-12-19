# ADR-0001: The mesh codec: meshoptimizer's, written and read by meshopt-pure

- Status: Proposed
- Date: 2026-12-19

## Context

- **A mesh chunk compresses a cluster's vertices and indices** (P2.5). The core writes it (tetera2-core's C2.8), and the renderer reads it in its wasm, in the page (tetera2's [ADR-0001](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0001-three-tiers-and-the-renderer-in-the-page.md)). Once the chunk's fixtures are released they never change, so the codec is chosen first.
- **meshoptimizer's codecs are made for this.** Its vertex codec compresses vertex buffers as the GPU reads them, and its index codec triangle lists; both decode at more than a gigabyte a second. glTF's `EXT_meshopt_compression` uses them, and tetera2's plan already proposes meshopt.
- **meshoptimizer is C++.** The renderer's wasm is `wasm32-unknown-unknown`, which has no C library. C++ in it needs a clang with the WebAssembly backend, and stubs for what the C library would give.
- **A spike tried both ways,** on the owner's machine, on 2026-12-19:
  - with `meshopt` 0.7.0, the Rust bindings, which vendor meshoptimizer 1.3, built by LLVM 23.1.7's clang;
  - with `meshopt-pure` 1.3.0, a port of meshoptimizer 1.3 to Rust;
  - on a sphere of 18,721 vertices of 16 bytes and 110,592 indices, compressed natively and decoded in wasm under Node 26.
- **meshoptimizer's C++ decoder can run in the renderer's wasm, but not as released:**
  - Visual Studio 2022's clang, 19.1.5, has no WebAssembly backend. LLVM's own release has;
  - `meshopt` 0.7.0 doesn't build for wasm32: its stub headers lack 13 math functions that meshoptimizer 1.3 calls, such as `floorf` and `frexpf`. meshopt-rs merged the fix on 2026-12-14 (#88), and no release has it yet;
  - with the stubs added, the C++ decoder ran in wasm, and decoded the sphere exactly.
- **meshopt-pure builds for wasm32 with rustc alone, and matched the C++ throughout:**
  - its encodings were the C++'s, byte for byte, and it decoded the C++'s exactly, natively and in wasm;
  - of 4,000 damaged encodings, truncated or with bytes changed, it refused the same 1,638 as the C++, decoded the other 2,362 to the same bytes as the C++, and never panicked;
  - it denies unsafe code, but in its SIMD, which its default feature `simd` turns on.
- **Both are fast and small in wasm:**

  | | meshoptimizer's C++ | meshopt-pure |
  |---|---:|---:|
  | Decoding the sphere | 0.55 ms | 0.62 ms, or 0.38 ms with simd128 |
  | A module that decodes it, with wasm-bindgen's glue | 48 KB, 19 KB gzipped | 42 KB, 17 KB gzipped |

  The sphere's 742 KB compress to 240 KB: the vertices to 66 %, the indices to 9 %.
- **meshopt-pure is new and little known:** one release, 1.3.0 of 2026-10-30, by one author, with 2 stars and no CI. It says it isn't affiliated with meshoptimizer's authors. `meshopt` has 1.5 million downloads.
- **tetera2's rules:** versions at least two weeks old; no unsafe code in the workspace; CI on the owner's machine (tetera2's [ADR-0006](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0006-local-ci-and-releases.md)), where each tool is a step of every machine's setup.

## Decision

1. **Meshes are compressed with meshoptimizer's codecs, version 1 of each:** the vertex codec for vertex buffers, and the index codec for triangle lists, as meshoptimizer 1.3 writes them. Their bytes are the format, whichever code writes them. A reader refuses another version.
2. **The crate writes and reads them with meshopt-pure,** pinned to 1.3.0 and built without its `simd` feature: the same code in the core and in the renderer, natively and in wasm, with no C++ and no unsafe code.
3. **meshoptimizer's C++ is the reference,** in the tests, natively, through `meshopt`. meshopt-pure's encodings must be the C++'s, byte for byte, and it must decode the C++'s as the C++ does, damaged ones included. A new version of either is taken only when these pass.
4. **The codec's tests also run in wasm, under Node,** with wasm-bindgen's test runner, at the renderer's version of wasm-bindgen, 0.2.130. The gate and CI run them.
5. **The codec's API is the crate's own, `codec`,** not meshopt-pure's. Another implementation can then replace it without a caller noticing: meshoptimizer's C++, once a release of `meshopt` builds for wasm32 and LLVM is a tool of the machine, or one of the project's own.

## Consequences

- **The renderer's wasm stays rustc's alone:** no C++ and no LLVM in its build. This repository's tests build the C++ natively, with MSVC, which Rust's toolchain needs anyway.
- **Other readers exist,** since the format is meshoptimizer's: its C++, and its own decoder for JavaScript, on npm as `meshoptimizer`, should TypeScript need to read a chunk's body (P2.5's fixtures).
- **meshopt-pure is trusted because of the tests,** not its reputation. Its two codecs are about 1,800 lines to read.
- **Its other 13,500 lines or so compile too:** simplification, clusters and more. The renderer links none of them; the core may want some, for levels of detail.
- **Decoding is scalar:** under a millisecond for the sphere. If a profile ever shows it, the renderer can turn on `simd`, with wasm's simd128, which brings meshopt-pure's unsafe SIMD in.
- **The codecs detect no damage:** more than half of the damaged encodings decoded without an error. A chunk is content, named by the hash of its bytes (tetera2's [ADR-0002](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0002-the-control-and-data-planes.md), decision 3), which a reader can check.
- **The index codec may rotate a triangle's vertices,** keeping its winding, so a decoded list may differ from the one encoded. Tests compare triangles.
- **wasm-bindgen-test moves with the renderer's wasm-bindgen,** since a machine has one test runner, which must match each repository's wasm-bindgen.
- **meshoptimizer's C++ in wasm stays one step away:** a release of `meshopt` with the fix, two weeks old, and LLVM (a 640 MB installer) on every machine that builds this crate or the renderer for wasm.

## Alternatives considered

- **meshoptimizer's C++ in the renderer's wasm,** through `meshopt`: the plan's first choice, and the reference. Not as released: 0.7.0 needs a patch or a fork for wasm32, and a release with the fix must then be two weeks old. Every machine that builds the wasm would also need LLVM's clang, set up for the `cc` crate. Kept for later (decision 5).
- **The C++ to write, in the core, and meshopt-pure to read, in the renderer.** The core would write with the reference itself, built by MSVC. But two implementations would ship, and would have to agree in production. With meshopt-pure on both sides, one ships, and the tests hold it to the C++, whose encodings it already writes byte for byte.
- **A decoder of the project's own,** ported from the C++. No new dependency, but 600 to 900 lines to write and review, where meshopt-pure's are already held to the C++.
- **Another codec,** such as quantized deltas under LZ4 or Deflate, with pure-Rust crates such as lz4_flex or miniz_oxide. Well known, but a general compressor sees neither a vertex's fields nor a triangle's shared edges, and no other reader knows the format.
- **No compression.** The simplest, and loopback is fast. But the content store, and a core across a network, pay for every byte, and meshoptimizer's codecs cut the sphere to a third, which decodes in under a millisecond.
