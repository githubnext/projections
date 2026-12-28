---
section: authoring
---

- **`rails-routes`' library is public in Ruby** (#RAILS_ROUTES_PR): `GitHubNext::Projections::Rails::Routes`, in the `githubnext-projections-rails` gem, holds the routing `Dsl`, its `Mapper`, the options and the three named stages (`rails-routes/files`, `rails-routes/evaluate`, `rails-routes/entities`), so a team teaches it its own routing helpers, or a gem's, in a small Ruby program on the built-in's stages ([its README](packages/extractors/sdk-ruby/rails/README.md#routes)). A helper is a `Routes::Method`, a block given the mapper, the call and its options, which says which routes the call draws with the mapper's `expand`, `scope_block` and `constraints_block`. It reads `config/routes.rb` with Prism, Ruby's own parser, never running it. The built-in runs it, embedded in the CLI, and writes the same extractions, held to them by a differential corpus of routes files ([0102](.decisions/0102-built-ins-bundled-until-their-package-publishes.md)).
