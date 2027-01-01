# Third-party license texts

The [drizzle-schema helper](../scripts/helper.mjs) is one file that bundles the
built-in's code with the third-party packages it uses. The CLI embeds it as
`helpers/node/drizzle-schema.mjs`. Each package below is a `vendored` component
in [`notices/notices.json`](../../../../notices/notices.json), so the CLI's
`THIRD_PARTY_NOTICES` include its license files from this directory
([`crate-notices.mjs`](../../../../tools/scripts/crate-notices.mjs)). The helper
also writes the same files at its top, saying what bundling did to each package.
Its build fails when it bundles a package at a version `notices.json` doesn't
list.

## What the helper bundles

- **drizzle-kit 1.0.0-rc.6**, **jsonc-parser 3.3.1** and **typebox 1.4.12**:
  esbuild joins their modules into one file. It renames identifiers where they
  would collide and leaves out code drizzle-schema doesn't reach. The file isn't
  minified, and nothing else is changed. drizzle-kit's repository license is
  Apache-2.0, and this statement covers its §4(b): modified files must say they
  were changed.
- **Packages inside drizzle-kit's published files**: drizzle-kit's own build
  includes code from these packages and publishes it without their licenses.
  The helper build reads them from the region markers of the drizzle-kit files
  that reach the bundle, and lists every one, even one whose code esbuild then
  leaves out:
  - @js-temporal/polyfill 0.5.1
  - balanced-match 1.0.2
  - brace-expansion 2.0.2
  - chalk 5.6.2
  - fs.realpath 1.0.0
  - glob 8.1.0
  - hanji 0.0.8
  - inflight 1.0.6
  - inherits 2.0.4
  - lodash.throttle 4.1.1
  - minimatch 5.1.6
  - ohm-js 17.2.1
  - once 1.4.0
  - semver 7.7.3
  - sisteransi 1.0.5
  - wrappy 1.0.2
  - zod 3.25.76

  Each one's license file comes from its own npm package at that version.

## Where the license isn't plain

- **drizzle-kit**: its npm package declares MIT but includes no license file.
  The only license text upstream is its repository's `LICENSE`, Apache-2.0, in
  [drizzle-team/drizzle-orm](https://github.com/drizzle-team/drizzle-orm) at
  `v1.0.0-rc.6`. That file is in [`drizzle-kit/`](drizzle-kit/LICENSE). No MIT
  copyright line exists upstream, and none is made up here. The question is open
  upstream:
  [drizzle-team/drizzle-orm#6434](https://github.com/drizzle-team/drizzle-orm/issues/6434).
  The repository has no `NOTICE` file, so Apache-2.0's §4(d) asks for nothing
  more.
- **hanji**: its `package.json` declares ISC, but neither its npm package nor
  [its repository](https://github.com/drizzle-team/hanji) has a license file.
  [`hanji/NOTICE`](hanji/NOTICE) says so. It reproduces no license text and no
  copyright line.

## Moving to a new version

When the helper's build names a package `notices.json` doesn't list at the
version it bundles, get that version's license file from its npm package, or
from its repository at the matching tag when the package has none. Put it in
`<name>/` here, and update the entry in `notices.json`.
