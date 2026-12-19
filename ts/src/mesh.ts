/**
 * Meshes: a mesh's levels of detail and their clusters, and each cluster's vertices and
 * triangles, encoded (docs/protocol.md, Meshes), as the Rust crate's `mesh`.
 *
 * The renderer, which draws the clusters, is in Rust (tetera2's ADR-0002, decision 9), and decodes
 * their encodings with the crate. This package reads and writes the frames, for the fixtures and
 * for tools, and splits a cluster's two encodings without decoding them.
 *
 * @module
 */

import { DecodeError } from './error.js'
import { bodyFields, decodeFrame, encodeFrame, kindFields } from './frame.js'
import { HANDLE_LENGTH, type Handle, decodeHandle, handleBytes } from './ids.js'
import { Reader } from './read.js'

/** Meshes' kinds of frame. */
export const MESH_KINDS = { mesh: 4, cluster: 5 } as const

/** The major of each of meshes' kinds. */
const MAJOR = 1
/** The minor this package writes, and reads in full. */
const MINOR = 0

/** The most vertices a cluster has, so that its indices fit a `u16`, and the most triangles. */
export const CLUSTER_MAX = 65536

/** A level's bytes in a mesh's body: its error and its count of clusters. */
const LEVEL_LENGTH = 8
/** A cluster's bytes in a mesh's body: its handle and its box. */
const CLUSTER_LENGTH = 56

/** A point: its x, y and z, each an `f32`. */
export type Point = readonly [number, number, number]

/** A mesh: its levels of detail, finest first. */
export interface Mesh {
  /**
   * At least one. Level 0 is the mesh as the core has it, and each after it the whole mesh again,
   * coarser.
   */
  readonly levels: readonly Level[]
}

/** A level of detail of a mesh: the whole mesh, in clusters. */
export interface Level {
  /**
   * How far its surface may be from level 0's, at most, in the mesh's units, an `f32`: 0 for
   * level 0, and for the others finite and greater than the error of the level before.
   */
  readonly error: number
  /** At least one. */
  readonly clusters: readonly ClusterBox[]
}

/** A cluster as its mesh lists it, so that the renderer culls it before it fetches it. */
export interface ClusterBox {
  /** Its cluster frame's handle. */
  readonly handle: Handle
  /** The least x, y and z of its vertices. */
  readonly min: Point
  /** The greatest: finite, and none less than `min`'s. */
  readonly max: Point
}

/** A cluster: its vertices and its triangles, each encoded, split from its frame. */
export interface Cluster {
  /** Its vertices: from 1 to {@link CLUSTER_MAX}, of 16 bytes each. */
  readonly vertices: Encoded
  /** Its triangles: from 1 to {@link CLUSTER_MAX}, three indices each. */
  readonly triangles: Encoded
}

/** How many of something a cluster has, and their encoding. */
export interface Encoded {
  /** How many. */
  readonly count: number
  /** Their encoding, a view of the frame's bytes. */
  readonly encoding: Uint8Array
}

/**
 * Refuses a level's error as docs/protocol.md says: 0, not −0, for level 0, so that a mesh has
 * one encoding; and for the others finite, and greater than the error `before`.
 */
function checkError(error: number, before: number | undefined): void {
  const allowed =
    before === undefined ? Object.is(error, 0) : Number.isFinite(error) && error > before
  if (!allowed) throw new DecodeError('out-of-range', `the error, ${error}`)
}

/** Refuses a box with a bound that isn't finite, or a min past its max. */
function checkBox(min: Point, max: Point): void {
  const axes: [number, number][] = [
    [min[0], max[0]],
    [min[1], max[1]],
    [min[2], max[2]],
  ]
  const allowed = axes.every(([a, b]) => Number.isFinite(a) && Number.isFinite(b) && a <= b)
  if (!allowed) throw new DecodeError('out-of-range', `the box, from ${min} to ${max}`)
}

/** Refuses a count of a cluster's vertices or triangles that isn't from 1 to 65,536. */
function checkCount(field: string, count: number): number {
  if (!Number.isInteger(count) || count < 1 || count > CLUSTER_MAX) {
    throw new DecodeError('out-of-range', `the ${field}, ${count}`)
  }
  return count
}

function point(reader: Reader): Point {
  return [reader.f32(), reader.f32(), reader.f32()]
}

function clusterBox(reader: Reader): ClusterBox {
  const handle = decodeHandle(reader.take(HANDLE_LENGTH))
  const min = point(reader)
  const max = point(reader)
  checkBox(min, max)
  return { handle, min, max }
}

/**
 * Reads a mesh from all of `bytes`, checking it in docs/protocol.md's order: its lengths, then its
 * levels, then their clusters.
 */
export function decodeMesh(bytes: Uint8Array): Mesh {
  const frame = decodeFrame(bytes)
  const count = kindFields(frame, MESH_KINDS.mesh, MAJOR, MINOR, 4).u32()
  if (count === 0) throw new DecodeError('out-of-range', 'no levels')
  // The levels' bytes, then from their counts, the clusters'. A sum past 2^53 isn't exact, but is
  // far past any body.
  const heads = new Reader(frame.body).take(count * LEVEL_LENGTH)
  const view = new DataView(heads.buffer, heads.byteOffset, heads.byteLength)
  let clusters = 0
  for (let at = 4; at < heads.length; at += LEVEL_LENGTH) clusters += view.getUint32(at, true)
  const reader = new Reader(bodyFields(frame, MINOR, heads.length + clusters * CLUSTER_LENGTH))
  const levels: { error: number; clusters: number }[] = []
  for (let level = 0; level < count; level++) {
    const error = reader.f32()
    checkError(error, levels.at(-1)?.error)
    const clusters = reader.u32()
    if (clusters === 0) throw new DecodeError('out-of-range', `no clusters in level ${level}`)
    levels.push({ error, clusters })
  }
  return {
    levels: levels.map(({ error, clusters }) => ({
      error,
      clusters: Array.from({ length: clusters }, () => clusterBox(reader)),
    })),
  }
}

/** `point`, its numbers as `f32`s. */
function rounded(point: Point): Point {
  return [Math.fround(point[0]), Math.fround(point[1]), Math.fround(point[2])]
}

/**
 * The mesh's frame, its numbers written as `f32`s, and checked as written. Refuses, with the error
 * {@link decodeMesh} would give its bytes, a mesh that would be refused; and as `out-of-range` one
 * past 4 GiB − 1.
 */
export function encodeMesh(mesh: Mesh): Uint8Array {
  const { levels } = mesh
  if (levels.length === 0) throw new DecodeError('out-of-range', 'no levels')
  const clusters = levels.flatMap((level) => level.clusters)
  const body = new Uint8Array(levels.length * LEVEL_LENGTH + clusters.length * CLUSTER_LENGTH)
  const view = new DataView(body.buffer)
  let before: number | undefined
  levels.forEach((level, at) => {
    const error = Math.fround(level.error)
    checkError(error, before)
    before = error
    if (level.clusters.length === 0) {
      throw new DecodeError('out-of-range', `no clusters in level ${at}`)
    }
    view.setFloat32(at * LEVEL_LENGTH, error, true)
    view.setUint32(at * LEVEL_LENGTH + 4, level.clusters.length, true)
  })
  clusters.forEach((cluster, at) => {
    const start = levels.length * LEVEL_LENGTH + at * CLUSTER_LENGTH
    const [min, max] = [rounded(cluster.min), rounded(cluster.max)]
    checkBox(min, max)
    body.set(handleBytes(cluster.handle), start)
    ;[...min, ...max].forEach((value, axis) => {
      view.setFloat32(start + HANDLE_LENGTH + axis * 4, value, true)
    })
  })
  const meta = new Uint8Array(8)
  new DataView(meta.buffer).setUint32(0, levels.length, true)
  return encodeFrame({ kind: MESH_KINDS.mesh, major: MAJOR, minor: MINOR, meta, body })
}

/** Reads a cluster from all of `bytes`. Its encodings are views of them. */
export function decodeCluster(bytes: Uint8Array): Cluster {
  const frame = decodeFrame(bytes)
  const reader = kindFields(frame, MESH_KINDS.cluster, MAJOR, MINOR, 16)
  const vertices = checkCount('vertices', reader.u32())
  const triangles = checkCount('triangles', reader.u32())
  const vertexBytes = reader.u32()
  const body = bodyFields(frame, MINOR, vertexBytes + reader.u32())
  return {
    vertices: { count: vertices, encoding: body.subarray(0, vertexBytes) },
    triangles: { count: triangles, encoding: body.subarray(vertexBytes) },
  }
}

/**
 * The cluster's frame. Refuses, as {@link decodeCluster} would its bytes, no vertices or
 * triangles, or more than 65,536 of either; and as `out-of-range` encodings past 4 GiB − 1.
 */
export function encodeCluster(cluster: Cluster): Uint8Array {
  const { vertices, triangles } = cluster
  const meta = new Uint8Array(16)
  const view = new DataView(meta.buffer)
  const words = [
    checkCount('vertices', vertices.count),
    checkCount('triangles', triangles.count),
    vertices.encoding.length,
    triangles.encoding.length,
  ]
  words.forEach((word, at) => {
    view.setUint32(at * 4, word, true)
  })
  const body = new Uint8Array(vertices.encoding.length + triangles.encoding.length)
  body.set(vertices.encoding)
  body.set(triangles.encoding, vertices.encoding.length)
  return encodeFrame({ kind: MESH_KINDS.cluster, major: MAJOR, minor: MINOR, meta, body })
}
