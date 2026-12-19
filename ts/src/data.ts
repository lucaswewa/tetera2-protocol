/**
 * The data socket's frames: how a client asks for content, cancels it, and gets it back
 * (docs/protocol.md, The data socket), as the Rust crate's `data`.
 *
 * The data socket's client is the renderer's, in Rust (tetera2's ADR-0002, decision 9). This
 * package reads and writes its frames, for the fixtures and for tools, but keeps no account of the
 * requests in flight: the Rust crate's `data::Requests` does.
 *
 * @module
 */

import { DecodeError } from './error.js'
import { type Frame, decodeFrame, encodeFrame } from './frame.js'
import { HANDLE_LENGTH, type Handle, decodeHandle, handleBytes } from './ids.js'
import { Reader } from './read.js'

/** The data socket's kinds of frame. */
export const DATA_KINDS = { request: 1, cancel: 2, response: 3 } as const

/** The major of each of the data socket's kinds. */
const MAJOR = 1
/** The minor this package writes, and reads in full. */
const MINOR = 0

/** A client asks for the content a handle names. */
export interface Request {
  /** The client's id for it, a `u32` that none of its requests in flight has. */
  readonly id: number
  /** A `u32`: higher is sooner. */
  readonly priority: number
  /** The content's handle. */
  readonly handle: Handle
}

/** A client no longer wants a request. */
export interface Cancel {
  /** The request's id. */
  readonly id: number
}

/**
 * How the core answered a request. `not-found` is also the answer for content the session may not
 * read: the two look the same.
 */
export type Status = 'ok' | 'not-found' | 'cancelled' | 'failed'

/** The core's answer to a request. */
export interface Response {
  /** The request's id. */
  readonly id: number
  /** How the core answered. */
  readonly status: Status
  /** The request's handle. */
  readonly handle: Handle
  /** With `ok`, the content, a view of the frame's bytes; empty otherwise. */
  readonly content: Uint8Array
}

/** Each status, at its code less 1: 0 is never a status. */
const STATUSES: readonly Status[] = ['ok', 'not-found', 'cancelled', 'failed']

/**
 * A reader of the meta's first `length` bytes, the fields of a frame of `kind`, checked as
 * docs/protocol.md says, in its order: the kind, the major, then the meta's length and padding.
 */
function fields(frame: Frame, kind: number, length: number): Reader {
  if (frame.kind !== kind) throw new DecodeError('unknown-kind', `kind ${frame.kind}`)
  if (frame.major !== MAJOR) {
    throw new DecodeError('unknown-version', `major ${frame.major} of kind ${kind}`)
  }
  // A newer minor appends fields after this one's and their padding, so its meta is longer.
  const padded = Math.ceil(length / 8) * 8
  const least = frame.minor === MINOR ? padded : padded + 8
  if (frame.meta.length < least) {
    throw new DecodeError('truncated', `${least} bytes of meta needed, ${frame.meta.length} given`)
  }
  // A newer minor's fields are skipped; in this minor, the meta is exactly its fields.
  if (frame.minor === MINOR) {
    if (frame.meta.length > padded) {
      throw new DecodeError('trailing-bytes', `${frame.meta.length - padded} after the fields`)
    }
    const set = frame.meta.subarray(length).find((byte) => byte !== 0)
    if (set !== undefined) throw new DecodeError('unknown-value', `${set} in the padding`)
  }
  return new Reader(frame.meta.subarray(0, length))
}

/** Refuses a body where `frame`'s kind has none. */
function bodiless(frame: Frame): void {
  if (frame.body.length !== 0) {
    throw new DecodeError('trailing-bytes', `${frame.body.length} after the message`)
  }
}

/** `value`, if it is a `u32`. */
function u32(field: string, value: number): number {
  if (!Number.isInteger(value) || value < 0 || value > 0xffffffff) {
    throw new DecodeError('out-of-range', `the ${field}, ${value}`)
  }
  return value
}

/** A frame of `kind` in this package's major and minor, its meta's fields `u32`s then a handle. */
function encode(kind: number, words: number[], handle?: Handle, body?: Uint8Array): Uint8Array {
  const length = words.length * 4 + (handle === undefined ? 0 : HANDLE_LENGTH)
  const meta = new Uint8Array(Math.ceil(length / 8) * 8)
  const view = new DataView(meta.buffer)
  words.forEach((word, at) => {
    view.setUint32(at * 4, word, true)
  })
  if (handle !== undefined) meta.set(handleBytes(handle), words.length * 4)
  return encodeFrame({ kind, major: MAJOR, minor: MINOR, meta, body: body ?? new Uint8Array() })
}

/** Reads a request from all of `bytes`. */
export function decodeRequest(bytes: Uint8Array): Request {
  const frame = decodeFrame(bytes)
  const reader = fields(frame, DATA_KINDS.request, 40)
  const request = {
    id: reader.u32(),
    priority: reader.u32(),
    handle: decodeHandle(reader.take(HANDLE_LENGTH)),
  }
  bodiless(frame)
  return request
}

/** The request's frame. Refuses, as `out-of-range`, an id or a priority that isn't a `u32`. */
export function encodeRequest(request: Request): Uint8Array {
  const words = [u32('id', request.id), u32('priority', request.priority)]
  return encode(DATA_KINDS.request, words, request.handle)
}

/** Reads a cancellation from all of `bytes`. */
export function decodeCancel(bytes: Uint8Array): Cancel {
  const frame = decodeFrame(bytes)
  const cancel = { id: fields(frame, DATA_KINDS.cancel, 4).u32() }
  bodiless(frame)
  return cancel
}

/** The cancellation's frame. Refuses, as `out-of-range`, an id that isn't a `u32`. */
export function encodeCancel(cancel: Cancel): Uint8Array {
  return encode(DATA_KINDS.cancel, [u32('id', cancel.id)])
}

/** Reads a response from all of `bytes`. Its content is a view of them. */
export function decodeResponse(bytes: Uint8Array): Response {
  const frame = decodeFrame(bytes)
  const reader = fields(frame, DATA_KINDS.response, 40)
  const id = reader.u32()
  const code = reader.u32()
  const status = STATUSES[code - 1]
  if (status === undefined) throw new DecodeError('unknown-value', `${code} in the status`)
  const handle = decodeHandle(reader.take(HANDLE_LENGTH))
  if (status !== 'ok') bodiless(frame)
  return { id, status, handle, content: frame.body }
}

/**
 * The response's frame. Refuses, as {@link decodeResponse} would its bytes, content with a status
 * other than `ok`; as `unknown-value` a status that isn't one; and as `out-of-range` an id that
 * isn't a `u32`, or content past 4 GiB − 1.
 */
export function encodeResponse(response: Response): Uint8Array {
  const { id, status, handle, content } = response
  const code = STATUSES.indexOf(status) + 1
  if (code === 0) throw new DecodeError('unknown-value', `${String(status)} in the status`)
  if (status !== 'ok' && content.length !== 0) {
    throw new DecodeError('trailing-bytes', `${content.length} after the message`)
  }
  return encode(DATA_KINDS.response, [u32('id', id), code], handle, content)
}
