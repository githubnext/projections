---
section: fixes
---

- **`go-public-api` no longer lists test-only directories as packages.** A directory holding only `_test.go` files, with in-package or external (`package x_test`) tests, can't be imported, yet it appeared as a package entity with the signature `package `. It now produces no entity; the IDs of real packages and their declarations are unchanged.
