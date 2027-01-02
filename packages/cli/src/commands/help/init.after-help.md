```text
Examples:
  projections init service-map                                 starter extractor, built-in graph renderer
  projections init service-map --language python --title "Service map"
  projections init service-map --renderer custom               add a custom renderer to it later
  projections init deps --extractor workspace-dependencies --renderer custom
  projections init release-jobs --extractor github-actions-jobs --input workflowPath=.github/workflows/release.yml
  projections init flags --command '["ruby","tools/flags.rb"]' --renderer tree
  projections init                                             only the agent skill
  projections init --claude                                    the skill, linked for Claude Code too
  projections init --skills-dir .github/skills                 the skill in another skills directory
  projections init service-map --no-skill                      the projection without the skill
```

Then: projections check -p ID --static, projections test -p ID, and projections
help authoring.

@githubnext/projections-sdk, the package custom renderers depend on, is not on
npm yet: a custom renderer depends on the tarball attached to this CLI's GitHub
release, by URL:
https://github.com/githubnext/projections/releases/download/v<version>/githubnext-projections-sdk-<version>.tgz.
If you can't download release assets, add the repository as a Git submodule,
build and pack the package there (docs/guides/develop-a-renderer.md, "Install
@githubnext/projections-sdk") and set PROJECTIONS_RENDERER_PACKAGES to the
directory holding the tarball; it takes precedence. There a development build
takes githubnext-projections-sdk-<its own version>.tgz when the directory has it
(the rolling main build ships it so, a name per build, which an earlier build's
lockfile can't mistake), else the package version's. A development build from a
clone (npm run tools -- install there) uses the tarball packed there,
dist/dogfood/githubnext-projections-sdk.tgz. Either way the file: specifier is
relative to the renderer package: a tarball outside the repository is copied
into the package's vendor/ first, so the renderer installs from any clone, such
as in CI. Commit the copy. projections doctor warns about a file: path that is
absolute or leads out of the repository. A development build copied out of its
clone has neither, and no release has its version's package: init stops before
writing anything and asks for npm pack --workspace packages/sdk in that clone
and PROJECTIONS_RENDERER_PACKAGES. When a renderer's SDK isn't this CLI's, check
and doctor name the matching tarball to copy into its vendor/ and install: the
one in PROJECTIONS_RENDERER_PACKAGES, else one shipped in a packages directory
beside the projections executable, else the release's, else the clone's pack.
