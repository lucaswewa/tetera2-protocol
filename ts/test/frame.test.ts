// Frames' own tests, as the Rust crate's `frame::tests` and its property tests.

import { describe, expect, it } from 'vitest'
import { type Frame, FRAME_HEADER_LENGTH, decodeFrame, encodeFrame } from '../src/index.js'
import { refusal } from './refusal.js'

const FRAME: Frame = {
  kind: 0x0102,
  major: 3,
  minor: 4,
  meta: new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]),
  body: new Uint8Array([0xaa, 0xbb, 0xcc]),
}

describe('a frame', () => {
  it('is its header, its meta, then its body', () => {
    const bytes = encodeFrame(FRAME)
    expect(bytes).toEqual(
      new Uint8Array([
        0x89, 0x54, 0x32, 0x50, 0x02, 0x01, 3, 4, 8, 0, 0, 0, 3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8,
        0xaa, 0xbb, 0xcc,
      ]),
    )
    expect(decodeFrame(bytes)).toEqual(FRAME)
  })

  it('survives encoding, at every size of meta and body', () => {
    for (let words = 0; words < 4; words++) {
      for (let size = 0; size < 20; size++) {
        const frame: Frame = {
          ...FRAME,
          meta: Uint8Array.from({ length: words * 8 }, (_, i) => i),
          body: Uint8Array.from({ length: size }, (_, i) => 0xff - i),
        }
        const bytes = encodeFrame(frame)
        expect(bytes.length).toBe(FRAME_HEADER_LENGTH + words * 8 + size)
        expect(decodeFrame(bytes)).toEqual(frame)
      }
    }
  })

  it('is decoded into views of its bytes, its body at a multiple of 8', () => {
    const bytes = encodeFrame({ ...FRAME, body: new Uint8Array(16) })
    const { meta, body } = decodeFrame(bytes)
    expect(meta.buffer).toBe(bytes.buffer)
    expect(body.byteOffset % 8).toBe(0)
    expect(new Float64Array(body.buffer, body.byteOffset, 2)).toHaveLength(2)
  })

  it('is decoded from within a larger buffer', () => {
    const bytes = encodeFrame(FRAME)
    const larger = new Uint8Array(bytes.length + 2)
    larger.set(bytes, 1)
    expect(decodeFrame(larger.subarray(1, bytes.length + 1))).toEqual(FRAME)
  })

  it("isn't written if it would be refused", () => {
    expect(refusal(() => encodeFrame({ ...FRAME, kind: 0 }))).toBe('unknown-kind')
    expect(refusal(() => encodeFrame({ ...FRAME, major: 0 }))).toBe('unknown-version')
    expect(refusal(() => encodeFrame({ ...FRAME, meta: new Uint8Array(3) }))).toBe('misaligned')
    for (const frame of [
      { ...FRAME, kind: 0x10000 },
      { ...FRAME, kind: -1 },
      { ...FRAME, major: 256 },
      { ...FRAME, minor: 1.5 },
    ]) {
      expect(
        refusal(() => encodeFrame(frame)),
        JSON.stringify(frame),
      ).toBe('out-of-range')
    }
  })

  it('cut short is truncated, and with more after it has trailing bytes', () => {
    const bytes = encodeFrame(FRAME)
    for (let length = 4; length < bytes.length; length++) {
      expect(
        refusal(() => decodeFrame(bytes.subarray(0, length))),
        `${length}`,
      ).toBe('truncated')
    }
    const more = new Uint8Array(bytes.length + 3)
    more.set(bytes)
    expect(refusal(() => decodeFrame(more))).toBe('trailing-bytes')
  })
})
