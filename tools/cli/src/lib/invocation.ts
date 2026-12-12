// How this CLI was invoked: `npm run tools --` in the checkout (the default), or the optional `projections-tools`
// command that `tools link` puts on PATH. The name is used for --help, --llms, skills, the MCP server and `next` hints.
import {readFileSync} from 'node:fs'
import {isAbsolute, join} from 'node:path'
import {isString, parseJson, shape} from './guards.ts'

/** The absolute path of the `projections-tools` command, which its launcher (src/launch.ts) sets. */
export const BIN_VARIABLE = 'PROJECTIONS_TOOLS_BIN'

const bin = process.env[BIN_VARIABLE]
// Read once and removed, so commands this CLI runs (npm scripts that run `node tools/cli/src/bin.ts`) are plain `tools`.
Reflect.deleteProperty(process.env, BIN_VARIABLE)

/** This tools package's version, from its package.json. */
export function toolsVersion(): string {
  const manifest = join(import.meta.dirname, '../../package.json')
  return parseJson(readFileSync(manifest, 'utf8'), shape({version: isString}), manifest).version
}

/** The `projections-tools` command that ran this CLI, when it did. */
export const linkedBin = bin && isAbsolute(bin) ? bin : undefined
export const cliName = linkedBin ? 'projections-tools' : 'tools'
/** How `tools` is invoked, for `next` hints. */
export const TOOLS = linkedBin ? 'projections-tools' : 'npm run tools --'
