// The data socket's frames' own tests, as the Rust crate's `data::tests`, but its account of
// requests in flight, which is the Rust crate's only.

import { describe, expect, it } from 'vitest'
import {
  type Request,
  type Response,
  decodeCancel,
  decodeFrame,
  decodeRequest,
  decodeResponse,
  encodeCancel,
  encodeFrame,
  encodeRequest,
  encodeResponse,
  parseHandle,
} from '../src/index.js'
import { refusal } from './refusal.js'

const A = parseHandle('aa'.repeat(32))
const REQUEST: Request = { id: 7, priority: 300, handle: A }
const CONTENT = new TextEncoder().encode('content')

/** `bytes` with their minor set to `minor`, and `extra` appended to their meta. */
function withMeta(bytes: Uint8Array, minor: number, extra: number[]): Uint8Array {
  const frame = decodeFrame(bytes)
  return encodeFrame({ ...frame, minor, meta: new Uint8Array([...frame.meta, ...extra]) })
}

describe("the data socket's frames", () => {
  it('survive encoding', () => {
    expect(decodeRequest(encodeRequest(REQUEST))).toEqual(REQUEST)
    expect(decodeCancel(encodeCancel({ id: 7 }))).toEqual({ id: 7 })
    for (const response of [
      { id: 7, status: 'ok', handle: A, content: CONTENT },
      { id: 7, status: 'ok', handle: A, content: new Uint8Array() },
      { id: 7, status: 'failed', handle: A, content: new Uint8Array() },
    ] satisfies Response[]) {
      expect(decodeResponse(encodeResponse(response))).toEqual(response)
    }
  })

  it("are read by their kind's reader only", () => {
    expect(refusal(() => decodeRequest(encodeCancel({ id: 7 })))).toBe('unknown-kind')
    expect(refusal(() => decodeCancel(encodeRequest(REQUEST)))).toBe('unknown-kind')
  })

  it("skip a newer minor's fields, and refuse more in their own", () => {
    expect(decodeRequest(withMeta(encodeRequest(REQUEST), 1, Array(8).fill(0x5a)))).toEqual(REQUEST)
    expect(
      refusal(() => decodeRequest(withMeta(encodeRequest(REQUEST), 0, Array(8).fill(0)))),
    ).toBe('trailing-bytes')
    // A newer minor's meta is longer: one that isn't is missing its fields.
    expect(refusal(() => decodeRequest(withMeta(encodeRequest(REQUEST), 1, [])))).toBe('truncated')
    // Padding is zeros in this minor, and a newer minor's to skip.
    const padded = encodeCancel({ id: 7 })
    padded[16 + 5] = 1
    expect(refusal(() => decodeCancel(padded))).toBe('unknown-value')
    expect(decodeCancel(withMeta(padded, 1, Array(8).fill(0)))).toEqual({ id: 7 })
  })

  it('give a response content only with ok', () => {
    const response: Response = { id: 7, status: 'not-found', handle: A, content: CONTENT }
    expect(refusal(() => encodeResponse(response))).toBe('trailing-bytes')
    const unknown = { ...response, status: 'lost' as Response['status'], content: new Uint8Array() }
    expect(refusal(() => encodeResponse(unknown))).toBe('unknown-value')
  })

  it("refuse to write a field its type can't hold", () => {
    for (const id of [-1, 1.5, 2 ** 32, Number.NaN]) {
      expect(refusal(() => encodeRequest({ ...REQUEST, id }))).toBe('out-of-range')
      expect(refusal(() => encodeCancel({ id }))).toBe('out-of-range')
    }
    expect(refusal(() => encodeRequest({ ...REQUEST, priority: 2 ** 32 }))).toBe('out-of-range')
    expect(decodeRequest(encodeRequest({ ...REQUEST, id: 2 ** 32 - 1 })).id).toBe(2 ** 32 - 1)
  })
})
