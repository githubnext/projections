# Migrating from the Action's `compare: true`

Earlier versions of the Action could compare a pull request's merge base with
its head (`compare: true`, with `reuse-base-artifact`). That mode is gone: a
pull request run whose result depended on whether another run had finished could
give a different result when rerun. Remove `compare` and `reuse-base-artifact`
from the step (a workflow that still passes them gets GitHub's usual "Unexpected
input" warning, and they're ignored) and `fetch-depth: 0` from the checkout,
which the Action no longer needs. Review pull requests by
[comparing CI's extractions](ci.md#comparing-a-pull-request) with
`projections compare --remote`, or in a viewer. Before and after snapshots and
the comparing comment are gone: snapshots and the comment show the projected
commit.
