---
section: behaviour-changes
---

- **`projections explore` proposes `django-migrations` for a Django project with migrations, and `django-schema` only when asked** (#559). `django-schema` imports the project, so it needs Python with the project's dependencies on every revision it reads; `django-migrations` reads the committed migrations with no setup. Sweep or keep `django-schema` with `projections explore --sweep -p django-schema` or `projections adopt django-schema`; a projection that already uses it is unaffected.
- **`projections adopt` refuses a candidate that can't extract as proposed** (#559). A need explore marks `blocking`, such as a `django-schema` settings module it couldn't find or a Python environment no prepare step installs, now stops adopt with what it needs, rather than writing a definition that fails. Meet the need and adopt again, or write the definition yourself.
