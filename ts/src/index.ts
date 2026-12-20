/**
 * tetera2's data plane in TypeScript: the messages the core, the renderer and the devices send
 * each other as bytes (tetera2's ADR-0002), as the Rust crate `tetera2-protocol` reads them.
 *
 * - **The names** every message uses: {@link Handle}, {@link EntityId}, {@link Version} and
 *   {@link JobId}.
 * - **Every binary message is a {@link Frame}:** a header with a magic, a kind, a version and the
 *   lengths of its meta and its body (docs/protocol.md).
 * - **The subscription's messages,** JSON, read and checked: subscribing, resuming and resyncing,
 *   what a change says, and the jobs that commands started.
 * - **The data socket's frames,** read and written: requests, cancellations and responses. Its
 *   client is the renderer's, in Rust, so this package keeps no account of requests in flight.
 * - **Meshes' frames,** read and written: a mesh's levels of detail and their clusters, and each
 *   cluster's two encodings, split. The renderer decodes those, in Rust, so this package doesn't.
 * - **Fixtures are the contract:** every message has binary fixtures under `fixtures/`, which this
 *   package and the Rust crate are both tested against (fixtures/README.md).
 * - **A reader refuses what it doesn't know** rather than misread it: each way bytes can be wrong
 *   is a {@link DecodeError}, with a code the Rust crate shares.
 *
 * @module
 */

export {
  DATA_KINDS,
  type Cancel,
  type Request,
  type Response,
  type Status,
  decodeCancel,
  decodeRequest,
  decodeResponse,
  encodeCancel,
  encodeRequest,
  encodeResponse,
} from './data.js'
export { DecodeError, type DecodeErrorCode } from './error.js'
export { FRAME_HEADER_LENGTH, FRAME_MAGIC, type Frame, decodeFrame, encodeFrame } from './frame.js'
export {
  HANDLE_LENGTH,
  MAX_SAFE,
  type EntityId,
  type Handle,
  type JobId,
  type Version,
  decodeEntityId,
  decodeHandle,
  decodeVersion,
  encodeEntityId,
  encodeVersion,
  handleBytes,
  handleFromHex,
  nextVersion,
  parseHandle,
  toEntityId,
  toJobId,
  toVersion,
} from './ids.js'
export {
  CLUSTER_MAX,
  MESH_KINDS,
  type Cluster,
  type ClusterBox,
  type Encoded,
  type Level,
  type Mesh,
  type Point,
  decodeCluster,
  decodeMesh,
  encodeCluster,
  encodeMesh,
} from './mesh.js'
export {
  type Change,
  type Data,
  type Entity,
  type Job,
  type JobStatus,
  type Material,
  type Operation,
  type Transform,
  decodeChange,
} from './scene.js'
export {
  ERROR_CODES,
  PROTOCOL,
  type ClientMessage,
  type ServerMessage,
  type Snapshot,
  type Topic,
  decodeClientMessage,
  decodeServerMessage,
  decodeSnapshot,
  encodeClientMessage,
} from './subscription.js'
