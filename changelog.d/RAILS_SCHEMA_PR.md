---
section: authoring
---

- **`rails-schema`'s library is public in Ruby** (#RAILS_SCHEMA_PR): the `githubnext-projections-rails` gem, `GitHubNext::Projections::Rails::Schema`, holds the schema model, the options, the schema DSL and the three named stages (`rails-schema/files`, `rails-schema/schemas`, `rails-schema/entities`), so a team teaches it a gem's schema statements or adds the foreign keys its naming implies in a small Ruby program on the built-in's stages ([its README](packages/extractors/sdk-ruby/rails/README.md)). It reads `db/schema.rb` with Prism, Ruby's own parser, never running it, and `db/structure.sql` with a reader of the statements PostgreSQL's, MySQL's and SQLite's dumps write. The built-in runs it, embedded in the CLI, and writes the same extractions, held to them by a differential corpus of dumps ([0107](.decisions/0107-ruby-extractors-bundled-until-rubygems.md)).
