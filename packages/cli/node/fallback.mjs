// What `@githubnext/projections-sdk/extractor` loads when the extractor's project has no SDK installed (register.cjs):
// the module this Projections ships. As the extractor exits, it says so on stderr, last, where the runner, which keeps
// stderr's end, finds it however the extractor wrote its output, and records it among the extraction's limitations
// (packages/cli/src/node.rs). On a line of its own, whatever the extractor last wrote, and synchronously: an exit
// listener can't wait for a pipe.
import {writeSync} from 'node:fs'

export * from './extractor.mjs'

process.on('exit', () => {
  writeSync(
    2,
    '\nwarning: No @githubnext/projections-sdk is installed for this extractor, so it ran with the copy bundled with the Projections CLI. Install the SDK in its project to pin the version it runs with.\n',
  )
})
