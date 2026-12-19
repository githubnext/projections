// Reading a thrown value that may be an error, made in any realm, whose properties can throw.
import {isNativeError} from 'node:util/types'

/** Whether `thrown` is an error, made in this realm or another, such as a `node:vm` context's. */
export const isError = (thrown: unknown): thrown is Error => isNativeError(thrown) || thrown instanceof Error

/** An error's message, when it's a string: one built by hand can hold anything, or a getter that throws. */
export function errorMessage(error: Error): string {
  try {
    const message: unknown = error.message
    return typeof message === 'string' ? message : ''
  } catch {
    return ''
  }
}
