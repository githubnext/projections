---
id: '0215'
title: 'Extractors get the machine, not the user'
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - environment
  - env
  - environment variables
  - PATH
  - HOME
  - APPDATA
  - secrets
  - credentials
  - per-user
  - machine
  - grant
paths: []
links:
  - docs/contracts/extractor-environment.md
---

# Extractors get the machine, not the user

## Decision

By default an extractor's environment holds only what is the same for every user
of the machine and reveals nothing about them; per-user locations, secrets and
personal values reach it only when a definition grants them.

## Why

Toolchains fail without the machine's program locations, which say nothing about
the user. The user's own directories hold their configuration and credentials,
which an extractor shouldn't read unless asked to.
