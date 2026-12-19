---
id: '0001'
title: Extraction runs only on the repository owner's compute
status: accepted
date: 2026-12-18
kind: invariant
supersedes: []
superseded_by: []
keywords:
  - where code runs
  - owner's compute
  - own compute
  - repository owner
  - extraction
  - extract
  - extractor
  - extractors
  - run extractor
  - running extractors
  - repository extractors
  - extension
  - extensions
  - plugin
  - plugins
  - hosted
  - hosted view
  - hosted views
  - website
  - web site
  - site
  - service
  - services
  - server
  - backend
  - cloud
  - SaaS
  - remote extraction
  - remote execution
  - sandbox
  - sandboxing
  - isolation
  - container
  - untrusted
  - untrusted code
  - arbitrary code
  - code execution
  - fork
  - forks
  - fork pull request
  - fork PR
  - trust
  - --trust
  - security
  - artifact
  - artifacts
  - published artifacts
  - pull request comment
  - PR comment
  - commenter
  - comment action
  - viewer
  - consumer
  - consumers
  - someone else's repository
  - third-party repository
paths:
  - "packages/host/**"
  - "packages/integrations/**"
  - "comment/**"
  - "compare/**"
  - "docs/design/proposals/**"
  - SECURITY.md
  - docs/guides/security.md
  - docs/guides/how-it-works.md
links:
  - SECURITY.md#execution-and-data-boundaries
  - docs/guides/security.md
  - docs/guides/how-it-works.md#where-code-runs
  - docs/contracts/saved-documents.md
  - docs/design/local-execution.md#ci-and-the-base-side
  - "https://github.com/githubnext/projections/pull/1309"
---

# Extraction runs only on the repository owner's compute

## Decision

Extraction runs only on compute the repository's owner already runs that
repository's code on: their own machine or their own CI. Nothing Projections
operates ever runs an extractor; hosted views, the website, any service, and the
pull request commenter only read artifacts the owner's CI published.

## Why

Extraction is the risky part: it runs the repository's code, its build and its
dependencies, which is arbitrary code. The owner already runs that code where
they run their tests, with the permissions they chose, so extraction adds no new
place where untrusted code runs. A service that extracted other people's
repositories would have to run arbitrary code for everyone, and no sandbox makes
that our risk to take.

## Implications

- Hosted views, the website and any other service Projections operates read
  published artifacts as untrusted data. They never check out a repository, run
  an extractor or load code from an artifact.
- The pull request commenter and other consumers combine published artifacts;
  they never extract ([0003](0003-ci-job-projects-own-commit.md)).
- A fork's pull request is extracted in the fork's own workflow run, the same
  restricted job that runs its tests (read-only token, no secrets). Its
  artifacts are never treated as the repository's own CI output.
- Anything that extracts is a repository extractor, however it's packaged or
  named, and everything here applies to it.
- Proposals never introduce a Projections-operated surface that extracts.
  "Should a hosted view or service extract someone else's repository?" isn't an
  open question; reopening it needs a record that supersedes this one.

## Rejected alternatives

- A hosted service that extracts repositories, sandboxed or not: it would run
  arbitrary code from every repository on compute we operate, and no sandbox
  makes that our risk to take.
- Running a pull request's extractors with the base repository's permissions
  (`pull_request_target`): it hands the base repository's token and secrets to
  code from the pull request's head.
