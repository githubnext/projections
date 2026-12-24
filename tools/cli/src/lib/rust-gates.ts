// What the Rust gates share, and the serde_json features gate: no crate may turn on a serde_json feature that makes the
// native Engine's numbers differ from the Wasm Engine's (tools/scripts/serde-json-features.mjs).
import type {Gate, GateContext} from './gates.ts'
import {crateName} from './packages.ts'
import {npm} from './typed-gates.ts'

/** The crates the change touches: those it changed, and with `changedOnly` false their dependants too. */
export const affectedCrates = (context: GateContext, changedOnly = false) =>
  context.units
    .filter(
      unit =>
        unit.kinds.includes('crate') &&
        [...(context.affected?.changed ?? []), ...(changedOnly ? [] : (context.affected?.dependants ?? []))].includes(unit.path),
    )
    .map(crateName)

/** The changed files that can change which serde_json features the workspace's builds turn on, beside a crate. */
const touchesFeatures = /^Cargo\.(?:toml|lock)$|^tools\/scripts\/serde-json-features/u

export const serdeJsonGate: Gate = {
  name: 'serde-json',
  fast: true,
  description:
    "No crate turns on a serde_json feature that would make the native Engine's numbers differ from the Wasm Engine's (npm run check:serde-json)",
  plan: context =>
    context.affected && !context.affected.kinds.includes('rust') && !(context.files ?? []).some(path => touchesFeatures.test(path))
      ? {skip: 'no crate or Cargo manifest changed'}
      : {commands: [npm('run', '--silent', 'check:serde-json')]},
}
