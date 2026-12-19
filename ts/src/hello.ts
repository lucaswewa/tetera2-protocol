/**
 * `hello`, the fixtures' first message: a number and a text.
 *
 * It isn't part of the data plane. It proves that the package and the Rust crate read the same
 * bytes the same way, until the first real messages arrive in P2.1.
 *
 * Its layout, little-endian:
 *
 * | Offset | Size | Field |
 * |---:|---:|---|
 * | 0 | 4 | `number`, a `u32` |
 * | 4 | 2 | the text's length in bytes, `n`, a `u16` |
 * | 6 | `n` | `text`, in UTF-8 |
 *
 * Nothing follows the text.
 *
 * @module
 */

import { Reader } from './read.js'

/** A decoded `hello`. */
export interface Hello {
  /** Any number. */
  number: number
  /** Any text. */
  text: string
}

/** Reads a `hello` from all of `bytes`, or throws a `DecodeError`. */
export function decodeHello(bytes: Uint8Array): Hello {
  const reader = new Reader(bytes)
  const number = reader.u32()
  const text = reader.utf8(reader.u16())
  reader.finish()
  return { number, text }
}
