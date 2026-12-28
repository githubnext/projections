---
id: '0105'
title: "The Python extractors are PyPI distributions a team installs, not built-ins"
status: accepted
date: 2026-12-28
kind: decision
supersedes: ['0061']
superseded_by: []
keywords:
  - Python
  - PyPI
  - pip
  - distribution
  - django-schema
  - django-migrations
  - python-public-api
  - githubnext-projections-django
  - projections_django
  - githubnext-projections-python
  - projections_python
  - custom extractor
  - script
  - run(defaults)
  - deprecated
  - bridge
  - python-support
  - helpers/python-extractors
paths:
  - "packages/extractors/python-support/**"
  - "packages/extractors/django-schema/**"
  - "packages/extractors/python-public-api/**"
  - "packages/extractors/python-api/**"
  - "packages/extractors/django-migrations/**"
  - "packages/extractors/django/**"
  - "packages/extractors/sdk-python/**"
  - packages/extractors/catalog/deprecated.json
links:
  - .decisions/0061-python-extractors-bundled-until-pypi.md
  - .decisions/0018-integrations-as-extractors.md
  - .decisions/0103-moved-built-ins-deprecated-for-one-minor.md
  - .decisions/0091-sdks-bundled-until-their-registry-publishes.md
  - packages/extractors/sdk-python/README.md
  - docs/maintainers/pypi-publishing.md
  - "https://github.com/githubnext/projections/issues/1787"
---

# The Python extractors are PyPI distributions a team installs, not built-ins

## Decision

`django-schema`, `django-migrations` and `python-public-api` are the PyPI
distributions `githubnext-projections-django` (`projections_django.schema` and
`projections_django.migrations`) and `githubnext-projections-python`
(`projections_python.api`), which a team installs and runs from a script of its
own that calls the module's `run`, as a custom extractor
([0018](0018-integrations-as-extractors.md)). The CLI bundles no Python
extractor: their built-in names are deprecated and removed as
[0103](0103-moved-built-ins-deprecated-for-one-minor.md) says, and the bridge
that ran them goes with them. This supersedes
[0061](0061-python-extractors-bundled-until-pypi.md), whose interim ended when
the libraries published to PyPI.

## Why

The interim existed only because the libraries weren't on PyPI. With them
published, a team pins the extractor's version with its other development
requirements, beside the stages it composes, and a team that customizes one
already has the script a stage needs. Bundling them too would keep two ways to
run each extractor, and a Rust crate and embedded Python for each.

## Implications

- A definition runs the team's script as its extractor command, with a Python
  3.9 or newer that has the distribution installed, and the inputs the built-in
  took
  ([from a built-in name](../packages/extractors/sdk-python/README.md#from-a-built-in-name)).
  It names what the built-in gave it by default: the renderer, and for
  `django-schema` the timeout.
- A custom extractor is repository code, so it needs `--trust`, even for
  `django-migrations` and `python-public-api`, whose built-in names needed none.
  What the library runs in the project, such as `django-schema`'s helper under
  `inputs.python`, it still runs through the SDK's tool runner.
- The distributions version in lockstep with the CLI, and each requires the SDK
  at exactly its own version, so a team installs the version of the CLI that
  runs its script.
- While the names are deprecated, explore lists a Python or Django project it
  finds as not proposed, pointing at the distribution, and the CLI warns when a
  definition runs one. Removing them deletes `python-support`'s `run`, the CLI's
  `helpers/python-extractors` and the three crates' calls; what `python-api` and
  `django` keep for `projections explore` and `doctor` goes with the proposals
  that need it.
- The SDK the CLI bundles for custom Python extractors is
  [0091](0091-sdks-bundled-until-their-registry-publishes.md)'s, not this
  record's.

## Rejected alternatives

- Keeping them bundled after PyPI publishing: two ways to run each extractor,
  and the CLI carries Python whose version the team can't pin.
- Mapping each built-in name to its distribution: the CLI would have to find a
  Python with the distribution installed and run it, which is the team's
  script's job.
