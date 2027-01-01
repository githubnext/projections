# Recovering a failed release

This runbook is for when a **Release** run fails partway, after its tag is
pushed. It explains when to rerun the run, when to finish the release by hand
from the run's artifacts, and when to cut a new version instead. For the normal
steps, see [cutting a release](releasing.md#cutting-a-release).

Release tags are immutable, and a release runs the workflows at its tag, so a
fixed workflow can't rerun a release whose tag already exists. Rerunning the
run's failed jobs (`gh run rerun <run> --failed`) only helps when the failure
was transient. Otherwise, if the run got past **Release approval / Approve and
attest** (the assets are built, proved, approved and attested), finish the
release by hand from that run's artifacts. Don't do this for a run that failed
before approval: the approval is the release's human review, so cut a new
version instead.

1. Download the assets that announce would attach: every `artifacts-*` artifact
   except the granular manifests.

   ```sh
   tag=v0.2.0
   run=<the Release run's ID>
   gh run download "$run" --pattern 'artifacts-*' --dir downloaded
   mkdir release
   find downloaded -type f ! -name '*-dist-manifest.json' -exec cp {} release/ \;
   ```

2. Write the notes from `dist-manifest.json`, fitted to GitHub's limit as the
   workflow would. Run the script from an up-to-date checkout of the default
   branch, since an older tag may not have it, with the tag's `CHANGELOG.md`,
   which the Fixes link points into:

   ```sh
   git fetch origin tag "$tag"
   git show "$tag:CHANGELOG.md" > changelog-at-tag.md
   node tools/scripts/release-notes.mjs draft --manifest release/dist-manifest.json \
     --tag "$tag" --changelog changelog-at-tag.md --out notes
   ```

3. Create the release with every asset (add `--prerelease` for a prerelease). If
   the run already drafted it, upload the assets to that draft and publish it
   instead: `--clobber` replaces any a failed announce job uploaded, which is
   also why rerunning announce alone fails after a partial upload:

   ```sh
   gh release create "$tag" --verify-tag --title "$(cat notes/title)" --notes-file notes/notes.md release/*
   # or, with a draft (already a prerelease if it should be): gh release upload "$tag" release/* --clobber && gh release edit "$tag" --draft=false
   ```

4. Start the post-announce workflows the run never reached:

   ```sh
   gh workflow run publish-schemas.yml --ref "$tag" -f tag="$tag"
   gh workflow run schemas-pages.yml --ref main
   gh workflow run publish-npm.yml --ref "$tag" -f tag="$tag"
   gh workflow run move-major-tag.yml --ref "$tag" -f tag="$tag"
   ```

   Schemas on GitHub Pages builds from every published release on the default
   branch, so it takes no tag. Each is safe to run again. Schemas on GitHub
   Pages and the major version tag never go backwards. But if a newer stable
   release is already published, skip Publish schemas and Publish npm package:
   they'd replace that release's current schemas with this tag's, and move npm's
   `latest` tag back to this version.
