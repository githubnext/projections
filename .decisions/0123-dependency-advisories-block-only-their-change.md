---
id: '0123'
title: Dependency advisories block only the change that brings them in
status: accepted
date: 2026-12-30
kind: decision
supersedes: []
superseded_by: []
keywords:
  - advisory
  - advisories
  - vulnerability
  - vulnerabilities
  - vulnerable dependency
  - security advisory
  - dependency review
  - dependency-review
  - OSV
  - osv-scan
  - check:advisories
  - RustSec
  - GHSA
  - allowance
  - allowed advisory
  - advisory allowances
  - Dependabot
  - lockfile scan
  - release gate
paths:
  - '.github/workflows/ci.yml'
  - '.github/workflows/advisories.yml'
  - '.github/advisory-allowances.json'
  - 'tools/scripts/osv-scan.mjs'
  - 'tools/cli/src/commands/version.ts'
  - 'docs/maintainers/dependency-advisories.md'
links:
  - '.decisions/0051-ci-scope-linux-chromium-on-pull-requests.md'
  - docs/maintainers/dependency-advisories.md
  - docs/maintainers/releasing.md
---

# Dependency advisories block only the change that brings them in

## Decision

A pull request fails when it adds a dependency, or moves one to a version, that
has a known advisory at that time. Nothing else about advisories blocks a pull
request or a release:

- An advisory in a dependency a pull request doesn't add or change never fails
  it, even when the pull request edits the same manifest or lockfile.
- An advisory in a dependency version the previous release already shipped never
  blocks a release.
- Advisories in what is already locked are found by a scheduled scan that
  reports and fails nothing. Each finding is fixed by a version bump or accepted
  with a reason and a version by which it's revisited.

## Why

An advisory can be published at any moment, about code we didn't change.
Verification otherwise judges only what a change does. If the advisories already
locked could block merging or releasing, the project could go days without
merging or releasing as dependencies and advisories multiply, while users stayed
on the same dependency anyway. The one act worth preventing is bringing in a
version already known to be vulnerable.

## Implications

- Dependency review of a pull request's own changes stays required.
- The full lockfile scan leaves `ci-ok` and the release's green-`main`
  requirement. It runs on a schedule and reports to the maintainers.
- An accepted advisory names its reason and the version it's revisited by, in a
  file kept in the repository, not in an issue.
- Release preparation lists advisories in dependencies the release adds or
  changes since the previous one, for the maintainer to weigh. It doesn't fail
  on them.

## Rejected alternatives

- Scanning every locked dependency on any pull request that edits a manifest: it
  blocks changes that can't fix the advisory.
- Blocking a release on any open advisory: the previous release already shipped
  the same dependency, so holding the release protects no one.
