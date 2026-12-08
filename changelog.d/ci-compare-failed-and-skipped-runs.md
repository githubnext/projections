---
section: fixes
---

- **`--ci` reuses the artifact of a run that failed after publishing it** (#PR). It accepted only runs that succeeded, so a pull request whose run failed a structural rule, which still uploads its extraction, could be compared only by downloading the artifact and passing `--artifact`. A completed run's artifact is now reused whatever the run's conclusion, verified as before, and a run that published none is reported as having finished without publishing it. Reported in [Discussion #588](https://github.com/githubnext/projections/discussions/588).
- **`--ci` says when no run of the Projections workflow ran for a commit** (#PR). When a `paths` filter skipped a pull request, comparing a projection that reads build output failed with only "Build outputs unavailable" and a suggestion to pass `--ci`, which was already in use. The error now leads with the fact that no run of the workflow ran for the commit, no longer suggests `--ci` when an artifact source is in use, and [Add Projections to CI](docs/setup/ci.md#where-it-goes) explains what a `paths` filter means for projections that read build output.
