---
id: '0229'
title: Fixtures are synthetic
status: accepted
date: 2026-12-31
supersedes: []
superseded_by: []
keywords:
  - fixture
  - fixtures
  - test data
  - synthetic
  - reproducible
  - credentials
  - private
  - snapshot
  - fresh clone
paths: []
links: []
---

# Fixtures are synthetic

## Decision

Fixtures stay synthetic and reproducible, with no credentials, private source or
machine state.

## Why

This repository is public and must build and test from a fresh clone, on any
machine.
