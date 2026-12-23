---
section: fixes
---

- **`check` no longer blames an extractor for workspace packages it never imports** (#PR). In a Yarn or npm workspace, where `node_modules` links every workspace package (`@acme/core → packages/core`), the "Reads through repository.root" step warned about an extractor that read files and imported only built-ins and the Projections SDK, listing every linked package as one it "may load". The step now reads the extractor's own Node modules and counts only the workspace packages they import by name, and a package's executables only when its command or code names a package runner (`npx`, `yarn`) or `node_modules/.bin`; a package that a project module loaded from `repository.root` imports resolves in the examined revision, so it no longer counts. When the imports can't be read (a module imports one it computes, `import(name)`), every linked package still counts.
