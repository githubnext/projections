---
id: '0220'
title: A view opens at its start
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - scroll
  - opening view
  - initial view
  - focus
  - fit
  - zoom
  - viewport
  - Changes scope
  - '--focus'
  - '--entity'
paths:
  - 'packages/renderers/**'
  - 'packages/host/**'
links: []
---

# A view opens at its start

## Decision

A view opens at its start; only an explicit focus, on an item or on the changes,
moves it, never a diff or the frame's size.

## Why

A page that opens partway down hides its summary and reads as broken. Showing
the changes is the Changes scope's job, not the opening scroll's.
