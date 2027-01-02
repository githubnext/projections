```text
Examples:
  projections explore                          find the projections that apply here and try them on recent pull requests
  projections init service-map                 make a projection of something only this codebase has
  projections show -p service-map              the working tree, as text (--json, --png FILE)
  projections compare main...HEAD              what this branch changes
```

Projections runs your projections' code as a test runner runs tests: run it only
on repositories you'd run the tests of. Comparators and renderers run sandboxed.
A projection's toolchain is never installed for you.\
projections help authoring explains how to build a projection; coding agents
load the same guide from the skill projections init writes, in .agents/skills
(projections init --claude adds it for Claude Code).
