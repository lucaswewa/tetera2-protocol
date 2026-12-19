# tetera2-protocol

The data plane's contract for [tetera2](https://github.com/lucaswewa/tetera2), an experiment in architecture for scientific software with CAD-style interaction: the messages that its core, its renderer and its devices send each other as bytes. Handles, chunk and stream headers, scene changes, the subscription's messages and the devices' capability schemas arrive in the phases of [the plan](https://github.com/lucaswewa/tetera2/blob/main/docs/plan/tetera2-protocol.md).

It is a Rust crate and a TypeScript package, both tested against the same binary fixtures, so the two read every message the same way ([ADR-0002](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0002-the-control-and-data-planes.md), decision 9). It depends on nothing, and is released by its tag: the crate as a git dependency, the package as a tarball ([ADR-0003](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0003-repositories-pins-and-deliverables.md)).

## What's here

```
crates/tetera2-protocol/  the Rust crate, with no I/O, so it builds for wasm too
ts/                       the TypeScript package, @tetera2/protocol
fixtures/                 each message's bytes and what they decode to, which both are tested against
deny.toml                 cargo-deny's checks: the licences allowed, advisories, the sources of crates
CLAUDE.md                 the rules for working here: the contract, delivering a change, dependencies, checks
```

[`fixtures/README.md`](fixtures/README.md) says what a fixture is, and how the two harnesses read them.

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

## Working on it

| | |
|---|---|
| `cargo test` | the crate's tests, the fixtures among them |
| `npm --prefix ts test` | the package's tests, the same fixtures among them |
| `npm --prefix ts run build` | the package, into `ts/dist/` |

CLAUDE.md lists the checks to run before each commit.

## Status

A scaffold: the workspace, the package and the fixtures (P0.1). The only message is `hello`, which proves the two harnesses until the first real messages, in P2.1. Local CI and releases come next, in P0.2.
