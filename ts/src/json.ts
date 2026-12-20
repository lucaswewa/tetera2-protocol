// Reading JSON messages: the text, then each field, checked (docs/protocol.md, JSON). A reader
// builds its value from the fields it knows, so a field it doesn't is passed over.

import { DecodeError } from './error.js'
import {
  type EntityId,
  type Handle,
  type JobId,
  type Version,
  parseHandle,
  toEntityId,
  toJobId,
  toVersion,
} from './ids.js'

// `fatal`, to refuse what isn't UTF-8 as Rust's `str::from_utf8` does. `ignoreBOM`, to keep a
// leading U+FEFF, which JSON.parse then refuses as Rust does, where TextDecoder would drop it.
const utf8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true })

/** Reads the value at `at` as a `T`, or refuses it. */
export type Read<T> = (value: unknown, at: string) => T

/** The JSON value of `input`: text, or its bytes in UTF-8. */
export function parseJson(input: string | Uint8Array): unknown {
  let text: string
  try {
    text = typeof input === 'string' ? input : utf8.decode(input)
  } catch {
    throw new DecodeError('invalid-json', 'not UTF-8')
  }
  try {
    return JSON.parse(text)
  } catch (error) {
    throw new DecodeError('invalid-json', error instanceof Error ? error.message : 'not JSON')
  }
}

/** The refusal of the value at `at`, which isn't `expected`. */
export function invalid(at: string, expected: string): DecodeError {
  return new DecodeError('invalid-message', `${at} isn't ${expected}`)
}

/** A JSON object's fields, read by name. */
export class Fields {
  readonly #fields: Record<string, unknown>
  readonly #at: string

  constructor(value: unknown, at: string) {
    if (typeof value !== 'object' || value === null || Array.isArray(value)) {
      throw invalid(at, 'an object')
    }
    this.#fields = value as Record<string, unknown>
    this.#at = at
  }

  /** The field `name`, which must be there. */
  required<T>(name: string, read: Read<T>): T {
    const at = `${this.#at}.${name}`
    if (!Object.hasOwn(this.#fields, name)) throw invalid(at, 'there')
    return read(this.#fields[name], at)
  }

  /** The field `name`; `undefined` if it's absent or `null`. */
  optional<T>(name: string, read: Read<T>): T | undefined {
    const value = Object.hasOwn(this.#fields, name) ? this.#fields[name] : undefined
    return value === undefined || value === null ? undefined : read(value, `${this.#at}.${name}`)
  }
}

export const string: Read<string> = (value, at) => {
  if (typeof value !== 'string') throw invalid(at, 'a text')
  return value
}

/** A number. JSON.parse makes one past an `f64` infinite, where serde_json refuses its text. */
export const number: Read<number> = (value, at) => {
  if (typeof value !== 'number') throw invalid(at, 'a number')
  if (!Number.isFinite(value)) throw new DecodeError('invalid-json', `${at} is past an f64`)
  return value
}

/** An array of `read`'s values, of exactly `length` if it's given. */
export function array<T>(read: Read<T>, length?: number): Read<readonly T[]> {
  return (value, at) => {
    if (!Array.isArray(value) || (length !== undefined && value.length !== length)) {
      throw invalid(at, length === undefined ? 'an array' : `an array of ${length}`)
    }
    return value.map((item: unknown, index) => read(item, `${at}[${index}]`))
  }
}

/** An object of `read`'s values, by any names: `__proto__` is a name like another. */
export function record<T>(read: Read<T>): Read<Readonly<Record<string, T>>> {
  return (value, at) => {
    new Fields(value, at)
    const entries = Object.entries(value as Record<string, unknown>)
    return Object.fromEntries(entries.map(([name, item]) => [name, read(item, `${at}.${name}`)]))
  }
}

/** One of `choices`. */
export function oneOf<const T extends string>(...choices: T[]): Read<T> {
  return (value, at) => {
    if (!(choices as unknown[]).includes(value)) throw invalid(at, `one of ${choices.join(', ')}`)
    return value as T
  }
}

/** `to` of the number at `at`, refused as the message's error, not `to`'s. */
function named<T>(to: (value: number) => T, expected: string): Read<T> {
  return (value, at) => {
    const n = number(value, at)
    try {
      return to(n)
    } catch (error) {
      if (error instanceof DecodeError) throw invalid(at, expected)
      throw error
    }
  }
}

export const version: Read<Version> = named(toVersion, 'a version')
export const entityId: Read<EntityId> = named(toEntityId, 'an entity id')
export const jobId: Read<JobId> = named(toJobId, 'a job id')

export const handle: Read<Handle> = (value, at) => {
  try {
    return parseHandle(string(value, at))
  } catch (error) {
    if (error instanceof DecodeError && error.code === 'invalid-handle')
      throw invalid(at, 'a handle')
    throw error
  }
}
