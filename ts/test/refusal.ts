// What the tests share.

import { DecodeError } from '../src/index.js'

/** The code of the `DecodeError` that `act` throws. */
export function refusal(act: () => unknown): string {
  try {
    act()
  } catch (error) {
    if (error instanceof DecodeError) return error.code
    throw error
  }
  throw new Error('nothing refused')
}
