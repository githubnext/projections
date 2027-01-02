Moves each projection in the flat layout into its own folder, the layout
Projections reads: .github/projections/\<id>/projection.json, with the
projection's other files beside it. The flat layout, a definition directly in
.github/projections (or .projections), is no longer read: each such file is an
invalid definition until it moves.

```text
Moves, for ID service-map:
  service-map.json                       -> service-map/projection.json
  service-map.rules.yaml                 -> service-map/rules.yaml
  service-map.rules.test.yaml            -> service-map/rules.test.yaml
  service-map.comparator.yaml            -> service-map/comparator.yaml
    (or service-map/service-map.comparator.yaml)
  service-map.comparator.test.yaml       -> service-map/comparator.test.yaml
```

In a Git repository the files move with git mv, so their history follows. Paths
in the definition that name a moved file are rewritten, as are relative paths
inside the moved files (a $schema, a yaml-language-server comment, a comparator
test's fixtures and snapshots), so they still resolve. Everything else in the
projection's folder, such as its extractor, stays where it is, and
environment.json stays in the definition directory.

A definition whose renderer is a committed bundle in its package's dist
(`"renderer": {"bundle": "<dir>/dist"}`) names the package instead
(`"renderer": {"source": "<dir>"}`), and the package gains its own
renderer.json: the committed dist/renderer.json's manifest, with
`build: {command: ["npm", "run", "build"], output: "dist"}` when the package has
a build script, so dist/ needn't be committed again, and `output: "dist"`
otherwise. It deletes nothing, dist/ included.

--dry-run lists the moves without making them; --json prints them. Running it
again when nothing is left to move changes nothing. -C DIR migrates the nested
project in DIR.
