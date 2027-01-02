// Who owns message catalogs in this repository, and the rule that every catalog has an owner: check-message-catalogs.mjs
// checks each owner's, and reports any catalog no owner registers, which nothing would otherwise check.
import {execFileSync} from 'node:child_process'
import {dirname} from 'node:path'

/**
 * Who owns messages, and where their catalogs are: adding an owner is one entry. `module`: a TypeScript module that
 * exports its English (`english`, the export's name), with each translation a module beside it named after its locale
 * (`messages.fr.ts`, `messages.pt-BR.ts`) whose one export is its catalog; both are read from the workspace's build
 * (its `src` built to `dist`). `directory`: JSON catalogs, one per locale (`en.json`, `fr.json`), English `en.json`.
 */
export const owners = [
  // The kit takes a blank translation only where blank means something (its `blankable`, in its messages.ts).
  {owner: 'kit', module: 'packages/renderers/kit/src/messages.ts', english: 'kitMessages', blankable: ['legend.entity-kinds']},
  {owner: 'host', module: 'packages/host/core/src/messages.ts', english: 'hostMessages'},
  {owner: 'cli', directory: 'packages/cli/messages'},
  {owner: 'rules', directory: 'packages/comparators/rules/messages'},
  {owner: 'extractor-sdks', directory: 'packages/extractors/sdk/messages'},
  {owner: 'action', directory: 'packages/integrations/github-action/messages'},
]

/** Paths of a test's or a fixture's catalogs, which no owner registers. */
const testPaths = /(?:^|\/)(?:test|tests|fixtures)\//u

/** Every catalog file Git tracks under `packages/`: each `messages/<locale>.json`, a test's or a fixture's left out. */
export function trackedCatalogs(root) {
  const listed = execFileSync('git', ['ls-files', '-z', '--', 'packages/*/messages/*.json'], {cwd: root, encoding: 'utf8'})
  return listed.split('\0').filter(path => path && !testPaths.test(path))
}

/** Each of `catalogs` (paths) whose `messages/` directory no owner registers, as an error. */
export function unregisteredCatalogs(catalogs) {
  const registered = new Set(owners.flatMap(owner => (owner.directory ? [owner.directory] : [])))
  return catalogs
    .filter(path => !registered.has(dirname(path)))
    .map(file => ({file, message: 'a catalog no owner in tools/scripts/message-catalog-owners.mjs registers, so nothing checks it'}))
}
