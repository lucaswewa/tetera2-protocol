// The subscription's and the changes' own tests, as the Rust crate's `subscription::tests` and
// `scene::tests`.

import { readFileSync } from 'node:fs'
import { describe, expect, it } from 'vitest'
import {
  type Change,
  type ClientMessage,
  PROTOCOL,
  decodeChange,
  decodeClientMessage,
  decodeServerMessage,
  decodeSnapshot,
  encodeClientMessage,
  parseHandle,
  toEntityId,
  toVersion,
} from '../src/index.js'
import { refusal } from './refusal.js'

const HANDLE = parseHandle('ab'.repeat(32))
const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]

describe('the protocol', () => {
  it("is the release's major and minor", () => {
    // So that a release of another minor can't speak this one's protocol: the crate's own test
    // holds it to Cargo.toml.
    const { version } = JSON.parse(
      readFileSync(new URL('../package.json', import.meta.url), 'utf8'),
    ) as { version: string }
    expect(PROTOCOL).toBe(version.split('.').slice(0, 2).join('.'))
  })
})

describe('a subscribe', () => {
  it('survives encoding, with since and without', () => {
    const resuming: ClientMessage = {
      type: 'subscribe',
      topic: 'scene',
      since: toVersion(41),
      protocol: PROTOCOL,
    }
    const fresh: ClientMessage = { type: 'subscribe', topic: 'doc', protocol: PROTOCOL }
    for (const message of [resuming, fresh]) {
      expect(decodeClientMessage(encodeClientMessage(message))).toEqual(message)
    }
    expect(encodeClientMessage(fresh)).toBe('{"type":"subscribe","topic":"doc","protocol":"0.1"}')
  })

  it('is read from text as from its bytes', () => {
    const text = encodeClientMessage({ type: 'subscribe', topic: 'scene', protocol: PROTOCOL })
    expect(decodeClientMessage(text)).toEqual(decodeClientMessage(new TextEncoder().encode(text)))
  })

  it('is refused without its type, or with a type of the core', () => {
    expect(refusal(() => decodeClientMessage('{"topic":"scene","protocol":"0.1"}'))).toBe(
      'invalid-message',
    )
    expect(refusal(() => decodeClientMessage('{"type":"resync"}'))).toBe('invalid-message')
  })
})

describe('what the core sends', () => {
  it('passes over a null supported, as absent', () => {
    const error = '{"type":"error","code":"invalid-message","message":"m","supported":null}'
    expect(decodeServerMessage(error)).toEqual({
      type: 'error',
      code: 'invalid-message',
      message: 'm',
    })
  })

  it('reads a batch of changes in order, and a snapshot', () => {
    const changes: Change[] = [43, 45].map((version) => ({
      version: toVersion(version),
      session: 's1',
      command: `c${version}`,
      operations: [{ op: 'entity-removed', id: toEntityId(version) }],
    }))
    expect(decodeServerMessage(JSON.stringify({ type: 'changes', changes }))).toEqual({
      type: 'changes',
      changes,
    })
    const snapshot = { topic: 'scene', version: 52, entities: [] }
    expect(decodeSnapshot(JSON.stringify(snapshot))).toEqual(snapshot)
  })

  it('lists the jobs of a snapshot only when it says', () => {
    const without = { topic: 'doc', version: 50, entities: [] }
    expect(Object.keys(decodeSnapshot(JSON.stringify({ ...without, jobs: null })))).toEqual([
      'topic',
      'version',
      'entities',
    ])
    const running = { ...without, jobs: [{ id: 3, status: 'running' }] }
    expect(decodeSnapshot(JSON.stringify(running))).toEqual(running)
    const refused = JSON.stringify({ ...without, jobs: [{ id: -1, status: 'running' }] })
    expect(() => decodeSnapshot(refused)).toThrow('snapshot.jobs[0].id')
  })
})

describe('a change', () => {
  it('builds its value from the fields it knows', () => {
    const entity = {
      id: 7,
      kind: 'mesh',
      transform: IDENTITY,
      material: { color: [1, 0, 0], opacity: 1 },
      data: { mesh: HANDLE },
    }
    const change = decodeChange(
      JSON.stringify({
        version: 42,
        session: 's1',
        command: 'c1',
        operations: [{ op: 'entity-added', entity: { ...entity, extra: true } }],
        extra: [1, 2, 3],
      }),
    )
    expect(change).toEqual({
      version: 42,
      session: 's1',
      command: 'c1',
      operations: [{ op: 'entity-added', entity }],
    })
    expect(Object.keys(change.operations[0]!)).toEqual(['op', 'entity'])
  })

  it('says where its job is, and refuses a status it does not know', () => {
    const failed = {
      version: 43,
      session: 's1',
      command: 'c2',
      operations: [],
      job: { id: 3, status: 'error', reason: 'not a mesh' },
    }
    expect(decodeChange(JSON.stringify(failed))).toEqual(failed)
    const running = decodeChange(JSON.stringify({ ...failed, job: { id: 3, status: 'running' } }))
    expect(Object.keys(running.job!)).toEqual(['id', 'status'])
    const none = decodeChange(JSON.stringify({ ...failed, job: null }))
    expect(Object.keys(none)).toEqual(['version', 'session', 'command', 'operations'])
    const paused = JSON.stringify({ ...failed, job: { id: 3, status: 'paused' } })
    expect(() => decodeChange(paused)).toThrow('change.job.status')
    expect(refusal(() => decodeChange(paused))).toBe('invalid-message')
  })

  it('says where it was refused', () => {
    const text = JSON.stringify({
      version: 42,
      session: 's1',
      command: 'c1',
      operations: [{ op: 'transform-changed', id: 7, transform: [...IDENTITY.slice(1), 'x'] }],
    })
    expect(() => decodeChange(text)).toThrow('change.operations[0].transform[15]')
  })
})
