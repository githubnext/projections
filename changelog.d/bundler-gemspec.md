---
section: built-ins
---

- **`bundler-dependencies` reads a gem's gemspec when it tracks no lockfile** (#PR). Gem libraries rarely commit a `Gemfile.lock`, so they had no dependency projection. Now, when the lockfile isn't tracked, the extractor reads the gem's `*.gemspec` statically, with no Ruby and no `--trust`: the gemspec is the project, with its `required_ruby_version`, and each gem an `add_dependency`, `add_runtime_dependency` or `add_development_dependency` call declares is a package with the requirement on its edge (development ones as `devDependencies`), with no versions or transitive gems, as `mix-dependencies` and `python-dependencies` show a project without a lockfile. A new `gemspec` input names one; a call with a computed argument is listed in `metadata.unresolved`. `projections explore` proposes it for each tracked gemspec outside a lockfile's project.
