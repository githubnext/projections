import type {Warned} from './report.js'
import type {Extraction} from './types.js'
import type {ExtractorContext} from './shared.js'

export async function collectBuiltin(context: ExtractorContext): Promise<Warned<Extraction>> {
  const extractor: string = context.extractor
  switch (extractor) {
    case 'typescript-public-api':
      // The built-in's own entry, beside its Rust crate: a composition of its public library.
      return (await import('../../typescript-public-api/src/typescript.js')).collectTypeScript(context)
    case 'effect-di':
      // The built-in's own entry, beside its Rust crate: a composition of its public library.
      return (await import('../../effect-di/src/effect.js')).collectEffect(context)
    case 'nestjs-di':
      // The built-in's own entry, beside its Rust crate: a composition of its public library.
      return (await import('../../nestjs-di/src/nestjs.js')).collectNest(context)
    default:
      throw new Error(`The Node extractor helper does not implement ${extractor}`)
  }
}
