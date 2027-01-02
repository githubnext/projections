---
id: '0217'
title: Shell command strings are never parsed
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - shell
  - command string
  - argv
  - argument list
  - spawn
  - exec
  - quoting
  - Containerfile
  - Dockerfile
  - RUN
paths: []
links: []
---

# Shell command strings are never parsed

## Decision

Projections launches tools with argument lists and never parses a shell command
string to run, propose or name a command. Shell text in a repository's files may
be read as data, never run.

## Why

A shell's grammar is too large to read safely, and every reader the SDKs tried
let a credential reach a failure summary others read. An extractor whose subject
is shell text reads it as data, and redacts what it keeps.
