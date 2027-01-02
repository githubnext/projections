---
id: '0234'
title: Code never branches on words
status: accepted
date: 2027-01-01
supersedes: []
superseded_by: []
keywords:
  - error text
  - error message
  - message text
  - string matching
  - text matching
  - regex
  - stderr
  - stdout
  - includes
  - contains
  - startsWith
  - error code
  - diagnostic code
  - exit status
  - exit code
  - typed error
  - structured error
  - capabilities
  - version
  - parsing output
paths: []
links:
  - '.decisions/0222-words-chosen-at-the-edge.md'
---

# Code never branches on words

## Decision

Code that reacts to a failure or outcome from Projections' own CLI, Engine, SDKs
or hosts reads a code, a typed error, a JSON field or an exit status, never a
message's wording; a producer adds the code when a consumer needs one.
Third-party text is read only where the tool offers no machine form, and says
so.

## Why

A message is worded for people, and rewording it, translating it (0222) or
fixing its grammar should never change what a program does. Matching it fails
silently: nothing ties a sentence in the CLI to the pattern a consumer matches,
so a reword passes every test and changes what the consumer does.
