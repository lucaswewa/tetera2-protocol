# Working on tetera2-protocol

`tetera2-protocol` is the data plane's contract: handles, chunk and stream headers, scene changes, the subscription's messages, the devices' capability schemas. It holds a Rust crate, `tetera2-protocol`, and a TypeScript package, `@tetera2/protocol`, both tested against the binary fixtures in `fixtures/` (tetera2's [ADR-0002](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0002-the-control-and-data-planes.md), decision 9). It depends on nothing; the core, the renderer and the devices use its releases ([ADR-0003](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0003-repositories-pins-and-deliverables.md)).

- **The architecture** is in tetera2's [`docs/architecture.md`](https://github.com/lucaswewa/tetera2/blob/main/docs/architecture.md), and its decisions in tetera2's [`docs/adr/`](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/README.md). Checked out side by side, they are in `..\tetera2\docs\`.
- **The plan,** this repository's phases, is tetera2's [`docs/plan/tetera2-protocol.md`](https://github.com/lucaswewa/tetera2/blob/main/docs/plan/tetera2-protocol.md), and [how phases work](https://github.com/lucaswewa/tetera2/blob/main/docs/plan/README.md#how-phases-work).
- **A decision that changes the architecture** gets an ADR first, in tetera2's template's format, with the status "Proposed" until the owner accepts it: in tetera2's `docs/adr/` when it spans the repositories, otherwise in this repository's `docs/adr/`.

## Delivering a change

- **One branch and one pull request per change.** The owner approves every pull request before it is merged.
  - Never merge without that approval.
  - Never push to `main`, and never create a tag, without the owner's word.
  - **A phase of the plan** is one such change: the branch `p2.3-short-name`, the title `P2.3: <title>`, its description as [how phases work](https://github.com/lucaswewa/tetera2/blob/main/docs/plan/README.md#how-phases-work) says.
- **A change across repositories lands bottom-up:** this repository first, then the renderer, the core or the devices, then tetera2's pins.
- **Nothing from a local checkout is committed:** no `file:` package in `ts/package-lock.json`.

## The contract

- **Every message has fixtures,** and the crate and the package both decode every one: [`fixtures/README.md`](fixtures/README.md) says how.
- **Every binary message is self-describing,** a frame ([`docs/protocol.md`](docs/protocol.md)): a magic number, a kind, its format version and its lengths, so a reader refuses what it doesn't know instead of misreading it. A change to the protocol changes that page with its fixtures.
- **The subscription negotiates the protocol's version,** so a client and a core of different releases find out at once.
- **A released fixture never changes.** A new encoding gets a new version and new fixtures; readers keep decoding the old ones for as long as they're supported.
- **Additions within a minor version, breaks in a new one,** while it's 0.x.
- **No I/O in the crate,** so the renderer can use it in wasm; nothing from Node in the package's `src/`, which runs in the page.

## Rules

- **Platforms.** Windows 11 on x86_64 only. The crate also builds for `wasm32-unknown-unknown`, for the renderer.
- **CI and releases run on the owner's machine,** not on GitHub (tetera2's [ADR-0006](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0006-local-ci-and-releases.md)). GitHub runs no workflow; don't add one.
- **Line endings.** The repository stores LF. A fixture's `.bin` is binary to Git (`.gitattributes`).
- **Unsafe code** is forbidden in the workspace (`unsafe_code = "forbid"`).
- **Tests:**
  - wait for a condition, never a fixed time;
  - give each test its own folder and port: port 0, or a temporary directory.

## Dependencies

- **Licences** must be on deny.toml's list: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, CC0-1.0 or Unlicense. Anything else, MPL-2.0 included, needs the owner's decision, recorded under `exceptions` in deny.toml for the one crate that needs it.
- **Use versions at least two weeks old.**
  - npm: `npm install --before=<the date two weeks ago>`, in `ts/`.
  - Cargo: `cargo update -p <crate> --precise <version>` back to the newest version old enough, for each crate that is newer.
  - An advisory that only a newer version fixes goes to the owner: wait, or take the newer version.
- **Name each new dependency** in the pull request, with what it is for.

## Checks

tetera2's [ADR-0006](https://github.com/lucaswewa/tetera2/blob/main/docs/adr/0006-local-ci-and-releases.md). The two commands run the same checks: the lockfiles, formatting, clippy, the Rust tests, the crate's wasm build, the codec's and meshes' tests in wasm under Node, and cargo-deny, then the package's lint, typecheck and tests.

- **Before each commit,** on the working tree; it stops at the first failure:

  ```powershell
  cargo xtask gate
  ```

- **Before opening a pull request, and again on its last commit,** on a fresh clone of the commit, after `npm ci`:

  ```powershell
  cargo xtask ci
  ```

  It checks the commit, not the working tree, so commit first. Paste its `summary.md`, from `target/ci/runs/`, into the pull request's description. A pull request is merged only with a passing summary for its head commit.

## Releases

tetera2's ADR-0006.

- **A release's phase** is a pull request like any other. It moves the version in `Cargo.toml` and in `ts/package.json`, with `npm version <version> --no-git-tag-version`, and `PROTOCOL` with its major or minor: the tests hold them together. It gives `CHANGELOG.md` the version's section, dated.
- **Then, only with the owner's word, at each step:**

1. The owner tags the commit `v<version>`: the crate's version, in `Cargo.toml`, which must be the package's, in `ts/package.json`, and which `CHANGELOG.md` dates.
2. Build and check the release on a fresh clone of the tag:

   ```powershell
   cargo xtask release v0.1.0
   ```

   The package's tarball, `tetera2-protocol-<version>.tgz`, and `SHA256SUMS` go to `dist/v0.1.0/`, and its summary to `target/ci/runs/`.
3. The owner pushes the tag, which releases the crate, and makes the GitHub release from those files, with the summary as its notes.
