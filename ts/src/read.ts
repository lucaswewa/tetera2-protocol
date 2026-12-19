// Reading a message's fields in order. Integers are little-endian, as every message's are.

import { DecodeError } from './error.js'

/** A cursor over a message's bytes, which refuses to read past their end. */
export class Reader {
  readonly #bytes: Uint8Array
  readonly #view: DataView
  #at = 0

  constructor(bytes: Uint8Array) {
    this.#bytes = bytes
    this.#view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  }

  /** The next `n` bytes. */
  take(n: number): Uint8Array {
    const end = this.#at + n
    if (end > this.#bytes.length) {
      throw new DecodeError('truncated', `${end} bytes needed, ${this.#bytes.length} given`)
    }
    const taken = this.#bytes.subarray(this.#at, end)
    this.#at = end
    return taken
  }

  u8(): number {
    const at = this.#at
    this.take(1)
    return this.#view.getUint8(at)
  }

  u16(): number {
    const at = this.#at
    this.take(2)
    return this.#view.getUint16(at, true)
  }

  u32(): number {
    const at = this.#at
    this.take(4)
    return this.#view.getUint32(at, true)
  }

  /** An `f32`, as a number. */
  f32(): number {
    const at = this.#at
    this.take(4)
    return this.#view.getFloat32(at, true)
  }

  /** A `u64`, as a bigint: a number holds only up to 2^53 − 1 exactly. */
  u64(): bigint {
    const at = this.#at
    this.take(8)
    return this.#view.getBigUint64(at, true)
  }

  /** Succeeds only if every byte was read. */
  finish(): void {
    const extra = this.#bytes.length - this.#at
    if (extra !== 0) {
      throw new DecodeError('trailing-bytes', `${extra} after the message`)
    }
  }
}
