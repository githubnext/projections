# Terraform modules

This extractor reads a repository's Terraform modules straight from their `.tf`
files: every resource, data source, module call, variable, output and local each
module declares, grouped by module and joined by the references between them.
Compared across a pull request, it shows which declarations the change adds,
removes, renames or edits, and what refers to them.

**It shows what the code declares, not what a plan would change.** Nothing is
planned or applied, and no Terraform, provider, credential or network is needed.
A modified resource means its code changed; whether Terraform would update it in
place, replace it or leave it alone is a plan's question, which
[`terraform-infrastructure`](terraform-infrastructure.md) answers.

<!-- generated: facts -->

- ID: `terraform-modules`
- Extraction schema:
  [`architecture/v0`](../../reference/schemas/architecture.md)
- Drawn by default with: [`infrastructure`](../renderers/graph.md)
- Runs tools: No: it reads files only (`none`)
- Default timeout: 30 seconds (`execution.timeoutMs` 30000)
- Suggested when the repository has: `*.tf`, `**/*.tf`

<!-- end generated: facts -->

## When to use it

Use this extractor in a repository of reusable Terraform modules, such as a
module published to the Terraform Registry. Those repositories have no root
configuration to plan, no state and no credentials, so a plan-based view has
nothing to show. This one shows the module's resources and the interface around
them (variables in, outputs out), how examples and wrappers call it, and which
declarations a pull request touches.

Use [`terraform-infrastructure`](terraform-infrastructure.md) instead where you
can plan: it reads Terraform's own prediction, with each resource's planned
action (create, update, replace, destroy). `projections explore` proposes this
extractor for repositories with `.tf` files but no root configuration (no
`backend`, HCP Terraform `cloud` block, `provider` configuration or `.tfvars`
outside examples and tests), and `terraform-infrastructure` where there is one.

## What it reads

Every `.tf` file, parsed with an HCL parser (`hcl-edit`); `.terraform`
directories, which hold downloaded modules, are skipped. Each directory with
`.tf` files is a module: the root, `modules/*`, `examples/*`, wrappers and any
other.

- **Modules** are boundaries around what they declare. The root is labelled
  `root module`; the others by their directory. A module's `values` hold its
  `required_version` and `required_providers` entries.
- **Declarations** are entities of these kinds: `resource`, `data-source`,
  `module` (a module call, with its `source` and `version`), `variable`,
  `output` and `local`. In the root module their IDs are Terraform's addresses
  (`aws_vpc.this`, `var.name`, `module.vpc`), as a plan names them; in another
  module they are prefixed with its directory
  (`modules/flow-log:aws_flow_log.this`).
- **Values** are each declaration's arguments as written, one line each, nested
  blocks included (`ingress[0].from_port`), so a comparison names the argument
  that changed and shows its expression before and after. A nested block is
  numbered by its position among the blocks of its type, from `[0]`, even when
  it's the only one, so adding a block after the others leaves their keys alone.
- **References** connect a declaration to what its expressions name: variables,
  locals, module calls, data sources and resource attributes, and `depends_on`.
  A call to a module in another directory of the repository (a local `source`
  such as `../../`) is followed into it, to the variables it sets and the
  outputs it reads (all of them, when the call's whole result is read).

## Options

<!-- generated: inputs -->

| Input     | Meaning                                                                                                              |
| --------- | -------------------------------------------------------------------------------------------------------------------- |
| `exclude` | Array of globs to skip, in addition to .terraform directories.                                                       |
| `include` | Array of globs selecting .tf files to read; default every .tf file. Each directory with a selected file is a module. |

<!-- end generated: inputs -->

For example, `"exclude": ["examples/**", "wrappers/**"]` keeps only the modules
themselves.

## Extending it with your conventions

The built-in is composable: it is composed from the public
[`terraform-configuration`](../../../packages/extractors/terraform-configuration/README.md)
library. When your team's secrets go by names that don't sound like secrets,
such as a database DSN that holds its password, give the library your rule for
which names hold one; their values written out in full then read
`(sensitive value)` like the built-in's. You write this in a small typed
program, run as a custom extractor, without forking the built-in; it keeps every
module, declaration and reference the built-in draws, under the same IDs. See
[Extending](../../../packages/extractors/terraform-modules/README.md#extending).

## What a comparison shows

Each declaration the pull request adds or removes is added or removed, and each
whose arguments changed is modified, with the arguments that changed on its
card. A `moved` block shows its declaration as renamed, references included. The
graph is drawn by the same `infrastructure` presentation as
`terraform-infrastructure`, so the two look alike, but changes keep their plain
words (Added, Removed, Modified) rather than plan actions, because nothing here
is planned. Select a resource to bring forward everything that refers to it.

## Start from this definition

<!-- generated: definition -->

```json
{
  "extractor": "terraform-modules",
  "id": "terraform-modules",
  "renderer": "infrastructure",
  "title": "Terraform modules"
}
```

<!-- end generated: definition -->

## Limitations

- `count`, `for_each` and conditions aren't evaluated: each block is one entity,
  however many instances (or none) it would make.
- Nested blocks are known only by their position. Inserting a block before
  others of its type, removing one from the middle or reordering them shifts the
  later blocks' numbers, so a comparison shows those blocks as modified (each
  taking the arguments of the block now in its place) and the last one as added
  or removed.
- Values are expressions, not the values Terraform would compute. A string
  written out in full under a secret-sounding argument or local name
  (`password`, `token`, …), and a sensitive variable's default, read
  `(sensitive value)`; other literals are shown as written. Names your team uses
  for secrets are yours to add (see
  [Extending](#extending-it-with-your-conventions)).
- References into a module called from the registry or Git stop at the module
  call, since its code isn't in the repository.
- JSON configuration (`.tf.json`) and override files aren't read; override files
  are listed in `metadata.skipped`.
- A `.tf` file that doesn't parse fails the extraction, naming the file.

## Related

- [`terraform-infrastructure`](terraform-infrastructure.md) — the plan of a
  configuration you can plan, with each resource's planned action.
- [`graph`](../renderers/graph.md) — draws this graph using its `infrastructure`
  presentation.
- [The infrastructure model](../../models/infrastructure-model.md) — the shared
  model, and how a configuration's declarations differ from a plan.

## How it works

See the
[package README](../../../packages/extractors/terraform-modules/README.md) for
details on module discovery, reference resolution and redaction.
