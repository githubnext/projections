---
section: behaviour-changes
---

- **A sweep samples people's changes before bots'** (#NUMBER). Each projection's sample was spread evenly over every change that touched its files, so where bots made most of them it spent its slots on dependency bumps and release commits: one projection sampled 16 bot changes of 20 and left out the only change a person made to its schema, and another spent 10 of its 22 extractions on a release bot's version bumps. Now a sample takes every change a person made (spread across them when there are more than `--last`), and bot changes, as the sweep already tells them (a `[bot]` account such as `github-actions[bot]`, Renovate, Dependabot, release bots), fill only the slots left, so a projection that only bots change still samples theirs. Bot changes still count a quarter as much in the signal. `adopt` keeps the changes an earlier sweep sampled.
