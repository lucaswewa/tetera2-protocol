/**
 * The names every other message uses: {@link Handle}, {@link EntityId}, {@link Version} and
 * {@link JobId} (docs/protocol.md, Names), as the Rust crate's `Handle`, `EntityId`, `Version`
 * and `JobId`.
 *
 * @module
 */

import { DecodeError } from './error.js'
import { fromHex, toHex } from './hex.js'
import { Reader } from './read.js'

declare const handle: unique symbol
declare const entityId: unique symbol
declare const version: unique symbol
declare const jobId: unique symbol

/**
 * Data's name, the BLAKE3 hash of its bytes, as its text: 64 lowercase hex digits. Only
 * {@link parseHandle}, {@link handleFromHex} and {@link decodeHandle} make one.
 */
export type Handle = string & { readonly [handle]: true }

/** An entity of the document, from 0 to 2^53 − 1. The core gives entities their ids. */
export type EntityId = number & { readonly [entityId]: true }

/**
 * The document's version, from 0 to 2^53 − 1, which only goes up: every change, query result and
 * acknowledgement carries one.
 */
export type Version = number & { readonly [version]: true }

/**
 * A job, from 0 to 2^53 − 1: long work that a command started, such as an import. The core gives
 * jobs their ids. Only JSON carries one: it has no binary form.
 */
export type JobId = number & { readonly [jobId]: true }

/** A handle's length in bytes. */
export const HANDLE_LENGTH = 32

/** The largest id or version, 2^53 − 1: the largest integer a number holds exactly. */
export const MAX_SAFE = Number.MAX_SAFE_INTEGER

const HANDLE_TEXT = /^[0-9a-f]{64}$/

/** Reads a handle's text: 64 lowercase hex digits, and nothing else. */
export function parseHandle(text: string): Handle {
  if (!HANDLE_TEXT.test(text)) {
    throw new DecodeError('invalid-handle', 'not 64 lowercase hex digits')
  }
  return text as Handle
}

/**
 * Reads a handle's text from its bytes, such as a URL's path before it is decoded: 64 lowercase
 * hex digits, and nothing else.
 */
export function handleFromHex(digits: Uint8Array): Handle {
  if (digits.length !== HANDLE_LENGTH * 2) {
    throw new DecodeError('invalid-handle', 'not 64 lowercase hex digits')
  }
  // One character a byte, so a byte past ASCII is no digit, and no decoder drops a BOM.
  return parseHandle(String.fromCharCode(...digits))
}

/** Reads a handle in binary from all of `bytes`: exactly 32 of them. */
export function decodeHandle(bytes: Uint8Array): Handle {
  const reader = new Reader(bytes)
  const handle = toHex(reader.take(HANDLE_LENGTH))
  reader.finish()
  return handle as Handle
}

/** A handle's 32 bytes. */
export function handleBytes(handle: Handle): Uint8Array {
  return fromHex(handle)
}

/** `value`, if it is an integer from 0 to 2^53 − 1. */
function safe(value: number | bigint): number {
  const inRange =
    typeof value === 'bigint'
      ? value >= 0n && value <= BigInt(MAX_SAFE)
      : Number.isSafeInteger(value) && value >= 0
  if (!inRange) throw new DecodeError('out-of-range', `${value} isn't from 0 to 2^53 − 1`)
  // + 0, so -0, which JSON can hold, is 0.
  return Number(value) + 0
}

/** Reads a little-endian `u64` from all of `bytes`, at most 2^53 − 1. */
function decodeSafe(bytes: Uint8Array): number {
  const reader = new Reader(bytes)
  const value = safe(reader.u64())
  reader.finish()
  return value
}

/** The 8 bytes of `value` in binary. */
function encodeSafe(value: number): Uint8Array {
  const bytes = new Uint8Array(8)
  new DataView(bytes.buffer).setBigUint64(0, BigInt(safe(value)), true)
  return bytes
}

/** `value` as an id, if it is an integer from 0 to 2^53 − 1. */
export function toEntityId(value: number | bigint): EntityId {
  return safe(value) as EntityId
}

/** Reads an id in binary from all of `bytes`: exactly 8 of them. */
export function decodeEntityId(bytes: Uint8Array): EntityId {
  return decodeSafe(bytes) as EntityId
}

/** An id's 8 bytes in binary. */
export function encodeEntityId(id: EntityId): Uint8Array {
  return encodeSafe(id)
}

/** `value` as a version, if it is an integer from 0 to 2^53 − 1. */
export function toVersion(value: number | bigint): Version {
  return safe(value) as Version
}

/** Reads a version in binary from all of `bytes`: exactly 8 of them. */
export function decodeVersion(bytes: Uint8Array): Version {
  return decodeSafe(bytes) as Version
}

/** A version's 8 bytes in binary. */
export function encodeVersion(version: Version): Uint8Array {
  return encodeSafe(version)
}

/** `value` as a job's id, if it is an integer from 0 to 2^53 − 1. */
export function toJobId(value: number | bigint): JobId {
  return safe(value) as JobId
}

/** The version after `version`; `undefined` after the last. */
export function nextVersion(version: Version): Version | undefined {
  return version < MAX_SAFE ? ((version + 1) as Version) : undefined
}
