---
id: '0128'
title: Privileged workflow triggers are allowlisted, each with its reason
status: accepted
date: 2026-12-31
kind: decision
supersedes: []
superseded_by: []
keywords:
  - pull_request_target
  - workflow_run
  - privileged trigger
  - dangerous trigger
  - pwn request
  - fork pull request
  - GITHUB_TOKEN
  - workflow permissions
  - cache cleanup
  - allowlist
  - zizmor
paths:
  - .github/workflows/**
  - .github/privileged-triggers.yaml
  - tools/scripts/check-workflow-triggers.mjs
links:
  - .decisions/0001-extraction-on-owners-compute.md
  - .github/privileged-triggers.yaml
  - .github/workflows/pull-request-caches.yml
---

# Privileged workflow triggers are allowlisted, each with its reason

## Decision

No workflow in this repository runs on `pull_request_target` or `workflow_run`
unless `.github/privileged-triggers.yaml` lists it, with the trigger and why it
needs one. `npm run check:workflow-triggers` (a `tools check --fast` gate) fails
on any other, and on an entry that no longer matches. Housekeeping that acts on
pull requests, such as deleting a closed pull request's Actions caches, runs on
a schedule from the default branch and reads what it acts on from GitHub's own
records, never from a pull request's event.

## Why

Both triggers run the default branch's workflow with the base repository's token
and secrets on a pull request's behalf, a fork's included. One careless step,
such as a checkout of the head, or a branch name or title in a shell line, hands
that privilege to whoever opened the pull request. The repository owner doesn't
want that risk taken by default. The cache cleanup first landed on
`pull_request_target`, and a scheduled job does the same work with no pull
request input at all.

## Implications

- A new `pull_request_target` or `workflow_run` workflow needs an entry in
  `.github/privileged-triggers.yaml` and the owner's review. The entry says what
  it needs the base token for and why nothing less would do.
- `projections-pull-request.yml` is listed: it comments on pull requests from
  forks, which needs `pull-requests: write`, checks out nothing and reads only
  its triggering run's artifacts.
- The reusable pull request workflows that other repositories call from their
  own `workflow_run` workflows (`pull-request.yml`, `pull-request-images.yml`)
  run on `workflow_call` here, so the check doesn't list them.

## Rejected alternatives

- Keeping the cache cleanup on `pull_request_target`, which ran no pull request
  code: it passes no pull request input to anything risky today, but the trigger
  stays privileged for whatever a later edit adds, and a schedule needs none of
  it.
- Enabling zizmor's dangerous-triggers audit: the repository doesn't run zizmor,
  and an allowlist with reasons checked in CI needs no new tool.
