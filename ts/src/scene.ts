/**
 * What a change says: the entities of the document or the scene, and what happened to them
 * (docs/protocol.md, Changes and Entities), as the Rust crate's `scene`.
 *
 * @module
 */

import { DecodeError } from './error.js'
import type { EntityId, Handle, Version } from './ids.js'
import {
  Fields,
  type Read,
  array,
  entityId,
  handle,
  number,
  parseJson,
  record,
  string,
  version,
} from './json.js'

/** Where an entity is: a 4 × 4 matrix of `f64`, in 16 numbers, column by column. */
export type Transform = readonly number[]

/** An entity's data, as handles by name, such as `mesh`. The names are its kind's. */
export type Data = Readonly<Record<string, Handle>>

/** How an entity looks. The renderer clamps a value past 0 to 1. */
export interface Material {
  /** Red, green and blue in sRGB, from 0 to 1. */
  readonly color: readonly [number, number, number]
  /** From 0, transparent, to 1, opaque. */
  readonly opacity: number
}

/** An entity of the document. */
export interface Entity {
  readonly id: EntityId
  /** What it is, such as `mesh`: any text. A client passes over the kinds it doesn't know. */
  readonly kind: string
  readonly transform: Transform
  readonly material: Material
  readonly data: Data
}

/** What happened to one entity. Its `op` names it, and a reader refuses one it doesn't know. */
export type Operation =
  | { readonly op: 'entity-added'; readonly entity: Entity }
  | { readonly op: 'entity-removed'; readonly id: EntityId }
  | { readonly op: 'transform-changed'; readonly id: EntityId; readonly transform: Transform }
  | { readonly op: 'material-changed'; readonly id: EntityId; readonly material: Material }
  | { readonly op: 'data-changed'; readonly id: EntityId; readonly data: Data }

/** What one command did to a topic, at the version it made. */
export interface Change {
  /** The version the command made. */
  readonly version: Version
  /** The session that sent the command. */
  readonly session: string
  /** The command's id, which flows into its jobs, changes and data. */
  readonly command: string
  /** What happened to the entities, in order. */
  readonly operations: readonly Operation[]
}

const transform: Read<Transform> = array(number, 16)
const data: Read<Data> = record(handle)

const material: Read<Material> = (value, at) => {
  const fields = new Fields(value, at)
  return {
    color: fields.required('color', array(number, 3)) as Material['color'],
    opacity: fields.required('opacity', number),
  }
}

/** Reads an entity. */
export const readEntity: Read<Entity> = (value, at) => {
  const fields = new Fields(value, at)
  return {
    id: fields.required('id', entityId),
    kind: fields.required('kind', string),
    transform: fields.required('transform', transform),
    material: fields.required('material', material),
    data: fields.required('data', data),
  }
}

const operation: Read<Operation> = (value, at) => {
  const fields = new Fields(value, at)
  const op = fields.required('op', string)
  switch (op) {
    case 'entity-added':
      return { op, entity: fields.required('entity', readEntity) }
    case 'entity-removed':
      return { op, id: fields.required('id', entityId) }
    case 'transform-changed':
      return {
        op,
        id: fields.required('id', entityId),
        transform: fields.required('transform', transform),
      }
    case 'material-changed':
      return {
        op,
        id: fields.required('id', entityId),
        material: fields.required('material', material),
      }
    case 'data-changed':
      return { op, id: fields.required('id', entityId), data: fields.required('data', data) }
    default:
      throw new DecodeError('invalid-message', `${at}.op: \`${op}\` isn't an op this reader knows`)
  }
}

/** Reads a change. */
export const readChange: Read<Change> = (value, at) => {
  const fields = new Fields(value, at)
  return {
    version: fields.required('version', version),
    session: fields.required('session', string),
    command: fields.required('command', string),
    operations: fields.required('operations', array(operation)),
  }
}

/** Reads a change from its JSON: text, or its bytes. */
export function decodeChange(input: string | Uint8Array): Change {
  return readChange(parseJson(input), 'change')
}
