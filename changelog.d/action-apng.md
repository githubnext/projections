---
section: highlights
---

- **Pull request comments can play what changed** (#PR). The compare command and the pull request workflow take a new `apng` input, off by default: with `apng: true`, compare also records each projection the pull request changes as the viewer plays it, from before to after and back, as a looping animated PNG, light and dark (`<id>.<theme>.animated.png`), with the same built-in renderer and `max-width` as the still images. They go where the stills go, listed in `comparison.json` (`animations`) and `snapshots.json` (`animated: true`): publish commits them to the snapshots branch, and the comment shows each animation in place of its still image, which it links. Recording takes longer and the files are larger, so turn it on only if you want it; see [Pull request comments](docs/setup/pull-request-comments.md). With the input off, the comparison, its artifact and the comment are unchanged.
