---
section: security
---

- **Dependency extractions no longer copy the credentials in a source URL**. `cargo-dependencies`, `bundler-dependencies`, `composer-dependencies`, `mix-dependencies`, `python-dependencies`, `swift-package-dependencies`, `xcode-modules`, `workspace-dependencies` and `terraform-modules` copied a Git, registry or tarball URL as written, user and password included, into the extraction, and `cargo-dependencies` and `python-dependencies` into item IDs too. They now drop a URL's password, and over HTTP or HTTPS its user too, where a token often stands in for one. A package whose source had credentials gets a new ID once, so its first comparison after upgrading shows it removed and added. If a token was ever in a committed lockfile or manifest, rotate it: earlier extractions, artifacts and images still hold it.
