---
section: fixes
---

- **`python-public-api` recognizes subclass property accessors (`@Base.prop.setter`, `.deleter`, `.getter`) as properties** (fixes #1454). Defining a subclass setter such as `@A.value.setter` without repeating `@property` previously emitted the subclass member as a `method` instead of a read-and-write property. The extractor now resolves first-party base class property accessors statically without executing Python source, preserving the inherited getter's return type and read/write semantics while leaving unresolved external decorators fail-closed.
