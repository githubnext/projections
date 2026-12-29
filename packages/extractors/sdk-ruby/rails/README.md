---
description: "Rails for Projections extractors: the cores of rails-schema and rails-routes, public so a team composes its own schema statements, routing helpers and conventions on top"
---

# Rails for Projections extractors

`githubnext-projections-rails`, required as `githubnext/projections/rails`, is
the library of the Rails built-ins, public so a team can encode its own
conventions on top of them rather than fork them. Each built-in is a module of
it, whose default composition the built-in's program runs:
`GitHubNext::Projections::Rails::Schema` is the core of the
[`rails-schema`](../../rails-schema/README.md) built-in
([`cmd/rails-schema/main.rb`](../cmd/rails-schema/main.rb)), and
`GitHubNext::Projections::Rails::Routes` is the core of the
[`rails-routes`](../../rails-routes/README.md) built-in
([`cmd/rails-routes/main.rb`](../cmd/rails-routes/main.rb); see
[Routes](#routes)):

```ruby
require "githubnext/projections/rails"

GitHubNext::Projections::Rails::Schema.run
```

An extension is a custom extractor in Ruby: the same composition with stages of
its own, run as an extractor process by `run`:

```ruby
Schema = GitHubNext::Projections::Rails::Schema

Schema.run { |options| Schema.defaults(options).after(Schema::STAGE_SCHEMAS, authors) }
```

It needs Ruby 3.3 or newer and nothing but what Ruby installs: the standard
library and Prism, Ruby's own parser. It uses the
[Ruby extractor SDK](../README.md), `githubnext-projections`. Neither gem is on
RubyGems yet: until they are, the CLI bundles both to run the built-ins
([0102](../../../../.decisions/0102-built-ins-bundled-until-their-package-publishes.md)),
and an extension takes them from this repository at the release of the
Projections that runs it:

```ruby
source = {git: "https://github.com/githubnext/projections", tag: "vVERSION"}
gem "githubnext-projections", **source, glob: "packages/extractors/sdk-ruby/*.gemspec"
gem "githubnext-projections-rails", **source, glob: "packages/extractors/sdk-ruby/rails/*.gemspec"
```

## The core

- `Ruby.parse(source, path)` reads declarative Ruby with Prism, never running
  it: a `db/schema.rb`, a `config/routes.rb` and the inflections initializer are
  statements of `Ruby::Expr`, each call a `Ruby::Call` with its positional
  arguments, options and block, `Ruby::Conditional` and `Ruby::Other`.
- `Schema::Declarations.read(statements, path, inflections, dsl)` reads a
  `db/schema.rb` into a `Schema::Dump`: its `Table`s (and views), each with
  `Column`s and `Constraint`s, its `ForeignKey`s, its enums and extensions
  (`Named`), and the statements it `skipped`.
  `Schema.read_schema(path, source, inflections, dsl)` reads either format.
- `Schema::Dsl` is the schema DSL: each top-level statement's `Declaration`, by
  name. `Dsl.active_record` is Active Record's schema dumper's (`create_table`,
  `add_index`, `add_check_constraint`, `add_foreign_key`, `create_enum`,
  `enable_extension`) and Scenic's `create_view`; each is also a method of
  `Declarations` a declaration of your own can call. A statement the DSL has no
  declaration for is skipped: listed in `metadata.skipped` and written to the
  run's log.
- `Schema::Sql.read(source, path)` reads a `db/structure.sql` into the same
  `Dump`, mapping its SQL types and defaults to the Rails types and values
  `schema.rb` writes. It reads the statements Rails' dumps contain
  (`CREATE TABLE`, `ALTER TABLE … ADD CONSTRAINT` and `SET DEFAULT`,
  `CREATE INDEX`, `CREATE VIEW`, `CREATE TYPE … AS ENUM`, `CREATE EXTENSION`,
  `COMMENT ON` and `INSERT INTO "schema_migrations"`) in the PostgreSQL, MySQL
  or SQLite form their dump tool writes; any other statement, or one it can't
  read, is skipped. It is the sibling of the Rust
  [`sql-ddl`](../../sql-ddl/README.md) reader it was ported from:
  [the differential corpus](../../rails-schema/tests/fixtures/README.md) pins
  both, and a fix to how a dump is read goes in both.
- `Rails::Inflections` are ActiveSupport's, with the rules an inflections
  initializer declares literally.

A `Declaration` reads an `Invocation` (the statement as an `expr`, its `call`,
and the application's `inflections`) into the `Dump`: it can change a table
(`Dump#table`), add tables, keys or enums, or `Dump#skip` a statement it can't
read. `Declarations.foreign_key(from, to, call, line, inflections)` builds a
foreign key by Rails' defaults.

## Stages

A `Projections::Stage` is a named step over the `Schema::Database` stages share:
the `request`, the schema files' `sources`, the `inflections` (and the
`inflections_path` they came from), the `schemas` read, and the `entities`,
`relationships` and more `metadata`. `Schema.defaults(options)` is, in order:

| Stage                   | What it does                                                                                            |
| ----------------------- | ------------------------------------------------------------------------------------------------------- |
| `rails-schema/files`    | Finds the schema files (`inputs.schema`, `inputs.schemas`, or the application's) and its inflections.   |
| `rails-schema/schemas`  | Reads each file's declarations, `db/schema.rb`'s with the schema DSL it was made with.                  |
| `rails-schema/entities` | Draws each table and view, its columns, keys and indexes, the foreign keys between them, and the enums. |

Each stage has a factory that makes it: `Schema.files(schemas, inflections)`,
`Schema.schemas(dsl)` and `Schema.entities`. `defaults(options)` builds the
pipeline from them, giving the files stage its part of `Schema::Options`, the
schema files (`schemas`) and the inflections initializer (`inflections`) the
definition names, which `Schema.options(definition)` reads once from its inputs,
and the schemas stage Active Record's DSL; no stage reads the inputs while it
runs. With `Options#snapshot`, `Schema.extract` reads the pre-exported schema
instead.

Compose with `before`, `after`, `replace` and `without`, by stage name. A
composition that names a stage it doesn't have, or has two stages with one name,
fails, naming the stages it has. Make the schemas stage with a DSL that defines
your statements; change the schemas read (add the foreign keys your naming
implies, say) after it, or the entities after `entities`. With
`inputs.snapshot`, the extraction is the pre-exported schema and no stage runs.

## Extending

A gem's statements in `db/schema.rb`, such as TimescaleDB's `create_hypertable`,
are skipped by the built-in. This DSL, Active Record's with the statement
defined, makes the schemas stage that teaches the reader it, kept in the table's
data, and a stage after it adds the foreign key a team's naming implies but the
database doesn't declare (`created_by_id` is the user who created the row):

```ruby
require "githubnext/projections/rails"

Projections = GitHubNext::Projections
Schema = Projections::Rails::Schema

timescale = Schema::Dsl.active_record.define("create_hypertable") do |dump, statement|
  name = statement.call.positional.first&.name
  column = statement.call.option("time_column")&.name
  table = name && dump.table(name)
  if table && column
    table.data["hypertable"] = {"timeColumn" => column}
  else
    dump.skip(statement.expr.line, statement.expr.text)
  end
end

authors = Projections::Stage.new("authors") do |database|
  database.schemas.each do |dump|
    keys = dump.tables.reject(&:view).filter_map do |table|
      # A key the schema already declares stays as declared.
      declared = dump.foreign_keys.any? { |key| key.from == table.name && key.columns == ["created_by_id"] }
      column = table.columns.find { |found| found.name == "created_by_id" }
      next if declared || column.nil?

      Schema::ForeignKey.new(from: table.name, to: "users", columns: [column.name], references: ["id"],
                             line: column.line, data: {"inferred" => true})
    end
    dump.foreign_keys.concat(keys)
  end
end

Schema.run do |options|
  Schema.defaults(options).replace(Schema::STAGE_SCHEMAS, Schema.schemas(timescale)).after(Schema::STAGE_SCHEMAS, authors)
end
```

```json
{
  "id": "database",
  "extractor": {
    "command": ["bundle", "exec", "ruby", "tools/database/extract.rb"],
    "sources": ["tools/database", "Gemfile", "Gemfile.lock"]
  },
  "renderer": "database"
}
```

`bundle exec` loads the gems the project's `Gemfile` and `Gemfile.lock` name, so
they're among the extractor's `sources`: a change to either changes the
definition's digest, and `projections check` copies both.

[`test/extend_test.rb`](test/extend_test.rb) is the built-in's extension
conformance test: it composes these stages on top of the default and checks,
with the SDK's `Testing.compose`, that every table, column and key the built-in
draws is there, unchanged, beside the hypertable's data and the convention's
foreign key.

## Routes

`GitHubNext::Projections::Rails::Routes` is the core of `rails-routes`: the
route table a Rails application's `config/routes.rb` declares, evaluated as
ActionDispatch's `Mapper` evaluates it, from the statements `Ruby.parse` reads,
as `api/v0`.

### The routing core

- `Routes::Mapper` evaluates a routes file's statements with a routing DSL: its
  `routes` (`Routes::Route`), `unresolved_declarations` (`Routes::Unresolved`)
  and constrained `scopes` (`Routes::Scope`).
  `Routes.evaluated(application, dsl)` runs it over one application's routes
  file (a `Routes::Application`, which reads the files it draws), answering a
  `Routes::Evaluated`.
- `Routes::Dsl` is the routing DSL, each `Routes::Method` by name. `Dsl.rails`
  is Rails' own (the verbs, `match`, `root`, `resources`, `namespace`, `scope`,
  `constraints`, `concern`, `mount`, `draw`, `with_options` and the rest);
  `Dsl#define(name) { … }` and `Dsl#remove(name)` make a DSL of your own. A call
  of a method the DSL lacks is listed as unresolved; so is a call whose
  arguments are computed where the method needs them literal
  (`define(name, computed_arguments: true)` takes them as written).
- `Routes.route_entities(app, evaluated)` draws an application's routes as
  `api/v0` entities, and `Routes.signature(route)` writes a route's.

A `Routes::Method` evaluates a call where Rails' own methods are evaluated:
given the `Mapper`, the call's expression (a `Ruby::Expr`, with its line and
text), the call (a `Ruby::Call`) and its literal keyword options
(`Routes::Keywords`, with those `with_options` blocks give it). The expression
and the call are frozen through and through, and the options are a copy of its
own, so nothing it changes reaches another call. What it answers is ignored; an
error it raises fails the extraction. The mapper's utilities are what Rails' own
methods are built from:

| Utility                                  | What it does                                                                                         |
| ---------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| `expand(expr, ruby)`                     | Evaluates routing DSL the helper stands for, in the scope in effect, at the helper's line.           |
| `scope_block(expr, options, path, body)` | `scope(path, options) { body }`: a path, `module:`, `as:`, `controller:`, requirements and the rest. |
| `constraints_block(expr, value, body)`   | `constraints(value) { body }`: requirements or a constraint object, recorded once on the scope.      |
| `run(statements)`                        | Evaluates a block's statements.                                                                      |
| `evaluate(expr, call)`                   | Evaluates one call as the DSL's method of its name does.                                             |
| `unresolved(text, line, reason)`         | Lists a declaration whose routes aren't expanded, with why.                                          |

`Routes::Keywords.from_ruby('path: "v2", module: "v2"')` reads keyword options
written in Ruby. The definition's inputs are `Routes::Options`, which
`Routes.options(definition)` reads once: the routes files (`inputs.routes`) and
the inflections file (`inputs.inflections`).

### Routing stages

A `Projections::Stage` is a named step over the `Routes::Routing` stages share:
the `request`, each application's routes file (`files`, each a
`Routes::RoutesFile`), what each evaluates to (`evaluated`), the `entities` and
more `metadata`. `Routes.defaults(options)` is, in order:

| Stage                   | What it does                                                                                                |
| ----------------------- | ----------------------------------------------------------------------------------------------------------- |
| `rails-routes/files`    | Finds each application's routes file (`inputs.routes`, else every `config/routes.rb` outside test folders). |
| `rails-routes/evaluate` | Evaluates each with the routing DSL it was made with, reading the files it draws.                           |
| `rails-routes/entities` | Draws each application's constrained scopes, routes and unresolved declarations.                            |

Each stage has a factory that makes it: `Routes.files(routes, inflections)`,
`Routes.evaluate(dsl)` and `Routes.entities`. `defaults(options)` builds the
pipeline from them, giving the files stage the routes and inflections of
`Routes::Options`, and the evaluate stage `Dsl.rails`; no stage reads the inputs
while it runs. The files stage checks what it's given as the inputs are checked,
before it reads anything. Compose with `before`, `after`, `replace` and
`without`, by stage name. Make the evaluate stage with a DSL that defines your
routing helpers; change or add to entities after `entities`. Items an extension
adds use an ID prefix of its own, never the built-in's (`route:`, `mount:`,
`scope:`, `unresolved:`).

### Extending the routes

A team's routing helpers are methods of its own in the DSL, written in Ruby.
This DSL, Rails' own with two more, makes the evaluate stage that teaches the
reader them: `api_version N do … end` scopes its routes under `vN` (path,
controller module and route names), and `health_check` draws the health route
every service has. Without them both are listed as unresolved:

```ruby
require "githubnext/projections/rails"

Routes = GitHubNext::Projections::Rails::Routes

helpers = Routes::Dsl.rails
helpers.define("api_version") do |mapper, expr, call, _options|
  version = call.positional.first&.text.to_s
  options = Routes::Keywords.from_ruby(%(path: "v#{version}", module: "v#{version}", as: "v#{version}"))
  mapper.scope_block(expr, options, nil, call.block&.body.to_a)
end
helpers.define("health_check") do |mapper, expr, _call, _options|
  mapper.expand(expr, 'get "/up", to: "rails/health#show", as: :rails_health_check')
end

Routes.run { |options| Routes.defaults(options).replace(Routes::STAGE_EVALUATE, Routes.evaluate(helpers)) }
```

[`test/routes/extend_test.rb`](test/routes/extend_test.rb) is the built-in's
extension conformance test: it composes these helpers on top of the default and
checks that every route the built-in draws is there, unchanged, beside the
helpers' routes.

## Tests

```sh
ruby -S rake
```

`rake check` checks that every file parses and the library loads without a
warning, and `rake test` runs the tests, among them
[`test/golden_test.rb`](test/golden_test.rb) and
[`test/routes/golden_test.rb`](test/routes/golden_test.rb), which run every case
of `rails-schema`'s and `rails-routes`' differential corpora
([schema](../../rails-schema/tests/fixtures/README.md) and
[routes](../../rails-routes/tests/fixtures/README.md)), packed as JSON Lines,
through the library and compare the extraction, or the failure, and the log byte
for byte. The SDK's `rake` runs them too
(`npm run tools -- test packages/extractors/sdk-ruby`).
