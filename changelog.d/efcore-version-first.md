---
section: fixes
---

- **`efcore-schema` says an unsupported EF Core is unsupported** (#PR). On an EF Core 5 application it could fail with EF Core's own "The database model hasn't been initialized", which doesn't say what's wrong. It now checks the application's EF Core version before it reads the model and fails with "EF Core 6 or newer with a relational provider is required; this application uses EF Core 5.0.17".
