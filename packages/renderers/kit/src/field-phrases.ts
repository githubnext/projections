// A definition's declared phrases for its kinds' data fields (`presentation.kinds.<kind>.fields.<field>.phrase`).
import type {RendererProjection} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * The phrase the definition declares for a kind's data field (`presentation.kinds.<kind>.fields.<field>.phrase`), such
 * as `requires` for a dependency's `version`, exactly as declared; `undefined` when it declares none. Never derived.
 */
export function declaredFieldPhrase(kind: string, field: string, kinds?: RendererProjection['kinds']): string | undefined {
  const fields = kinds !== undefined && Object.hasOwn(kinds, kind) ? kinds[kind]?.fields : undefined
  return fields !== undefined && Object.hasOwn(fields, field) ? fields[field]?.phrase : undefined
}
