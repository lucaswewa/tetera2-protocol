// Meshes' frames' own tests, as the Rust crate's `mesh::tests`, but for a cluster's contents,
// which only the Rust crate decodes.

import { describe, expect, it } from 'vitest'
import {
  type Cluster,
  type ClusterBox,
  type Mesh,
  type Point,
  decodeCluster,
  decodeFrame,
  decodeMesh,
  encodeCluster,
  encodeFrame,
  encodeMesh,
  parseHandle,
} from '../src/index.js'
import { refusal } from './refusal.js'

const A = parseHandle('aa'.repeat(32))

function listed(x: number): ClusterBox {
  return { handle: A, min: [x, 0, 0], max: [x + 1, 1, 1] }
}

const MESH: Mesh = {
  levels: [
    { error: 0, clusters: [listed(0), listed(1)] },
    { error: 0.25, clusters: [listed(0)] },
  ],
}

const text = (value: string) => new TextEncoder().encode(value)
const CLUSTER: Cluster = {
  vertices: { count: 3, encoding: text('vertices') },
  triangles: { count: 1, encoding: text('triangle') },
}

/** `bytes` in the minor `minor`, with `extra` appended to their meta, and their body changed. */
function reframed(
  bytes: Uint8Array,
  minor: number,
  extra: number[],
  body: (body: Uint8Array) => Uint8Array,
): Uint8Array {
  const frame = decodeFrame(bytes)
  const meta = new Uint8Array([...frame.meta, ...extra])
  return encodeFrame({ ...frame, minor, meta, body: body(frame.body) })
}

describe("meshes' frames", () => {
  it('survive encoding', () => {
    expect(decodeMesh(encodeMesh(MESH))).toEqual(MESH)
    expect(decodeCluster(encodeCluster(CLUSTER))).toEqual(CLUSTER)
  })

  it("skip a newer minor's additions, and refuse them in their own", () => {
    const added = (body: Uint8Array) => new Uint8Array([...body, 0x5a, 0x5a, 0x5a])
    const cut = (body: Uint8Array) => body.subarray(0, body.length - 1)
    const same = (body: Uint8Array) => body
    const [mesh, cluster] = [encodeMesh(MESH), encodeCluster(CLUSTER)]
    const fields = new Array<number>(8).fill(0x5a)
    for (const body of [added, same]) {
      expect(decodeMesh(reframed(mesh, 1, fields, body))).toEqual(MESH)
      expect(decodeCluster(reframed(cluster, 1, fields, body))).toEqual(CLUSTER)
    }
    expect(refusal(() => decodeMesh(reframed(mesh, 0, [], added)))).toBe('trailing-bytes')
    expect(refusal(() => decodeCluster(reframed(cluster, 0, [], added)))).toBe('trailing-bytes')
    expect(refusal(() => decodeMesh(reframed(mesh, 1, fields, cut)))).toBe('truncated')
    expect(refusal(() => decodeCluster(reframed(cluster, 1, fields, cut)))).toBe('truncated')
  })

  it('refuse to write what they would refuse to read', () => {
    const refused = (levels: Mesh['levels']) => refusal(() => encodeMesh({ levels }))
    expect(refused([])).toBe('out-of-range')
    expect(refused([{ error: 0, clusters: [] }])).toBe('out-of-range')
    // Errors are checked as f32s: 10^-46 is 0.
    const errors = [[0.5], [-0], [NaN], [0, 0], [0, 2, 1], [0, Infinity], [0, NaN], [0, 1e-46]]
    for (const levels of errors) {
      const level = (error: number) => ({ error, clusters: [listed(0)] })
      expect(refused(levels.map(level)), String(levels)).toBe('out-of-range')
    }
    // So are boxes: 10^39 is past an f32.
    const boxes: [Point, Point][] = [
      [
        [0, 0, 2],
        [1, 1, 1],
      ],
      [
        [-Infinity, 0, 0],
        [1, 1, 1],
      ],
      [
        [0, 0, 0],
        [1, NaN, 1],
      ],
      [
        [0, 0, 0],
        [1, 1, 1e39],
      ],
    ]
    for (const [min, max] of boxes) {
      expect(refused([{ error: 0, clusters: [{ handle: A, min, max }] }])).toBe('out-of-range')
    }
    // A cluster's counts are from 1 to 65,536.
    const counted = (vertices: number, triangles: number): Cluster => ({
      vertices: { ...CLUSTER.vertices, count: vertices },
      triangles: { ...CLUSTER.triangles, count: triangles },
    })
    const counts: [number, number][] = [
      [0, 1],
      [65537, 1],
      [3, 0],
      [3, 65537],
      [1.5, 1],
    ]
    for (const [vertices, triangles] of counts) {
      expect(refusal(() => encodeCluster(counted(vertices, triangles)))).toBe('out-of-range')
    }
    expect(decodeCluster(encodeCluster(counted(65536, 65536)))).toEqual(counted(65536, 65536))
  })

  it('write their numbers as f32s', () => {
    const levels: Mesh['levels'] = [{ error: 0, clusters: [{ ...listed(0), min: [0.1, 0, 0] }] }]
    const read = decodeMesh(encodeMesh({ levels }))
    expect(read.levels[0]?.clusters[0]?.min[0]).toBe(Math.fround(0.1))
  })
})
