// What `serve --stdio` presents besides a repository: a saved document, or a renderer package's scenarios; and which of
// them start in Restricted Mode.
import {existsSync, readFileSync} from 'node:fs'
import {join} from 'node:path'

/** A renderer bundle or package `--renderer` takes: `renderer.json` beside `index.html`, or `projections.renderer` in `package.json`. */
export function rendererPackage(directory: string): boolean {
  if (existsSync(join(directory, 'renderer.json')) && existsSync(join(directory, 'index.html'))) return true
  try {
    const manifest = JSON.parse(readFileSync(join(directory, 'package.json'), 'utf8')) as {projections?: {renderer?: unknown}}
    return typeof manifest.projections?.renderer === 'string'
  } catch {
    return false
  }
}

/** What the Projections view says in Restricted Mode, with its Manage Workspace Trust button. */
export const restrictedModeMessage =
  "Projections runs your projections' code as a test runner runs tests. Trust this workspace to run them."

/** A repository's backend, refused in Restricted Mode: see `restrictedRefusal`. */
export class RestrictedModeError extends Error {
  constructor() {
    super(restrictedModeMessage)
    this.name = 'RestrictedModeError'
  }
}

/** Whether `error` is a backend refused because the workspace is in Restricted Mode. */
export function isRestrictedMode(error: unknown): error is RestrictedModeError {
  return error instanceof RestrictedModeError
}

/**
 * Why a source's backend doesn't start, or nothing when it does. A repository's backend runs its projections' code, as a
 * test runner runs tests, and a scenarios directory's serves the renderer bundles it names, which are repository code, so
 * both start only in a trusted workspace. A saved document's runs nothing (no extractor, and no renderer from the
 * repository), so it starts in Restricted Mode too.
 */
export function restrictedRefusal(kind: 'repository' | 'document' | 'fixtures', trusted: boolean): RestrictedModeError | undefined {
  if (kind !== 'document' && !trusted) return new RestrictedModeError()
  else return undefined
}

/** `serve --stdio`'s arguments for a source. */
export function sourceArguments(source: {kind: 'repository' | 'document' | 'fixtures'; path?: string; renderer?: boolean}): string[] {
  if (source.kind === 'document') return ['--document', source.path!]
  if (source.kind === 'fixtures') return ['--fixtures', source.path!, ...(source.renderer ? ['--renderer', source.path!] : [])]
  return []
}
