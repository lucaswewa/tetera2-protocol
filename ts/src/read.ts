// Reading a message's fields in order. Integers are little-endian, as every message's are.

import { DecodeError } from './error.js'

// `fatal`, to refuse what isn't UTF-8 as Rust's `str::from_utf8` does. `ignoreBOM`, to keep a
// leading U+FEFF as Rust does, where TextDecoder would drop it (the fixture `hello-bom`).
const utf8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true })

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

  /** The next `n` bytes, as UTF-8 text. */
  utf8(n: number): string {
    const bytes = this.take(n)
    try {
      return utf8.decode(bytes)
    } catch {
      throw new DecodeError('invalid-utf8', "a text isn't UTF-8")
    }
  }

  /** Succeeds only if every byte was read. */
  finish(): void {
    const extra = this.#bytes.length - this.#at
    if (extra !== 0) {
      throw new DecodeError('trailing-bytes', `${extra} after the message`)
    }
  }
}
