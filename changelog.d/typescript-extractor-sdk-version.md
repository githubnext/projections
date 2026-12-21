---
section: authoring
---

- **The TypeScript extractor guide says which Projections and SDK to use** (#1475). Its examples need Projections v0.10.0 or later with the SDK tarball released with your CLI (for early access, `dist/dogfood/githubnext-projections-sdk.tgz` from the same checkout), and only a bare `node` command gets the CLI's own `@githubnext/projections-sdk/extractor`: an absolute Node path, and `/extractor/options` and `/extractor/testing` either way, use the installed SDK. Thanks to @zachshallbetter for documenting it.
