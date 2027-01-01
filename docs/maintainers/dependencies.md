# Dependencies

## Dependency updates

Dependabot only opens security updates (see
[Vulnerabilities in dependencies](#vulnerabilities-in-dependencies)); routine
dependency upgrades are done manually in dedicated pull requests. Upgrade
through [the proxy](../../CONTRIBUTING.md#package-sources) so the lockfile only
pins versions it serves, then run the affected checks (`npm run check`,
`npm run test:rust`, `npm run docs:check`, and the browser suites). Update
vendored shadcn/ui components with `npm run tools -- update shadcn`. Leave
fixture and example manifests untouched, as they pin versions their tests
expect.

## Vulnerabilities in dependencies

GitHub handles vulnerability gating here rather than `npm audit`—the package
proxy doesn't reliably serve npm's audit endpoint, so `.npmrc` and CI set
`audit=false` and no check calls it.

- **Dependency review** (the `dependency-review` job, which `ci-ok` requires)
  blocks a pull request that adds a dependency, or moves one to a version, with
  a known advisory, and nothing else
  ([decision 0123](../../.decisions/0123-dependency-advisories-block-only-their-change.md)).
- **Dependabot** (`.github/dependabot.yml`) opens security updates only,
  grouping fixes into one pull request per ecosystem when an advisory affects a
  locked npm package or Rust crate, or an action a workflow uses, and alerting
  on what's already locked. Routine version updates are disabled
  (`open-pull-requests-limit: 0`; see
  [Dependency updates](#dependency-updates)). Because security updates have no
  cooldown, CI may need to wait up to a week before the proxy serves a brand-new
  npm or Rust fix; actions don't come through the proxy. An action's pull
  request moves it in the workflows, the composite actions and the published
  Action together, and regenerates the lockfile (see
  [Workflow dependency lockfile](../../CONTRIBUTING.md#workflow-dependency-lockfile)).
  Alerts come from the workflows alone, so an action only a composite action
  uses gets neither an alert nor a fix.
- **OSV** (`npm run check:advisories`, nightly in the **Advisories** workflow)
  scans everything locked and blocks nothing. See
  [dependency advisories](dependency-advisories.md) for both checks, allowances
  and overrides.

If the `dependency-review` job flags your change, move to a fixed version, or,
if the advisory doesn't apply, allow it with its reason in
`.github/advisory-allowances.json` in the same pull request—never dismiss it
silently.
