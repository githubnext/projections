// An extension of typescript-public-api, as a team writes one for its house conventions about its public API:
// - generated clients aren't the API: an export declared in a file that says it is generated is never read;
// - the package's barrel (`.`) is where an export is public: a subpath exporting the same declaration doesn't repeat it;
// - release tags, as API Extractor reads them: an `@internal` export or member isn't the API, and a `@beta` export says
//   so in its data.
// Run it as a custom extractor with `main(withConventions)`.
import {
  type Api,
  type ApiStage,
  defaults,
  type Export,
  generatedSource,
  hasTag,
  type Options,
  type Pipeline,
  TYPESCRIPT_PUBLIC_API,
} from '@githubnext/projections-sdk/extractors/typescript-public-api'

/** The release tag a team's prerelease exports carry. */
export const BETA = 'beta'

/** Leaves out the exports declared in generated files, before their declarations are read. */
export const generated: ApiStage = {
  name: 'shop/generated',
  run(context) {
    context.analysis.exports = context.analysis.exports.filter(
      item => !item.declaration || !generatedSource(item.declaration.getSourceFile()),
    )
  },
}

/** Leaves out a subpath's export of a declaration its package's barrel (`.`) exports too. */
export const barrel: ApiStage = {
  name: 'shop/barrel',
  run(context) {
    const key = (item: Export) => `${item.entry.pkg.name}\0${item.declaration?.getSourceFile().fileName}\0${item.declaration?.pos}`
    const fromBarrel = new Set(
      context.analysis.exports.filter(item => item.entry.subpath === '.' && item.declaration !== undefined).map(key),
    )
    context.analysis.exports = context.analysis.exports.filter(item => item.entry.subpath === '.' || !fromBarrel.has(key(item)))
  },
}

/** Leaves out the `@internal` exports, before their declarations are read. */
export const internalExports: ApiStage = {
  name: 'shop/internal-exports',
  run(context) {
    context.analysis.exports = context.analysis.exports.filter(item => !hasTag(item.symbol, 'internal'))
  },
}

/** Leaves out the `@internal` members, and marks each `@beta` export's data with its release. */
export const releaseTags: ApiStage = {
  name: 'shop/release-tags',
  run(context) {
    const api: Api = context.analysis
    for (const member of api.members()) if (hasTag(member.symbol, 'internal')) api.remove(member.entity.id)
    for (const {exported, entity} of api.declarations()) {
      if (hasTag(exported.symbol, BETA)) entity.data = {...entity.data, release: BETA}
    }
  },
}

/** The built-in's composition with the team's conventions. */
export const withConventions = (options: Options): Pipeline<Api> =>
  defaults(options)
    .after(TYPESCRIPT_PUBLIC_API.EXPORTS, generated, barrel, internalExports)
    .after(TYPESCRIPT_PUBLIC_API.MEMBERS, releaseTags)
