/**
 * The code of each way bytes can be wrong: the same as the Rust crate's `DecodeError::code()`, and
 * the one a fixture names when its bytes must be refused (fixtures/README.md).
 */
export type DecodeErrorCode =
  | 'truncated'
  | 'trailing-bytes'
  | 'bad-magic'
  | 'unknown-kind'
  | 'unknown-version'
  | 'misaligned'
  | 'out-of-range'
  | 'invalid-handle'
  | 'unknown-value'
  | 'invalid-json'
  | 'invalid-message'

/** Why bytes were refused. */
export class DecodeError extends Error {
  override readonly name = 'DecodeError'
  /** The error's code, shared with the Rust crate and the fixtures. */
  readonly code: DecodeErrorCode

  constructor(code: DecodeErrorCode, detail: string) {
    super(`${code}: ${detail}`)
    this.code = code
  }
}
