// The reader's own tests, as the Rust crate's `read::tests`.

import { describe, expect, it } from 'vitest'
import { Reader } from '../src/read.js'
import { refusal } from './refusal.js'

describe('the reader', () => {
  it('reads integers little-endian', () => {
    const reader = new Reader(new Uint8Array(Array.from({ length: 15 }, (_, i) => i + 1)))
    expect(reader.u8()).toBe(0x01)
    expect(reader.u16()).toBe(0x0302)
    expect(reader.u32()).toBe(0x07060504)
    expect(reader.u64()).toBe(0x0f0e0d0c0b0a0908n)
    reader.finish()
  })

  it('reads integers past their sign bit as positive', () => {
    const reader = new Reader(new Uint8Array(15).fill(0xff))
    expect(reader.u8()).toBe(0xff)
    expect(reader.u16()).toBe(0xffff)
    expect(reader.u32()).toBe(0xffffffff)
    expect(reader.u64()).toBe(0xffffffffffffffffn)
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
})
