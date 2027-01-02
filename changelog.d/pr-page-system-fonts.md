---
section: viewer
---

- **Pull request artifact pages draw their text in the reader's system fonts and are 134 KB smaller** (#PR). They no longer carry Projections' embedded fonts, Projector Sans and Projector Mono: a pull request artifact is only viewed on GitHub, where its text already used GitHub's font stacks, so it looks the same. `--html` pages, images and every other output keep the embedded fonts, so they look the same on every machine (see [decision 0233](.decisions/0233-an-output-fits-where-it-is-used.md)).
