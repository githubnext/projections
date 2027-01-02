---
id: '0227'
title: Advisories block only the change that brings them in
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - advisory
  - advisories
  - vulnerability
  - CVE
  - dependency review
  - audit
  - security
  - scan
  - lockfile
paths: []
links:
  - docs/maintainers/dependency-advisories.md
---

# Advisories block only the change that brings them in

## Decision

A pull request fails for a dependency advisory only when it adds a dependency,
or moves one to a version, with a known advisory. Advisories in what's already
locked are reported by a scheduled scan and never block merging or releasing.

## Why

An advisory can be published at any moment about code nobody changed. Blocking
on it would stall merging and releasing while users stayed on the same
dependency anyway; the act worth stopping is bringing a vulnerable version in.
