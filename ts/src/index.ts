/**
 * tetera2's data plane in TypeScript: the messages the core, the renderer and the devices send
 * each other as bytes (tetera2's ADR-0002), as the Rust crate `tetera2-protocol` reads them.
 *
 * - **Fixtures are the contract:** every message has binary fixtures under `fixtures/`, which this
 *   package and the Rust crate are both tested against (fixtures/README.md).
 * - **A reader refuses what it doesn't know** rather than misread it: each way bytes can be wrong
 *   is a {@link DecodeError}, with a code the Rust crate shares.
 *
 * @module
 */

export { DecodeError, type DecodeErrorCode } from './error.js'
export { decodeHello, type Hello } from './hello.js'
