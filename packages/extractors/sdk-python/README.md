---
description: "The Python extractors' libraries, on PyPI, and how a definition that names a deprecated built-in moves to them"
---

# The Python extractors

The libraries and programs of the built-in extractors written in Python, on the
[Python extractor SDK](../../cli/python/README.md) (`projections`). Each library
is a distribution a team installs to compose its own conventions on top of a
built-in, rather than fork it
([built-ins from public parts](../../../docs/design/built-ins-from-public-parts.md)):

| Directory                    | Distribution, module                                  | Built-ins                                                                                                                                                            |
| ---------------------------- | ----------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`django`](django/README.md) | `githubnext-projections-django`, `projections_django` | [`django-schema`](../django-schema/README.md) (`projections_django.schema`), [`django-migrations`](../django-migrations/README.md) (`projections_django.migrations`) |
| [`python`](python/README.md) | `githubnext-projections-python`, `projections_python` | [`python-public-api`](../python-public-api/README.md) (`projections_python.api`)                                                                                     |

Each built-in is a program, `cmd/<id>/main.py`, that runs its library's default
composition, as a team's own extractor runs it with stages of its own.

Each library is versioned with Projections, and `npm run tools -- version` sets
its `pyproject.toml`, and its requirement of the SDK at exactly that version.
Each release publishes every library to PyPI with the SDK, and attaches its
wheel and sdist to the GitHub release; `scripts/release-asset.mjs` builds them
and `scripts/check-dists.mjs` proves them
([PyPI publishing](../../../docs/maintainers/pypi-publishing.md)).

## From a built-in name

The Python extractors are their distributions: each is its module's `run`, which
a script of your own runs as a custom extractor. Their built-in names still run,
with a warning, through the copy the CLI bundles, for one minor release, and
then go
([0105](../../../.decisions/0105-python-extractors-are-pypi-distributions.md),
[0103](../../../.decisions/0103-moved-built-ins-deprecated-for-one-minor.md)):

| Built-in name       | Distribution                    | The script runs                                                                |
| ------------------- | ------------------------------- | ------------------------------------------------------------------------------ |
| `django-schema`     | `githubnext-projections-django` | `from projections_django.schema import defaults, run` then `run(defaults)`     |
| `django-migrations` | `githubnext-projections-django` | `from projections_django.migrations import defaults, run` then `run(defaults)` |
| `python-public-api` | `githubnext-projections-python` | `from projections_python.api import defaults, run` then `run(defaults)`        |

To move a definition that names `django-schema`, say:

1. **Install the distribution** for the Python on `PATH` that runs your script,
   Python 3.9 or newer, at the version of the CLI that runs it (0.15.0 here):
   `python3 -m pip install "githubnext-projections-django==0.15.0"`, which
   brings the SDK at the same version. Install it in CI before Projections runs,
   as you install the rest. To run it in a virtual environment instead, start it
   through a script that hands over to the checkout's
   ([a Python virtual environment](../../../docs/runner/environments.md#a-python-virtual-environment)).
2. **Write the script**, `.github/projections/database/extract.py`, the built-in
   as it was, or with stages of your own
   ([Extending](django/README.md#extending)):

   ```python
   from projections_django.schema import defaults, run

   run(defaults)
   ```

3. **Run it from the definition** in place of the name. Keep its `inputs`, and
   name what the built-in gave it by default: its renderer (`database`, or `api`
   for `python-public-api`), and for `django-schema` its three-minute timeout (a
   custom extractor's default is 30 seconds, as the other two's was):

   ```json
   {
     "id": "database",
     "extractor": {
       "command": ["python3", ".github/projections/database/extract.py"],
       "sources": [".github/projections/database/extract.py"]
     },
     "renderer": "database",
     "inputs": {"settings": "app.settings", "python": ".venv/bin/python"},
     "execution": {"timeoutMs": 180000}
   }
   ```

   A custom extractor is repository code, so it runs only with `--trust`, even
   for `django-migrations` and `python-public-api`, whose built-in names needed
   none.
