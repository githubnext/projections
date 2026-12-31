import {SUPPORTED_NODE} from './constants.ts'

/** What the reader says on a Node.js older than Drizzle Kit runs on. */
export const UNSUPPORTED_NODE =
  'This Drizzle reader requires Node.js 20.19 or newer (22.12 or newer on Node.js 22): upgrade the node on PATH.'

/** Whether Drizzle Kit runs on Node.js `version` (`process.versions.node`, `22.12.0`), as its `engines` says. */
export function supportedNode(version: string): boolean {
  const [major = 0, minor = 0] = version.split('.').map(Number)
  const newest = SUPPORTED_NODE.at(-1)
  if (newest && major > newest[0]) return true
  else return SUPPORTED_NODE.some(([supported, lowest]) => major === supported && minor >= lowest)
}
