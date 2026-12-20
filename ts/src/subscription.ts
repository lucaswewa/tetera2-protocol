/**
 * The subscription's messages: how a client follows the document or the scene
 * (docs/protocol.md, The subscription), as the Rust crate's `subscription`.
 *
 * @module
 */

import { DecodeError } from './error.js'
import type { Handle, Version } from './ids.js'
import { Fields, type Read, array, handle, oneOf, parseJson, string, version } from './json.js'
import { type Change, type Entity, type Job, readChange, readEntity, readJob } from './scene.js'

/** The protocol's version this package speaks: its release's major and minor. */
export const PROTOCOL = '0.1'

/** What a client follows: the document, for the UI's stores, or the scene, for the renderer. */
export type Topic = 'doc' | 'scene'

/** What a client sends: one `subscribe`. */
export interface ClientMessage {
  readonly type: 'subscribe'
  readonly topic: Topic
  /** The last version the client applied; absent for a client with nothing yet. */
  readonly since?: Version
  /** The protocol's version the client speaks, such as {@link PROTOCOL}. */
  readonly protocol: string
}

/** What the core sends a subscribed client. */
export type ServerMessage =
  /** The topic at `version`, as content: a {@link Snapshot}. The changes after it follow. */
  | { readonly type: 'snapshot'; readonly version: Version; readonly handle: Handle }
  /** A batch of changes, in version order; empty if the client is up to date. */
  | { readonly type: 'changes'; readonly changes: readonly Change[] }
  /** The client fell behind: the core closes the socket, and the client subscribes again. */
  | { readonly type: 'resync' }
  /** The core refused the subscription, and closes the socket. */
  | {
      readonly type: 'error'
      /** One of {@link ERROR_CODES}, or another a newer core sends. */
      readonly code: string
      readonly message: string
      /** With `unsupported-protocol`: the protocol's versions the core speaks. */
      readonly supported?: readonly string[]
    }

/** The codes of an `error`. */
export const ERROR_CODES = {
  /** The core doesn't speak the client's `protocol`. */
  unsupportedProtocol: 'unsupported-protocol',
  /** The client sent what isn't a `subscribe`, or a second one. */
  invalidMessage: 'invalid-message',
} as const

/** A topic's entities at a version: the content a `snapshot`'s handle names. */
export interface Snapshot {
  readonly topic: Topic
  readonly version: Version
  readonly entities: readonly Entity[]
  /**
   * The jobs not finished at its version: `pending` or `running`. Absent, or empty, when there
   * are none. Since 0.1.1: a 0.1.0 reader passes over it.
   */
  readonly jobs?: readonly Job[]
}

const topic: Read<Topic> = oneOf('doc', 'scene')

/** The refusal of a `type` this reader doesn't know. */
function unknownType(type: string): DecodeError {
  return new DecodeError('invalid-message', `message.type: \`${type}\` isn't one this reader knows`)
}

/** Reads what a client sends, from its JSON: text, or its bytes. */
export function decodeClientMessage(input: string | Uint8Array): ClientMessage {
  const fields = new Fields(parseJson(input), 'message')
  const type = fields.required('type', string)
  if (type !== 'subscribe') throw unknownType(type)
  const since = fields.optional('since', version)
  return {
    type,
    topic: fields.required('topic', topic),
    ...(since === undefined ? {} : { since }),
    protocol: fields.required('protocol', string),
  }
}

/** What a client sends, as JSON text. */
export function encodeClientMessage(message: ClientMessage): string {
  return JSON.stringify(message)
}

/** Reads what the core sends, from its JSON: text, or its bytes. */
export function decodeServerMessage(input: string | Uint8Array): ServerMessage {
  const fields = new Fields(parseJson(input), 'message')
  const type = fields.required('type', string)
  switch (type) {
    case 'snapshot':
      return {
        type,
        version: fields.required('version', version),
        handle: fields.required('handle', handle),
      }
    case 'changes':
      return { type, changes: fields.required('changes', array(readChange)) }
    case 'resync':
      return { type }
    case 'error': {
      const supported = fields.optional('supported', array(string))
      return {
        type,
        code: fields.required('code', string),
        message: fields.required('message', string),
        ...(supported === undefined ? {} : { supported }),
      }
    }
    default:
      throw unknownType(type)
  }
}

/** Reads a snapshot's content, from its JSON: text, or its bytes. */
export function decodeSnapshot(input: string | Uint8Array): Snapshot {
  const fields = new Fields(parseJson(input), 'snapshot')
  const snapshot = {
    topic: fields.required('topic', topic),
    version: fields.required('version', version),
    entities: fields.required('entities', array(readEntity)),
  }
  const jobs = fields.optional('jobs', array(readJob))
  return jobs === undefined ? snapshot : { ...snapshot, jobs }
}
