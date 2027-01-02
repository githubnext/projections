// What Projections: New Projection… reads of `projections init --json`: the `projections.init` document it printed, or
// the code of the `projections.error` it refused with (decision 0234: never its message's words).

/** What went wrong in `projections init`, so the error can offer its fix. */
export type InitFailure = 'exists' | 'language' | 'other'

/**
 * What went wrong in `projections init`, from the code of the `projections.error` it printed with `--json`
 * (`errorReport`): never from its message's words (decision 0234).
 */
export function initFailure(code: string | undefined): InitFailure {
  if (code === 'PROJECTION_EXISTS') return 'exists'
  else if (code === 'LANGUAGE_REQUIRED') return 'language'
  else return 'other'
}

/** A failure report a CLI run with `--json` printed on stdout: its `projections.error`'s code and message. */
export interface ErrorReport {
  code: string
  message: string
}

/** The failure report a CLI run with `--json` printed (`projections.error`), or undefined when it printed none. */
export function errorReport(stdout: string): ErrorReport | undefined {
  const document = parsed(stdout) as {format?: unknown; error?: {code?: unknown; message?: unknown}} | undefined
  const error = document?.format === 'projections.error' ? document.error : undefined
  return typeof error?.code === 'string' && typeof error.message === 'string' ? {code: error.code, message: error.message} : undefined
}

/** What `projections init --json` printed: the `projections.init` document's text for a person and agent prompt. */
export function initDocument(stdout: string): {text: string; prompt: string} {
  const document = parsed(stdout) as {format?: unknown; text?: unknown; prompt?: unknown} | undefined
  if (document?.format !== 'projections.init' || typeof document.text !== 'string' || typeof document.prompt !== 'string') {
    throw new TypeError('projections init --json printed no projections.init document')
  }
  return {text: document.text, prompt: document.prompt}
}

/** `text` as JSON, or undefined when it isn't JSON. */
function parsed(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}

/**
 * What to show a person for a CLI run that failed without a failure report: its last line that names an error (`Error:
 * …`), without the prefix, else its last line. For display alone, never to decide anything.
 */
export function failureMessage(stderr: string): string {
  const lines = stderr
    .split('\n')
    .map(line => line.trim())
    .filter(Boolean)
  const error = lines.find(line => line.startsWith('Error:'))
  return (error ?? lines.at(-1) ?? 'projections init failed').replace(/^Error:\s*/u, '')
}
