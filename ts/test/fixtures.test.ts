// The fixtures' harness: every fixture under `fixtures/` decodes as its description says
// (fixtures/README.md). The Rust crate's harness, `crates/tetera2-protocol/tests/fixtures.rs`,
// reads the same files by the same rules.

import { readdirSync, readFileSync } from 'node:fs'
import { join, relative, sep } from 'node:path'
import { fileURLToPath } from 'node:url'
import { isDeepStrictEqual } from 'node:util'
import { describe, expect, it } from 'vitest'
import {
  DecodeError,
  type Encoded,
  decodeCancel,
  decodeCluster,
  decodeChange,
  decodeClientMessage,
  decodeServerMessage,
  decodeSnapshot,
  decodeEntityId,
  decodeFrame,
  decodeHandle,
  decodeMesh,
  decodeRequest,
  decodeResponse,
  decodeVersion,
  handleFromHex,
} from '../src/index.js'
import { toHex } from '../src/hex.js'

/**
 * The decoder for each message a fixture can name, its result as the descriptions write it: bytes
 * as lowercase hex. A message missing here fails its fixtures.
 */
const decoders = new Map<string, (bytes: Uint8Array) => unknown>([
  [
    'frame',
    (bytes) => {
      const frame = decodeFrame(bytes)
      return { ...frame, meta: toHex(frame.meta), body: toHex(frame.body) }
    },
  ],
  ['handle', decodeHandle],
  ['handle-text', handleFromHex],
  ['entity-id', decodeEntityId],
  ['version', decodeVersion],
  ['request', decodeRequest],
  ['cancel', decodeCancel],
  [
    'response',
    (bytes) => {
      const response = decodeResponse(bytes)
      return { ...response, content: toHex(response.content) }
    },
  ],
  ['mesh', decodeMesh],
  [
    'cluster',
    (bytes) => {
      const cluster = decodeCluster(bytes)
      const hex = (encoded: Encoded) => ({ ...encoded, encoding: toHex(encoded.encoding) })
      return { vertices: hex(cluster.vertices), triangles: hex(cluster.triangles) }
    },
  ],
  ['client-message', decodeClientMessage],
  ['server-message', decodeServerMessage],
  ['change', decodeChange],
  ['snapshot', decodeSnapshot],
])

/** What a fixture's bytes must do: decode to `value`, or be refused with the code `error`. */
type Expected = { value: unknown } | { error: string }

interface Fixture {
  /** Its path under `fixtures/`, without the extension. */
  name: string
  message: string
  expected: Expected
  bytes: Uint8Array
}

/** Whether `bytes` do what `fixture` expects of its own: `undefined` if so, else why not. */
function check(fixture: Fixture, bytes: Uint8Array): string | undefined {
  const decode = decoders.get(fixture.message)
  if (decode === undefined) return `no decoder for the message \`${fixture.message}\``
  const expected = fixture.expected
  let value: unknown
  try {
    value = decode(bytes)
  } catch (error) {
    if (!(error instanceof DecodeError)) throw error
    if (!('error' in expected)) return `refused: ${error.message}`
    if (error.code === expected.error) return undefined
    return `refused as \`${error.code}\` (${error.message}), not \`${expected.error}\``
  }
  if ('error' in expected) {
    return `decoded to ${JSON.stringify(value)}, not refused as \`${expected.error}\``
  }
  if (isDeepStrictEqual(value, expected.value)) return undefined
  return `decoded to ${JSON.stringify(value)}, not ${JSON.stringify(expected.value)}`
}

const root = fileURLToPath(new URL('../../fixtures/', import.meta.url))

/** Every fixture, by name, and the problems that make a file under `fixtures/` no fixture. */
function fixtures(): { fixtures: Fixture[]; problems: string[] } {
  const names = readdirSync(root, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => relative(root, join(entry.parentPath, entry.name)).split(sep).join('/'))
  const fixtures: Fixture[] = []
  const problems: string[] = []
  for (const name of names) {
    if (name === 'README.md' || name.endsWith('/README.md')) continue
    if (name.endsWith('.json')) {
      const stem = name.slice(0, -'.json'.length)
      if (!names.includes(`${stem}.bin`)) {
        problems.push(`${name}: no ${stem}.bin`)
        continue
      }
      try {
        fixtures.push(load(stem))
      } catch (problem) {
        problems.push(`${name}: ${problem instanceof Error ? problem.message : String(problem)}`)
      }
    } else if (name.endsWith('.bin')) {
      const stem = name.slice(0, -'.bin'.length)
      if (!names.includes(`${stem}.json`)) problems.push(`${name}: no ${stem}.json`)
    } else {
      problems.push(`${name}: neither a fixture's .bin or .json, nor a README.md`)
    }
  }
  fixtures.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0))
  return { fixtures, problems }
}

/** The fixture `name`, from its two files. */
function load(name: string): Fixture {
  const bytes = new Uint8Array(readFileSync(join(root, `${name}.bin`)))
  const description: unknown = JSON.parse(readFileSync(join(root, `${name}.json`), 'utf8'))
  if (typeof description !== 'object' || description === null || Array.isArray(description)) {
    throw new Error('not a JSON object')
  }
  const fields = description as Record<string, unknown>
  const message = string(fields, 'message')
  string(fields, 'about')
  const { value, error } = fields
  let expected: Expected
  if (value !== undefined && error === undefined) {
    expected = { value }
  } else if (value === undefined && error !== undefined) {
    if (typeof error !== 'string') throw new Error("`error` isn't a string")
    expected = { error }
  } else {
    throw new Error(
      value === undefined ? 'neither `value` nor `error`' : 'both `value` and `error`',
    )
  }
  const field = Object.keys(fields).find((field) => !FIELDS.includes(field))
  if (field !== undefined) throw new Error(`the field \`${field}\` isn't a description's`)
  return { name, message, expected, bytes }
}

/** A description's fields: fixtures/README.md. */
const FIELDS = ['message', 'about', 'value', 'error']

/** The string `field` of a description. */
function string(fields: Record<string, unknown>, field: string): string {
  const text = fields[field]
  if (typeof text === 'string') return text
  throw new Error(text === undefined ? `no \`${field}\`` : `\`${field}\` isn't a string`)
}

const { fixtures: all, problems } = fixtures()

describe('the fixtures', () => {
  it('are every file, but the README files', () => {
    expect(problems).toEqual([])
    expect(all.length).toBeGreaterThan(0)
  })

  it.each(all)('$name does what its description says', (fixture) => {
    expect(check(fixture, fixture.bytes)).toBeUndefined()
  })

  it.each(all.filter((fixture) => 'value' in fixture.expected))(
    'every byte of $name counts',
    (fixture) => {
      const passing: number[] = []
      for (let at = 0; at < fixture.bytes.length; at++) {
        const changed = fixture.bytes.slice()
        changed[at] = changed[at]! ^ 0xff
        if (check(fixture, changed) === undefined) passing.push(at)
      }
      expect(passing, 'the bytes that, changed, still pass').toEqual([])
    },
  )
})
