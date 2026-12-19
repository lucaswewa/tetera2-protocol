// The reader's own tests, as the Rust crate's `read::tests`.

import { describe, expect, it } from 'vitest'
import { DecodeError } from '../src/index.js'
import { Reader } from '../src/read.js'

/** The code of the `DecodeError` that `read` throws. */
function refusal(read: () => unknown): string {
  try {
    read()
  } catch (error) {
    if (error instanceof DecodeError) return error.code
    throw error
  }
  throw new Error('nothing refused')
}

describe('the reader', () => {
  it('reads integers little-endian', () => {
    const reader = new Reader(new Uint8Array([0x01, 0x02, 0x03, 0x04, 0x05, 0x06]))
    expect(reader.u16()).toBe(0x0201)
    expect(reader.u32()).toBe(0x06050403)
    reader.finish()
  })

  it('reads a u32 past 2^31 as positive', () => {
    expect(new Reader(new Uint8Array([0xff, 0xff, 0xff, 0xff])).u32()).toBe(0xffffffff)
  })

  it('reads within a view of a larger buffer', () => {
    const buffer = new Uint8Array([0xaa, 0x01, 0x02, 0xbb])
    expect(new Reader(buffer.subarray(1, 3)).u16()).toBe(0x0201)
  })

  it('refuses to read past the end', () => {
    const reader = new Reader(new Uint8Array([0x01, 0x02, 0x03]))
    expect(reader.u16()).toBe(0x0201)
    expect(refusal(() => reader.u32())).toBe('truncated')
  })

  it('refuses bytes left over', () => {
    const reader = new Reader(new Uint8Array([0x01, 0x02, 0x03]))
    reader.u16()
    expect(refusal(() => reader.finish())).toBe('trailing-bytes')
  })

  it("refuses a text that isn't UTF-8", () => {
    expect(refusal(() => new Reader(new Uint8Array([0x68, 0xff])).utf8(2))).toBe('invalid-utf8')
  })
})
