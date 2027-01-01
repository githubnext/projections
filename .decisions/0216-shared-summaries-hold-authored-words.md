---
id: '0216'
title: Shared summaries hold only authored words
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - failure summary
  - summary
  - error message
  - fail
  - secret
  - credential
  - redact
  - leak
  - pull request comment
  - log
  - Summaries
paths: []
links:
  - docs/contracts/extractor-failure-log.md
---

# Shared summaries hold only authored words

## Decision

A shared failure summary holds only text authored for it (the SDK's own words,
or messages an extractor chose to share), never an error's message or a tool's
output, and it says where the whole error is.

## Why

What a tool was given or wrote can hold a credential, and a summary is shared
beyond the run's log. Filtering messages for secrets was bypassed again and
again; only text written for the summary is safe to show.
