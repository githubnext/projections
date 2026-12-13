# Draw a comparison as Mermaid

The built-in renderers are one way to look at a comparison, not the only one.
Extractors and comparators don't depend on them: `projections compare` writes
what changed as a JSON document, and anything can draw it. If you'd rather have
a [Mermaid](https://mermaid.js.org/) diagram, in a pull request comment say, a
short script turns a comparison into one. This page has that script, a workflow
that posts what it draws on pull requests, and what you give up compared with
the renderers.

## When Mermaid fits

Mermaid is plain text. GitHub renders a `mermaid` code block in issues, pull
requests, discussions, wikis and Markdown files, so a diagram can go in a
comment or a README without hosting an image, and it diffs in Git like any other
text.

It suits small changes to something shaped like a graph: a few services or
packages added, removed or changed, and what they connect to. It doesn't suit
everything the renderers do. They're interactive: they fold what didn't change,
switch between the Changes and All scopes, show both revisions side by side or
with a swipe, and play a change in steps. A Mermaid diagram is a still picture.
For a large change, or a projection that isn't a graph (a treemap, metrics, an
API or a database schema), keep the renderers;
[pull request comments](../setup/pull-request-comments.md) posts their images.

## The data

`projections compare --json` prints a saved comparison, and `--output FILE`
writes one:

```sh
projections compare main..HEAD -p services --output services.comparison.json
# Or from two saved extractions, such as CI's, without extracting anything:
projections compare --before-extraction base.json --after-extraction head.json --output services.comparison.json
```

The document holds both saved extractions and the comparison between them:

```json
{
  "format": "projections.comparison",
  "version": 0,
  "before": {"format": "projections.extraction", "extraction": {"schema": "architecture/v0", "entities": [], "relationships": []}},
  "after": {"format": "projections.extraction", "extraction": {"schema": "architecture/v0", "entities": [], "relationships": []}},
  "comparison": {
    "changes": [
      {"id": "service:payments", "collection": "entities", "before": [], "after": ["service:payments"], "status": "added", "correspondence": "none"}
    ],
    "steps": [{"changes": ["service:payments"], "kind": "add"}]
  }
}
```

Each extraction's entities have an `id`, a `kind`, a `label` and optional
`data`; its relationships have the same and a `from` and a `to`. Each change
names the items it covers by ID on each side and says whether they were `added`,
`removed` or `modified` (or kept their content under a new ID). Its `before` IDs
are in the `before` extraction and its `after` IDs in the `after` one.
[Comparisons](../contracts/comparisons.md),
[extractions](../contracts/extractions.md) and
[saved documents](../contracts/saved-documents.md) have the details, and
[the schema reference](../reference/schemas/README.md) has the JSON Schemas.

## The script

[`comparison-to-mermaid.mjs`](../../examples/mermaid/comparison-to-mermaid.mjs)
reads a comparison of a graph-shaped projection (`graph/v0`, `dag/v0` or
`architecture/v0`) from a file or standard input and prints a Mermaid flowchart.
It needs Node.js 20 or later and nothing else:

- Each changed entity is a node, styled by its status: green for added, red and
  dashed for removed, amber for modified. A modified item lists what changed,
  old and new: its ID, label, kind, confidence, data and, for a relationship,
  its ends (by label, or by ID when the two ends' labels are the same).
- The unchanged entities next to them (the ends of a changed relationship, or
  what a changed entity connects to) appear once each, in grey.
- Relationships between the nodes it draws are arrows: thick and green when
  added, dotted and red when removed, amber when modified.
- It draws at most 24 nodes, nearest first; everything else folds into one "N
  unchanged" node, and an "N more changed" node counts the changed entities and
  relationships the limit cut off, so no change is dropped silently.
- A rename, split or merge shows under its new IDs with the IDs and labels it
  replaced, and a relationship to an old ID leads to the item that replaced it.
- Labels appear as the extractor declared them. The script doesn't shorten,
  pluralize or reword them, and writes every character Mermaid would read as
  syntax as an entity code, so a label can't break the diagram or end the code
  block around it.

```js
// Prints a Mermaid flowchart of what a comparison changed: every changed item, the unchanged items next to them, and
// one node for the rest. Reads what `projections compare --json` (or `--output`) writes for a graph-shaped
// projection, from a file or standard input: node comparison-to-mermaid.mjs comparison.json > changes.mmd
import {readFileSync} from 'node:fs'

/** The most items to draw; the rest fold into one node. */
const maxNodes = 24
/** The arrow for a relationship by status, without a label and on either side of one, and its colour. */
const arrows = {
  added: {plain: '==>', open: '==', close: '==>', colour: '#1a7f37'},
  removed: {plain: '-.->', open: '-.', close: '.->', colour: '#cf222e'},
  modified: {plain: '-->', open: '--', close: '-->', colour: '#9a6700'},
  unchanged: {plain: '-->', open: '--', close: '-->'},
}

const document = JSON.parse(readFileSync(process.argv[2] ?? 0, 'utf8'))
if (document.format !== 'projections.comparison') throw new Error('Expected a projections.comparison document')
const [before, after] = [document.before.extraction, document.after.extraction]
const byId = items => items.map(item => [item.id, item])
const entities = new Map([...byId(before.entities), ...byId(after.entities)])
const relationships = new Map([...byId(before.relationships), ...byId(after.relationships)])
const earlier = new Map([...byId(before.entities), ...byId(before.relationships)])
const [labelsBefore, labelsAfter] = [before, after].map(side => new Map(side.entities.map(({id, label}) => [id, label])))

// Changed items by ID, each modified one with what it was. Expected variation isn't a change; a rename, split or merge
// shows as modified, under its new IDs, and what it replaced is gone: a relationship to an old ID leads to its successor.
const [changed, successors, renamed] = [new Map(), new Map(), new Map()]
for (const change of document.comparison.changes) {
  if (change.status === 'unchanged' && change.correspondence === 'exact') continue
  const status = change.status === 'unchanged' ? 'modified' : change.status
  const olds = status === 'modified' ? change.before.map(id => earlier.get(id)) : []
  for (const id of change.status === 'removed' ? change.before : change.after) changed.set(id, {status, olds})
  if (change.status === 'removed') continue
  if (change.before.length === 1 && change.after.length === 1) renamed.set(change.before[0], change.after[0])
  for (const gone of change.before.filter(id => !change.after.includes(id))) {
    successors.set(gone, change.after[0])
    entities.delete(gone)
    relationships.delete(gone)
  }
}
const current = id => successors.get(id) ?? id
const ends = ({from, to}) => [current(from), current(to)]

// Changed entities first, then the entities next to each changed item (a relationship's ends, an entity's
// neighbours), one from each item in turn so a busy one doesn't crowd out the rest, until the limit. Each appears once.
const neighbours = new Map()
function neighbour(id, next) {
  if (!neighbours.has(id)) neighbours.set(id, [])
  neighbours.get(id).push(next)
}
for (const relationship of relationships.values()) {
  const [from, to] = ends(relationship)
  neighbour(from, to)
  neighbour(to, from)
}
const wanted = new Set([...changed.keys()].filter(id => entities.has(id)))
const nearby = [...changed.keys()].map(id => (relationships.has(id) ? ends(relationships.get(id)) : (neighbours.get(id) ?? [])))
const longest = Math.max(0, ...nearby.map(list => list.length))
for (let turn = 0; turn < longest && wanted.size < maxNodes; turn++) {
  for (const list of nearby) if (turn < list.length && wanted.size < maxNodes) wanted.add(list[turn])
}
const nodes = new Map([...wanted].slice(0, maxNodes).map((id, index) => [id, `n${index}`]))

/** Text as Mermaid shows it literally inside quotes: its entity codes for the characters it would read otherwise. */
const escape = text => text.replaceAll(/[#"<>&\x60]/gu, character => `#${character.codePointAt(0)};`).replaceAll('\n', '<br/>')
function shown(value) {
  if (typeof value === 'string') return value
  return JSON.stringify(value) ?? 'none'
}
/** Each field that differs between two sets of fields, old → new. */
function differences(old, now) {
  const keys = new Set([...Object.keys(old), ...Object.keys(now)])
  return [...keys]
    .filter(key => JSON.stringify(old[key]) !== JSON.stringify(now[key]))
    .map(key => `${key}: ${shown(old[key])} → ${shown(now[key])}`)
}
/** A relationship's end that moved (not just renamed), by label on each side, or by ID where the labels are the same. */
function moved(key, old, item) {
  if ((renamed.get(old[key]) ?? old[key]) === item[key]) return []
  const [was, now] = [labelsBefore.get(old[key]), labelsAfter.get(item[key])]
  return was === now ? [`${key}: ${old[key]} → ${item[key]}`] : [`${key}: ${shown(was)} → ${shown(now)}`]
}
/** An item's text: its label as declared, then what a modification changed, old → new: its ID and each field. */
function describe(item, olds = []) {
  const was = key => olds.map(old => old[key]).join(', ')
  if (olds.length > 1) return [`${was('label')} → ${item.label}`, `id: ${was('id')} → ${item.id}`]
  const [old] = olds
  if (!old) return [item.label].filter(Boolean)
  const label = old.label === item.label ? item.label : `${shown(old.label)} → ${shown(item.label)}`
  const identity = ({id, kind, confidence}) => ({id, kind, confidence})
  return [
    label,
    ...differences(identity(old), identity(item)),
    ...(item.from === undefined ? [] : [...moved('from', old, item), ...moved('to', old, item)]),
    ...differences(old.data ?? {}, item.data ?? {}),
  ].filter(Boolean)
}
const text = (id, item) => describe(item, changed.get(id)?.olds).map(escape).join('<br/>')
const status = id => changed.get(id)?.status ?? 'unchanged'

const lines = ['flowchart LR']
for (const [id, node] of nodes) lines.push(`  ${node}["${text(id, entities.get(id))}"]:::${status(id)}`)
const [edges, styles] = [[], []]
let hidden = [...changed.keys()].filter(id => entities.has(id) && !nodes.has(id)).length
for (const [id, relationship] of relationships) {
  const [from, to] = ends(relationship).map(end => nodes.get(end))
  if (!from || !to) {
    if (changed.has(id)) hidden++
    continue
  }
  const arrow = arrows[status(id)]
  if (arrow.colour) styles.push(`  linkStyle ${edges.length} stroke:${arrow.colour}`)
  const label = text(id, relationship)
  edges.push(label ? `  ${from} ${arrow.open} "${label}" ${arrow.close} ${to}` : `  ${from} ${arrow.plain} ${to}`)
}
const unchanged = [...entities.keys()].filter(id => !changed.has(id) && !nodes.has(id)).length
if (unchanged > 0) lines.push(`  rest["${unchanged} unchanged"]:::folded`)
if (hidden > 0) lines.push(`  more["${hidden} more changed"]:::folded`)
console.log(
  [
    ...lines,
    ...edges,
    ...styles,
    '  classDef added fill:#dafbe1,stroke:#1a7f37,color:#1f2328',
    '  classDef removed fill:#ffebe9,stroke:#cf222e,color:#1f2328,stroke-dasharray:4 3',
    '  classDef modified fill:#fff8c5,stroke:#9a6700,color:#1f2328',
    '  classDef unchanged fill:#f6f8fa,stroke:#d1d9e0,color:#1f2328',
    '  classDef folded fill:none,stroke:#d1d9e0,color:#59636e,stroke-dasharray:4 3',
  ].join('\n'),
)
```

## An example

[The polyglot example](../../examples/polyglot/README.md)'s service catalog,
with nine services, changed in one commit: `api` moved from Python to Go and
gained a dependency on a new `payments` service, and `reports` went away.

```sh
projections compare HEAD~1..HEAD -p services-node --trust --output services.comparison.json
node comparison-to-mermaid.mjs services.comparison.json
```

The script prints this, which GitHub draws when it's in a `mermaid` code block:

```mermaid
flowchart LR
  n0["api<br/>language: Python → Go"]:::modified
  n1["payments"]:::added
  n2["reports"]:::removed
  n3["admin"]:::unchanged
  n4["auth"]:::unchanged
  n5["search"]:::unchanged
  n6["web"]:::unchanged
  rest["3 unchanged"]:::folded
  n3 --> n0
  n0 --> n4
  n0 --> n5
  n2 -.-> n0
  n6 --> n0
  n6 --> n4
  n0 ==> n1
  linkStyle 3 stroke:#cf222e
  linkStyle 6 stroke:#1a7f37
  classDef added fill:#dafbe1,stroke:#1a7f37,color:#1f2328
  classDef removed fill:#ffebe9,stroke:#cf222e,color:#1f2328,stroke-dasharray:4 3
  classDef modified fill:#fff8c5,stroke:#9a6700,color:#1f2328
  classDef unchanged fill:#f6f8fa,stroke:#d1d9e0,color:#1f2328
  classDef folded fill:none,stroke:#d1d9e0,color:#59636e,stroke-dasharray:4 3
```

The three services nothing changed next to fold into one node.
[The example's README](../../examples/mermaid/README.md) has the two revisions
of `services.json`, and its test checks that the script still prints this
diagram.

## On pull requests

To post the diagram on each pull request, add a workflow that runs when the one
with [the Projections step](../setup/ci.md#the-step) completes, as
[pull request comments](../setup/pull-request-comments.md) does. Commit the
script (here as `.github/comparison-to-mermaid.mjs`) and name the projection to
draw:

````yaml
# .github/workflows/projections-mermaid.yml
name: Projections Mermaid
on:
  workflow_run:
    workflows: [Projections] # the name of the workflow that runs the Action
    types: [completed]
concurrency: # one run a pull request at a time, the newest
  group: projections-mermaid-${{ github.event.workflow_run.head_repository.full_name }}-${{ github.event.workflow_run.head_branch }}
  cancel-in-progress: true
permissions: {}
jobs:
  draw:
    if: github.event.workflow_run.event == 'pull_request'
    runs-on: ubuntu-latest
    permissions:
      actions: read # compare: the runs and their artifacts
      contents: read # compare, and the script
      pull-requests: read # compare: the pull request
    outputs:
      number: ${{ steps.compare.outputs.number }}
      body: ${{ steps.draw.outputs.body }}
    steps:
      - id: compare
        uses: githubnext/projections/compare@v0
        with:
          comparison-artifact-name: projections-mermaid-comparison
      # The default branch's script, never the pull request's code.
      - if: steps.compare.outputs.skip != 'true'
        uses: actions/checkout@v6
        with:
          persist-credentials: false
          sparse-checkout: .github/comparison-to-mermaid.mjs
          sparse-checkout-cone-mode: false
      - id: draw
        if: steps.compare.outputs.skip != 'true'
        env:
          COMPARISON: ${{ steps.compare.outputs.directory }}/comparisons/services.json
        run: |
          [ -f "$COMPARISON" ] || exit 0 # the pull request didn't change it
          {
            echo 'body<<PROJECTIONS_MERMAID'
            echo '<!-- projections-mermaid -->'
            echo '```mermaid'
            node .github/comparison-to-mermaid.mjs "$COMPARISON"
            echo '```'
            echo 'PROJECTIONS_MERMAID'
          } >> "$GITHUB_OUTPUT"
  comment:
    needs: draw
    if: needs.draw.outputs.body != ''
    runs-on: ubuntu-latest
    permissions:
      pull-requests: write # the comment
    steps:
      - env:
          GH_TOKEN: ${{ github.token }}
          NUMBER: ${{ needs.draw.outputs.number }}
          BODY: ${{ needs.draw.outputs.body }}
        run: |
          printf '%s\n' "$BODY" > body.md
          id=$(gh api "repos/$GITHUB_REPOSITORY/issues/$NUMBER/comments" --paginate \
            --jq '.[] | select(.user.login == "github-actions[bot]" and (.body | startswith("<!-- projections-mermaid -->"))) | .id' | head -n 1)
          if [ -n "$id" ]; then
            gh api --method PATCH "repos/$GITHUB_REPOSITORY/issues/comments/$id" -F body=@body.md
          else
            gh pr comment "$NUMBER" --repo "$GITHUB_REPOSITORY" --body-file body.md
          fi
````

- **The compare command** finds the pull request run's artifact and the base
  branch's, compares each projection's saved extractions and writes each
  comparison the pull request changes to `comparisons/<id>.json` in its
  `directory`. It never checks out or extracts a commit, and the only code this
  workflow checks out is the default branch's script. Its
  [inputs and outputs](../reference/github-action.md#compare) are in the
  reference; `comparison-artifact-name` keeps its artifact apart from the pull
  request workflow's, if you run both.
- **One run at a time:** the concurrency group cancels a run when a newer one
  starts for the same branch, so an older diagram never overwrites a newer one,
  and the compare command skips a run the pull request has moved on from.
- **Two jobs** keep `pull-requests: write` away from the job that reads the
  artifacts, as the pull request workflow does. The marker on the comment's
  first line lets later runs update the same comment, the one
  `github-actions[bot]` posted, rather than add another.
- **Forks:** `workflow_run` runs the default branch's workflow, so pull requests
  from forks get the comment too. A fork's artifact is untrusted data, which the
  script only reads; it writes no character that could end the code block.
- **One projection a comment.** To draw several, run the script for each
  `comparisons/<id>.json` and put each diagram under its own heading.

When a later push leaves the projection unchanged, this workflow leaves the old
comment as it was. The
[pull request workflow](../setup/pull-request-comments.md) keeps its comment in
step with each push, with the renderers' images.

## Limits

- **Nothing folds or moves.** There's no Changes or All scope, no selection, no
  side-by-side, swipe or staged animation: just the one picture.
- **Large changes get hard to read.** The node limit bounds how many nodes there
  are, but dozens of nodes and crossing arrows are still hard to follow, and the
  neighbours of one busy item can take most of it. Lower `maxNodes` for a
  tighter picture, or draw only what you need.
- **Graphs only.** The script reads entities and relationships; a treemap,
  metrics, an API or a database schema needs its own drawing, or the renderer.
- **Field changes are text.** A modified item lists each changed field's old and
  new value as plain text, without the formatting a renderer gives a version,
  size or duration. A merge names the items it merged, by label and ID, but not
  their fields.
- **Comments have a size limit.** GitHub refuses a comment body over its maximum
  length, and long labels or data values on 24 nodes can reach it: shorten them
  in the script, or lower `maxNodes`.

The interactive view is always there for the same document:
`projections view show --document services.comparison.json --open` opens it in
the Projections viewer, without extracting or comparing anything again.
