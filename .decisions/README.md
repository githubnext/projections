# Decisions

Settled decisions about Projections, one record per file, so a pull request
never has to argue them again. Before feature work or a bug fix, run:

```sh
npm run tools -- decisions --changed    # the records governing the files you changed, then every other record
npm run tools -- decisions <topic>      # what was decided about an area
```

and follow what they return. `--paths <globs>` chooses by area, `--all` lists
every record, `--include-superseded` adds history and `--json` prints JSON.

## What a record is

[0200](0200-what-a-decision-record-is.md) says it: a decision record states, in
one or two sentences, a choice about the project that contributors could
reasonably make differently and that shapes how they design a change. It isn't a
design, a plan or a procedure: designs live in [docs/design](../docs/design/),
how-tos in the guides and [CONTRIBUTING.md](../CONTRIBUTING.md), and one-time
moves in the pull request that makes them. Records are never designs.

Write a record only when contributors could reasonably choose otherwise, and the
choice shapes how they design a change. A rule that a linter or a check already
enforces, a tool choice or a naming convention belongs in the docs beside the
thing it governs. Before writing one, run `decisions <topic>` to check that no
record already states it.

The earlier records were retired when the records restarted at 0200: they held
designs and procedures as well as decisions. Their principles that still hold
are restated from 0201 on, and the rest moved to the docs. Git history keeps
them; the last commit that held them is
[`30093c1`](https://github.com/githubnext/projections/tree/30093c1592b966aaf4bc4dbc14718dbd1781067d/.decisions).

## A record

Each record is `NNNN-short-slug.md`: a four-digit ID, never reused, then a few
lowercase words. Its front matter is compatible with
[MADR](https://adr.github.io/madr/), plus fields of our own:

```yaml
---
id: '0201'
title: The decision, as a short phrase
status: accepted # proposed | accepted | superseded
date: 2026-12-31
supersedes: [] # IDs this record replaces
superseded_by: [] # IDs that replace this record
keywords: [] # synonyms, related terms and common misspellings
paths: [] # repository globs it governs, such as packages/extractors/**
links: [] # pull requests, issues and docs
---
```

- **keywords**: expand them eagerly. Search is plain text matching, so list the
  words someone would look for: synonyms, related terms, abbreviations and
  common misspellings.
- **paths**: globs relative to the repository root. `decisions --changed` lists
  the records governing a change's files first. A glob that matches no tracked
  file is a warning; a path without wildcards that doesn't exist is a problem,
  since it usually means the file moved.

The body is short:

- `## Decision`: the decision, in one or two sentences and at most 60 words.
  `decisions` prints it.
- `## Why`: the reasons, in a few lines.
- `## Implications` (optional): what follows for designs and code, in a line or
  two.
- `## Rejected alternatives` (optional): one list item per alternative that was
  rejected, each with its reason: `- <alternative>: <reason>`.

A whole record stays within about 200 words. There are no variances: a record
that needs more is holding a design or a procedure, which belongs in the docs.

## Changing a decision

A record is superseded only when the project's thinking changes, not when its
mechanics do, so that should be rare. Never rewrite the substance of an accepted
record: add a new record that names the old one in `supersedes`, and set the old
one's `status` to `superseded` and its `superseded_by` to the new ID, in the
same pull request. Fixing a typo, adding keywords, paths or links, or clarifying
wording is fine. When only the mechanics change, change the docs.

## Checks

`npm run tools -- check --only decisions` (part of `check --fast`) checks the
front matter, that IDs are unique, that supersession is named on both sides
without cycles, that `links` to repository files exist, that each rejected
alternative gives its reason, each record's length (a Decision of at most two
sentences and 60 words, and about 200 words in all), and that every citation of
a record in the repository names one that exists: by name (`.decisions/NNNN…`,
`decision NNNN`, a `decision:` field) or on its own (`(NNNN)`, `NNNN's`, the
second ID of `decisions NNNN and NNNN`), where an ID on its own counts only up
to the last record's and never inside a quoted string, code, a date, a version
or a hex value. `npm run check:boundaries` checks the records like any other
public file.

The `decisions` projection
([`.github/projections/decisions/`](../.github/projections/decisions/rules.yaml))
draws each record as a card holding its Decision text and all of its front
matter, in a grid; in a pull request it shows the records that changed. Its
structural rules judge most of the same format on every revision, and in a pull
request its comparison says what each change to a record means, an accepted
record whose Decision changed included.

A repository that embeds this one can add its own records: set
`PROJECTIONS_EXTRA_DECISIONS` to the path of its `.decisions` directory, and
`decisions` and the check read both sets.
