# Turning on registry publishing

This checklist is for the day a registry's publishing is turned on. Until then
the CLI bundles that ecosystem's built-ins through an interim bridge
([0102](../../.decisions/0102-built-ins-bundled-until-their-package-publishes.md)).
For each registry below, a draft pull request with the
`blocked: registry publishing` label moves its built-ins out to the packages
teams reference, and removes the registry's section here. Once the packages are
on the registry, it's ready to merge. Each registry is independent: turn on one
and flip its draft without waiting for another.

```sh
gh pr list --draft --label "blocked: registry publishing"
```

## PyPI

1. **Configure.** Follow steps 1 to 4 of
   [PyPI publishing's set up](pypi-publishing.md#set-up): the owner, the
   protected `pypi` environment, the pending trusted publisher for
   `githubnext-projections` and the `PYPI_PUBLISHING` repository variable.
2. **Publish a release.** Run **Publish PyPI distributions** from the Actions
   tab for the current release tag (step 5). PyPI holds one pending publisher
   per workflow, so the first release creates the three projects one run at a
   time, adding the next project's pending publisher between runs; check that
   the last run is green.
3. **Verify.** Each distribution lists the release's version on PyPI:

   ```sh
   version=0.15.0 # the release you published
   for distribution in githubnext-projections githubnext-projections-django githubnext-projections-python; do
     curl -fsS "https://pypi.org/pypi/$distribution/$version/json" > /dev/null \
       && echo "ok $distribution" || echo "MISSING $distribution"
   done
   ```

   Then check that the committed registry serves them, since CI installs through
   it (`PIP_INDEX_URL` in the workflows):

   ```sh
   for distribution in githubnext-projections githubnext-projections-django githubnext-projections-python; do
     pip download --no-deps --dest "$(mktemp -d)" \
       --index-url https://packagefeedproxy.microsoft.io/pypi/simple/ "$distribution==$version" > /dev/null \
       && echo "ok $distribution" || echo "MISSING $distribution"
   done
   ```

   If any is missing, wait for the registry to catch up.

4. **Flip.** On the Python draft, as for .NET: merge `main` into it, mark it
   ready, remove the label, let CI run, and merge once it's green.

## After the flip

Each flip pull request keeps the moved built-ins' names for one minor release,
deprecated, and adds them to a removal ledger that `npm run tools -- version`
checks: it refuses the next minor until the names and their bridge are deleted.
Check that the flip you merge carries that ledger and its check, so the release
after it needs the deletion first.
