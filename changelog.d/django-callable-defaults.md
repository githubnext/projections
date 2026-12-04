---
section: fixes
---

- **`django-schema` records `default=datetime.date.today` and other methods of built-in classes** (#PR). Such a default failed the whole extraction with "Cannot stably serialize callable", because the method has no module of its own. It's now recorded by its import path (`{"callable": "datetime.date.today"}`), like any other function. A default that still can't be recorded, such as a lambda, names its model and field in the error (`schemaapp.Event.day: Cannot stably serialize callable Event.<lambda>`).
