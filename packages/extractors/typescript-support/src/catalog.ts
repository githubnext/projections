import path from 'node:path'
import {collectFiles, inOwnWords} from './files.js'
import {exportedExtraction} from './values.js'
import type {Warned} from './report.js'
import type {Extraction, ExtractorRequest} from './types.js'
import type {ExtractorContext} from './shared.js'
import type {Toolchain} from './toolchain.js'

/**
 * What the helper gives a built-in: the checkout's toolchain only when it runs with one, and the request as the runner
 * sent it, which a built-in that reads files through the SDK's request reads.
 */
export type HelperContext = Omit<ExtractorContext, 'toolchain'> & {toolchain?: Toolchain | undefined; request: ExtractorRequest}

/**
 * `context` for a built-in that resolves the project's installed packages: one without a checkout (a commit read from
 * Git objects, or a run under container isolation) can't run it.
 */
function withToolchain(context: HelperContext): ExtractorContext {
  if (!context.toolchain) {
    throw new Error(
      `${context.extractor} resolves the project's installed packages, which this run does not provide (container isolation and Git-object reads omit them)`,
    )
  }
  return {...context, toolchain: context.toolchain}
}

/** prisma-schema's run: the project's directory and files, and its installed packages in the checkout's project. */
async function prismaSchema(context: HelperContext): Promise<Warned<Extraction>> {
  const {repository, projection, capabilities} = context.input
  if (repository.mode === 'git-objects' || typeof repository.root !== 'string') {
    throw new Error('prisma-schema reads the project from a directory, which a commit read from Git objects has none of')
  }
  const project = context.request.repository.project
  const checkout = context.toolchain && (project ? path.join(context.toolchain.checkout, project) : context.toolchain.checkout)
  const {collectPrisma} = await import('../../prisma-schema/src/prisma.js')
  try {
    const extraction = await collectPrisma({
      root: repository.root,
      files: context.files,
      inputs: projection.definition.inputs ?? {},
      checkout,
      trusted: capabilities.trusted,
    })
    return exportedExtraction(extraction)
  } catch (error) {
    throw inOwnWords(error)
  }
}

export async function collectBuiltin(context: HelperContext): Promise<Warned<Extraction>> {
  const extractor: string = context.extractor
  switch (extractor) {
    case 'typescript-public-api':
      // The built-in's own entry, beside its Rust crate: a composition of its public library.
      return (await import('../../typescript-public-api/src/typescript.js')).collectTypeScript(withToolchain(context))
    case 'effect-di':
      // The built-in's own entry, beside its Rust crate: a composition of its public library.
      return (await import('../../effect-di/src/effect.js')).collectEffect(withToolchain(context))
    case 'nestjs-di':
      // The built-in's own entry, beside its Rust crate: a composition of its public library.
      return (await import('../../nestjs-di/src/nestjs.js')).collectNest(withToolchain(context))
    case 'nestjs-routes':
      // The built-in's own entry, beside its Rust crate: it reads files alone, so it needs no checkout.
      return collectFiles((await import('../../nestjs-routes/src/routes.js')).collectRoutes, context.request)
    case 'prisma-schema':
      // The built-in's own entry, beside its Rust crate: @githubnext/projections-prisma's composition. It reads the
      // project's directory, and a Prisma 5–7 schema with the project's own installed Prisma, resolved from the checkout.
      // Interim, until the package publishes to npm (decision 0102).
      return prismaSchema(context)
    default:
      throw new Error(`The Node extractor helper does not implement ${extractor}`)
  }
}
