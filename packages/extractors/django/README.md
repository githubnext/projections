---
description: "The rules projections explore finds a Django project's apps with, before anything runs"
---

# Django app rules

`projections-extractor-django` holds the rules `projections explore` applies to
a Django project before anything runs, through the catalog's
`django_app_labels`: which directories are apps with migrations (`discover`),
which it leaves out by default (`DEFAULT_EXCLUDE`, `Globs`) and the label each
app's `apps.py` gives it (`label`). Explore keeps those apps when it proposes
[`django-schema`](../django-schema/README.md) for a library's test settings.

The [`django-migrations`](../django-migrations/README.md) built-in reads apps
with the same rules, in Python: its library,
[`projections_django.migrations`](../sdk-python/django/README.md#migrations),
has its own copy. This one reads an `apps.py` in the same logical lines and
strings, with the library's lexer (`src/lex.rs`), and of each top-level class
body's assignments only those a label is declared with (`label = 'shop'`,
`default = True`). `tests/agreement.rs` runs both over the same layouts (the
built-in's fixtures and `apps.py` files written each way Python writes a string,
a class header across lines and a class inside a docstring) and fails when any
answer differs, so the two never drift.

## Tests

`cargo test -p projections-extractor-django` runs the rules' unit tests and
`tests/agreement.rs`, which needs Python 3 on `PATH`.
