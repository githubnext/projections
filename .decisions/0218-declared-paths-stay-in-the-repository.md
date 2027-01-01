---
id: '0218'
title: Declared paths stay in the repository
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - path
  - declared path
  - symlink
  - junction
  - link
  - link-free
  - traversal
  - '..'
  - repository root
  - O_NOFOLLOW
  - openat
paths: []
links:
  - docs/runner/link-free.md
---

# Declared paths stay in the repository

## Decision

A path a definition declares is resolved from its text alone, the same way in
every SDK and built-in; it may not leave the repository and is never read
through a link.

## Why

The same definition must name the same files in every language and on every
operating system. Resolving through the file system follows a link before any
check sees it, which can take a read outside the revision.
