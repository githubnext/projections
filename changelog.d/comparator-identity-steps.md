---
section: fixes
---

- **A comparator's identity passes no longer need `steps` to make a valid comparison** (#PR). Pairs that a comparator file's own `identity` passes made still left the removal and addition they replaced in the baseline's steps, so a comparator without `steps` failed with `unknown-change` (`Step references an unknown change`), and one whose `steps` didn't place every pair failed step coverage or kept a pair in an `add` step. The steps now leave those out and hold the pairs in one `restructure` step before the additions, which `steps` operations start from. The interpreter's language revision moves to 5, so every comparator file's digest changes once.
