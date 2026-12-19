/**
 * Frames: the header every binary message starts with (docs/protocol.md, Frames), as the Rust
 * crate's `frame`.
 *
 * | Offset | Size | Field |
 * |---:|---:|---|
 * | 0 | 4 | magic, `89 54 32 50` |
 * | 4 | 2 | kind, a `u16`, never 0 |
 * | 6 | 1 | major, a `u8`, never 0 |
 * | 7 | 1 | minor, a `u8` |
 * | 8 | 4 | meta length *m*, a `u32`, a multiple of 8 |
 * | 12 | 4 | body length *b*, a `u32` |
 * | 16 | *m* | meta, the kind's own header |
 * | 16 + *m* | *b* | body |
 *
 * @module
 */

import { DecodeError } from './error.js'
import { Reader } from './read.js'

/** The bytes every frame starts with: `0x89`, which no UTF-8 text starts with, then `T2P`. */
export const FRAME_MAGIC: readonly number[] = [0x89, 0x54, 0x32, 0x50]

/** The header's length in bytes, before the meta. */
export const FRAME_HEADER_LENGTH = 16

/** A frame, split into its header's fields, its meta and its body, without reading either. */
export interface Frame {
  /** What the frame holds. */
  readonly kind: number
  /** The kind's encoding. */
  readonly major: number
  /** Additions to that encoding. */
  readonly minor: number
  /** The kind's own header: its fields, then zeros to a multiple of 8. */
  readonly meta: Uint8Array
  /** The bulk bytes, which start at a multiple of 8 from the frame's start. */
  readonly body: Uint8Array
}

/**
 * Splits all of `bytes` into a frame, checking its header in the order docs/protocol.md gives, so
 * that both sides refuse a broken frame with one error. The meta and the body are views of
 * `bytes`, not copies.
 */
export function decodeFrame(bytes: Uint8Array): Frame {
  // 1: the magic, as far as there are bytes.
  const start = Math.min(bytes.length, FRAME_MAGIC.length)
  for (let at = 0; at < start; at++) {
    if (bytes[at] !== FRAME_MAGIC[at]) throw new DecodeError('bad-magic', 'not a frame')
  }
  // 2: the whole header.
  if (bytes.length < FRAME_HEADER_LENGTH) {
    throw new DecodeError('truncated', `${FRAME_HEADER_LENGTH} bytes needed, ${bytes.length} given`)
  }
  const header = new Reader(bytes.subarray(FRAME_MAGIC.length, FRAME_HEADER_LENGTH))
  const kind = header.u16()
  const major = header.u8()
  const minor = header.u8()
  const metaLength = header.u32()
  const bodyLength = header.u32()
  // 3 and 4: 0 is never a kind, nor a major.
  if (kind === 0) throw new DecodeError('unknown-kind', 'kind 0')
  if (major === 0) throw new DecodeError('unknown-version', `major 0 of kind ${kind}`)
  // 5: the body starts at a multiple of 8.
  if (metaLength % 8 !== 0) {
    throw new DecodeError('misaligned', `a meta of ${metaLength} bytes, not a multiple of 8`)
  }
  // 6 and 7: the lengths are the frame's. At most 2^34, which a number holds exactly.
  const length = FRAME_HEADER_LENGTH + metaLength + bodyLength
  if (bytes.length < length) {
    throw new DecodeError('truncated', `${length} bytes needed, ${bytes.length} given`)
  }
  if (bytes.length > length) {
    throw new DecodeError('trailing-bytes', `${bytes.length - length} after the message`)
  }
  const metaEnd = FRAME_HEADER_LENGTH + metaLength
  return {
    kind,
    major,
    minor,
    meta: bytes.subarray(FRAME_HEADER_LENGTH, metaEnd),
    body: bytes.subarray(metaEnd),
  }
}

/** Whether `value` is an integer from 0 to `max`. */
function within(value: number, max: number): boolean {
  return Number.isInteger(value) && value >= 0 && value <= max
}

/**
 * The frame's bytes. Refuses, with the error {@link decodeFrame} would give its bytes, a frame that
 * would be refused: kind or major 0, a meta that isn't a multiple of 8 bytes, or a meta or a body
 * past 4 GiB − 1; and as `out-of-range` a kind, major or minor that its field can't hold.
 */
export function encodeFrame(frame: Frame): Uint8Array {
  const { kind, major, minor, meta, body } = frame
  for (const [field, value, max] of [
    ['kind', kind, 0xffff],
    ['major', major, 0xff],
    ['minor', minor, 0xff],
    ['meta length', meta.length, 0xffffffff],
    ['body length', body.length, 0xffffffff],
  ] as const) {
    if (!within(value, max)) throw new DecodeError('out-of-range', `the ${field}, ${value}`)
  }
  if (kind === 0) throw new DecodeError('unknown-kind', 'kind 0')
  if (major === 0) throw new DecodeError('unknown-version', `major 0 of kind ${kind}`)
  if (meta.length % 8 !== 0) {
    throw new DecodeError('misaligned', `a meta of ${meta.length} bytes, not a multiple of 8`)
  }
  const bytes = new Uint8Array(FRAME_HEADER_LENGTH + meta.length + body.length)
  const view = new DataView(bytes.buffer)
  bytes.set(FRAME_MAGIC)
  view.setUint16(4, kind, true)
  view.setUint8(6, major)
  view.setUint8(7, minor)
  view.setUint32(8, meta.length, true)
  view.setUint32(12, body.length, true)
  bytes.set(meta, FRAME_HEADER_LENGTH)
  bytes.set(body, FRAME_HEADER_LENGTH + meta.length)
  return bytes
}

/**
 * A reader of the meta's first `length` bytes, the fields of a frame of `kind` and `major` for a
 * reader of `minor`, checked as docs/protocol.md says, in its order: the kind, the major, then the
 * meta's length and padding. For the kinds' modules: the package doesn't export it.
 */
export function kindFields(
  frame: Frame,
  kind: number,
  major: number,
  minor: number,
  length: number,
): Reader {
  if (frame.kind !== kind) throw new DecodeError('unknown-kind', `kind ${frame.kind}`)
  if (frame.major !== major) {
    throw new DecodeError('unknown-version', `major ${frame.major} of kind ${kind}`)
  }
  // A newer minor appends fields after this one's and their padding, so its meta is longer.
  const padded = Math.ceil(length / 8) * 8
  const least = frame.minor === minor ? padded : padded + 8
  if (frame.meta.length < least) {
    throw new DecodeError('truncated', `${least} bytes of meta needed, ${frame.meta.length} given`)
  }
  // A newer minor's fields are skipped; in this minor, the meta is exactly its fields.
  if (frame.minor === minor) {
    if (frame.meta.length > padded) {
      throw new DecodeError('trailing-bytes', `${frame.meta.length - padded} after the fields`)
    }
    const set = frame.meta.subarray(length).find((byte) => byte !== 0)
    if (set !== undefined) throw new DecodeError('unknown-value', `${set} in the padding`)
  }
  return new Reader(frame.meta.subarray(0, length))
}

/**
 * The body's first `length` bytes, its fields, for a reader of `minor`: a shorter body is
 * truncated, and in this minor a longer one has trailing bytes. A newer minor's additions follow
 * the fields, and are skipped. For the kinds' modules: the package doesn't export it.
 */
export function bodyFields(frame: Frame, minor: number, length: number): Uint8Array {
  if (frame.body.length < length) {
    throw new DecodeError('truncated', `${length} bytes of body needed, ${frame.body.length} given`)
  }
  if (frame.minor === minor && frame.body.length > length) {
    throw new DecodeError('trailing-bytes', `${frame.body.length - length} after the fields`)
  }
  return frame.body.subarray(0, length)
}
