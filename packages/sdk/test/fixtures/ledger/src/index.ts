// The package's barrel: what `@acme/ledger` exports.
export {Ledger} from './ledger.js'
export type {Entry} from './ledger.js'
export {openAccount} from './accounts.js'
export * from './generated/client.js'

/**
 * Clears every ledger.
 * @internal
 */
export function resetForTests(): void {}

/**
 * The balance expected after `months`.
 * @beta
 */
export function forecast(months: number): number {
  return months
}
