---
section: behaviour-changes
---

- **The Python extractors are PyPI distributions now, and their built-in names are deprecated** (#PR). `django-schema` and `django-migrations` are `githubnext-projections-django` (`projections_django.schema`, `projections_django.migrations`), and `python-public-api` is `githubnext-projections-python` (`projections_python.api`), on PyPI: install the distribution at the CLI's version, and your definition runs a script of your own that calls the module's `run(defaults)` as its extractor command, with the same inputs ([from a built-in name](packages/extractors/sdk-python/README.md#from-a-built-in-name)). As a custom extractor it needs `--trust`, even for `django-migrations` and `python-public-api`. The built-in names still run in this release, with a warning that names the distribution, and are removed in the next minor release; `projections explore` lists a Python or Django project it finds for them as not proposed, pointing at the distribution.
