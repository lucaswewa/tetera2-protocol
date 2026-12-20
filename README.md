# tetera2-protocol

The data plane's contract for [tetera2](https://github.com/lucaswewa/tetera2), an experiment in architecture for scientific software with CAD-style interaction: the messages that its core, its renderer and its devices send each other as bytes. Handles, chunk and stream headers, scene changes, the subscription's messages and the devices' capability schemas arrive in the phases of [the plan](https://github.com/lucaswewa/tetera2/blob/main/docs/plan/tetera2-protocol.md).

It is a Rust crate and a TypeScript package, both tested against the same binary fixtures, so the two read every message the same way ([ADR-0002](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0002-the-control-and-data-planes.md), decision 9). It depends on nothing, and is released by its tag: the crate as a git dependency, the package as a tarball ([ADR-0003](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0003-repositories-pins-and-deliverables.md)).

## What's here

```
crates/tetera2-protocol/  the Rust crate, with no I/O, so it builds for wasm too
ts/                       the TypeScript package, @tetera2/protocol
docs/protocol.md          the contract in prose: the names, the frame, JSON, the subscription, the data socket, meshes
docs/adr/                 this repository's decisions, such as its mesh codec
fixtures/                 each message's bytes and what they decode to, which both are tested against
CHANGELOG.md              what each release adds and changes
xtask/                    the gate, local CI and releases, adapted from tetera2's
deny.toml                 cargo-deny's checks: the licences allowed, advisories, the sources of crates
CLAUDE.md                 the rules for working here: the contract, delivering a change, dependencies, checks
```

[`fixtures/README.md`](fixtures/README.md) says what a fixture is, and how the two harnesses read them.

## Using a release

Each release is a tag, `v<version>`, with its GitHub release: [`CHANGELOG.md`](CHANGELOG.md) says what each holds.

- **The crate,** as a git dependency on the tag:

  ```toml
  [dependencies]
  tetera2-protocol = { git = "https://github.com/lucaswewa/tetera2-protocol", tag = "v0.1.1" }
  ```

- **The package,** as the release's tarball, which its `SHA256SUMS` lists. npm records its integrity hash in the lockfile:

  ```powershell
  npm install https://github.com/lucaswewa/tetera2-protocol/releases/download/v0.1.1/tetera2-protocol-0.1.1.tgz
  ```

## Setting up

Windows 11 on x86_64 only (CLAUDE.md).

1. **Visual Studio 2022's C++ build tools**, with the Windows SDK: Rust's MSVC toolchain links with them.
2. **Rust through rustup, on the MSVC host.** The repository pins its toolchain and its wasm target (`rust-toolchain.toml`), tetera2's, but a toolchain file can't name a host, so rustup's default host decides it:

   ```powershell
   rustup set default-host x86_64-pc-windows-msvc
   ```

3. **Node 24 or later,** with npm. Then install the package's tools from the lock:

   ```powershell
   npm --prefix ts ci
   ```

4. **cargo-deny,** which the checks run:

   ```powershell
   cargo install cargo-deny --version 0.20.2 --locked
   ```

5. **wasm-bindgen's test runner,** which runs the codec's and meshes' tests in wasm, under Node. Its version is the renderer's wasm-bindgen, which `Cargo.lock` must match:

   ```powershell
   cargo install wasm-bindgen-cli --version 0.2.130 --locked
   ```

## Working on it

| | |
|---|---|
| `cargo xtask gate` | every check, on the working tree: the lockfiles, formatting, clippy, the Rust tests, the crate's wasm build, the codec's and meshes' tests in wasm under Node, cargo-deny, then the package's lint, typecheck and tests. Run it before each commit |
| `cargo xtask ci` | CI, on this machine ([ADR-0006](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0006-local-ci-and-releases.md)): every check, on a fresh clone of the last commit after `npm ci`. Its summary, in `target/ci/runs/`, goes in the pull request |
| `cargo xtask release v0.1.0` | a release, on this machine: `ci`'s checks on a fresh clone of the tag, then the package's tarball and `SHA256SUMS`, into `dist/v0.1.0/`, for the owner to publish |
| `cargo test` | the crate's tests, the fixtures among them |
| `cargo test -p tetera2-protocol --target wasm32-unknown-unknown --test codec --test codec_version --test mesh` | the codec's and meshes' tests, in wasm under Node |
| `npm --prefix ts test` | the package's tests, the same fixtures among them |
| `npm --prefix ts run build` | the package, into `ts/dist/` |

## Status

**0.1.1** ([`CHANGELOG.md`](CHANGELOG.md)): the names and the frame every message uses, the subscription and what a change says, the jobs that commands start, the data socket's frames, which ask for content, cancel it and bring it back, the mesh codec, and meshes, in levels of detail and clusters: [`docs/protocol.md`](docs/protocol.md). Next, in the plan's milestone 3, mesh chunks gain edges, for snapping and wide lines, and their parts' ids, for picking.
