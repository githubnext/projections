// What `@githubnext/projections-sdk/extractor` loads when the extractor's project has no SDK installed (register.cjs):
// the module this Projections ships, with a warning, which the runner keeps among the extraction's limitations, saying
// the SDK's version wasn't the project's to choose.
import {warn} from './extractor.mjs'

export * from './extractor.mjs'

warn(
  'No @githubnext/projections-sdk is installed for this extractor, so it ran with the copy bundled with the Projections CLI. Install the SDK in its project to pin the version it runs with.',
)
