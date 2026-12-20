// The names' own tests, as the Rust crate's `ids::tests`.

import { describe, expect, it } from 'vitest'
import {
  MAX_SAFE,
  decodeEntityId,
  decodeHandle,
  decodeVersion,
  encodeEntityId,
  encodeVersion,
  handleBytes,
  handleFromHex,
  nextVersion,
  parseHandle,
  toEntityId,
  toJobId,
  toVersion,
} from '../src/index.js'
import { refusal } from './refusal.js'

const BYTES = Uint8Array.from({ length: 32 }, (_, i) => i)
const TEXT = '000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f'

describe('a handle', () => {
  it('is its bytes as lowercase hex, and back', () => {
    const handle = decodeHandle(BYTES)
    expect(handle).toBe(TEXT)
    expect(handleBytes(handle)).toEqual(BYTES)
    expect(parseHandle(TEXT)).toBe(handle)
    expect(handleFromHex(new TextEncoder().encode(TEXT))).toBe(handle)
  })

  it('has only that text', () => {
    for (const text of [
      TEXT.toUpperCase(),
      TEXT.slice(0, 63),
      `${TEXT}0`,
      `${TEXT}\n`,
      `\ufeff${TEXT}`,
      TEXT.replaceAll('f', 'g'),
      '',
    ]) {
      expect(
        refusal(() => parseHandle(text)),
        text,
      ).toBe('invalid-handle')
      expect(
        refusal(() => handleFromHex(new TextEncoder().encode(text))),
        text,
      ).toBe('invalid-handle')
    }
  })

  it('refuses bytes past ASCII as digits', () => {
    // 0xe6 is 'f' (0x66) with its top bit set: one character a byte, so no digit.
    const digits = new TextEncoder().encode(TEXT)
    digits[63] = 0xe6
    expect(refusal(() => handleFromHex(digits))).toBe('invalid-handle')
  })
})

describe('ids and versions', () => {
  it('stop at 2^53 − 1', () => {
    expect(toVersion(MAX_SAFE)).toBe(9007199254740991)
    expect(toVersion(2n ** 53n - 1n)).toBe(MAX_SAFE)
    for (const value of [2 ** 53, -1, 1.5, Number.NaN, Infinity, 2n ** 53n, -1n]) {
      expect(
        refusal(() => toVersion(value)),
        String(value),
      ).toBe('out-of-range')
      expect(
        refusal(() => toEntityId(value)),
        String(value),
      ).toBe('out-of-range')
      expect(
        refusal(() => toJobId(value)),
        String(value),
      ).toBe('out-of-range')
    }
    expect(toJobId(-0)).toBe(0)
  })

  it('go up by one, until the last', () => {
    expect(nextVersion(toVersion(41))).toBe(42)
    expect(nextVersion(toVersion(MAX_SAFE))).toBeUndefined()
  })

  it('survive binary', () => {
    for (const value of [0, 1, 0x123456789abcd, MAX_SAFE]) {
      expect(decodeVersion(encodeVersion(toVersion(value)))).toBe(value)
      expect(decodeEntityId(encodeEntityId(toEntityId(value)))).toBe(value)
    }
    expect(encodeVersion(toVersion(MAX_SAFE))).toEqual(
      new Uint8Array([0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x1f, 0x00]),
    )
  })

  it('refuse a u64 past 2^53 − 1 in binary', () => {
    const past = new Uint8Array([0x01, 0, 0, 0, 0, 0, 0x20, 0])
    expect(refusal(() => decodeVersion(past))).toBe('out-of-range')
    expect(refusal(() => decodeEntityId(new Uint8Array(8).fill(0xff)))).toBe('out-of-range')
  })
})
